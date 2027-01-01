//! The program: it opens the store on disk, joins the modules and runs one door until it is told to stop.
//!
//! It is no module. Everything a module does is tried in that module, on stand-ins; what is tried here is the program
//! itself, started as a person starts it, on a real store in a folder.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use callpath::Keeps;
use graph::{Design, GraphError, Identity, OpenMode, Place, Reader, Writer, WriterFacts};
use host::{Doors, Served};

mod settings;

use settings::{Asked, Door, Settings};

/// What a sign-in needs for any call, and what it needs as well for a tool that writes.
const READ: &str = "health:read";
const WRITE: &str = "health:write";
/// How long a write waits for the one before it.
const TURN: Duration = Duration::from_secs(5);
/// How long the calls under way have to answer after the program was told to stop.
const LAST_CALLS: Duration = Duration::from_secs(30);

/// The design on disk, as the tools are handed it.
struct Real(Design);

impl Keeps for Real {
    fn view(&self) -> Arc<dyn Reader> {
        Arc::new(self.0.view())
    }
    fn write(
        &self,
        facts: &WriterFacts,
        write: &mut dyn FnMut(&mut dyn Writer) -> bool,
    ) -> Result<(), GraphError> {
        let mut batch = self.0.batch(TURN, facts.clone())?;
        if write(&mut batch) {
            batch.commit().map(drop)
        } else {
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let settings = match settings::read(std::env::args().skip(1)) {
        Ok(Asked::Run(settings)) => settings,
        Ok(Asked::Help) => {
            println!("{}", settings::HELP);
            return ExitCode::SUCCESS;
        }
        Err(why) => {
            eprintln!("health-graph: {why} `health-graph --help` says what it takes.");
            return ExitCode::from(2);
        }
    };
    match run(&settings) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("health-graph: {why}");
            ExitCode::FAILURE
        }
    }
}

fn open(settings: &Settings) -> Result<Design, String> {
    let (mode, new, if_not) = if settings.make_new {
        std::fs::create_dir_all(&settings.store)
            .map_err(|e| format!("the folder for the store cannot be made: {e}"))?;
        let holds = std::fs::read_dir(&settings.store).map(|mut held| held.next().is_some());
        if holds.map_err(|e| format!("the folder for the store cannot be read: {e}"))? {
            let why = "the folder holds something already, and `--make-new` makes a store in an empty one only. \
                       Nothing was changed. A store that is there is opened without `--make-new`.";
            return Err(why.into());
        }
        let new = Some(Identity::new("health", "Health"));
        let if_not = "`--make-new` makes a store in a folder that holds none.";
        (OpenMode::MakeNew, new, if_not)
    } else {
        let if_not = "A store that is not there yet is made with `--make-new`.";
        (OpenMode::OpenExisting, None, if_not)
    };
    let place = Place::Folder(settings.store.clone());
    let design = Design::open(graph::Settings::new(&kinds::HEALTH), &place, mode, new)
        .map_err(|e| format!("the store was not opened: {e}. {if_not}"))?;
    kinds::register(&design)
        .map_err(|e| format!("the rules of the records were not taken: {e}"))?;
    Ok(design)
}

fn run(settings: &Settings) -> Result<(), String> {
    let design = Arc::new(Real(open(settings)?));
    // What asks the registers waits for them, and is made and let go outside the runtime.
    let said = |name: &str| std::env::var(name).ok();
    let service = fetch::Service {
        contact: said("HEALTH_GRAPH_CONTACT"),
        pubmed_key: said("HEALTH_GRAPH_PUBMED_KEY"),
    };
    let web = Arc::new(match &settings.registers_at {
        None => fetch::Web::new(service)?,
        Some(at) => {
            let (crossref, pubmed) = (format!("{at}/works/"), format!("{at}/entrez/eutils/"));
            fetch::Web::at(service, &crossref, &pubmed, Duration::from_secs(20))?
        }
    });
    let doors = Doors::new(Served {
        design: design.clone(),
        web: web.clone(),
        most: settings.answer_size,
        log: Arc::new(|line| eprintln!("{line}")),
    });
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("the program could not start its threads: {e}"))?;
    let served = runtime.block_on(serve(settings, &doors));
    doors.stop();
    let all_answered = runtime.block_on(doors.idle(LAST_CALLS));
    // What still waits now is the program's own input, which nobody writes to any more.
    runtime.shutdown_timeout(Duration::from_secs(1));
    drop(doors);
    let closed = match Arc::try_unwrap(design) {
        Ok(Real(design)) => match design.into_store() {
            Ok(store) => store
                .close()
                .map_err(|e| format!("the store did not close: {e}")),
            Err(_) => Ok(()),
        },
        Err(_) => Err("a call had not answered when the program stopped".to_string()),
    };
    drop(web);
    let ended = served.and(closed);
    if ended.is_ok() && all_answered {
        eprintln!("stopped");
    }
    ended
}

async fn serve(settings: &Settings, doors: &Doors) -> Result<(), String> {
    let told = tokio::spawn(told_to_stop(doors.clone()));
    let served = match &settings.door {
        Door::OwnMachine { who } => {
            eprintln!("ready door=stdio");
            let (read, write) = (tokio::io::stdin(), tokio::io::stdout());
            doors.on_own_machine(who.clone(), read, write).await
        }
        Door::Web {
            listen,
            public_url,
            issuer,
            audience,
            jwks_uri,
            jwks_file,
        } => {
            let who = sign_in::ContributorMapping::new("{sub}", None)?;
            let gate = sign_in::BearerConfig::new(
                issuer,
                audience.as_deref(),
                public_url,
                jwks_uri.as_deref(),
                jwks_file.as_deref(),
                &[READ.into()],
                &[],
                who,
            )?;
            let gate = gate.with_name("the health graph");
            let gate =
                sign_in::Verifier::new(gate.with_connect_scopes(&[READ.into(), WRITE.into()]));
            let listener = tokio::net::TcpListener::bind(listen).await;
            let listener = listener.map_err(|e| format!("it cannot listen at {listen}: {e}"))?;
            match gate.warm().await {
                Ok(keys) => eprintln!("sign-in keys={keys}"),
                // The door opens all the same: the keys are asked for again when a call comes.
                Err(why) => eprintln!("sign-in keys=0: {why}"),
            }
            let at = listener.local_addr().map_err(|e| e.to_string())?;
            eprintln!("ready door=web at={at}");
            doors.over_the_web(listener, gate, WRITE).await
        }
    };
    told.abort();
    served
}

/// Wait to be told to stop, and tell the doors.
async fn told_to_stop(doors: Doors) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut ended), Ok(mut interrupted)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
        ) else {
            return;
        };
        tokio::select! {
            _ = ended.recv() => {}
            _ = interrupted.recv() => {}
        }
    }
    #[cfg(not(unix))]
    if tokio::signal::ctrl_c().await.is_err() {
        return;
    }
    eprintln!("stopping");
    doors.stop();
}
