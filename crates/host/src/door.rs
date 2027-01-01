//! One door, as the MCP library sees it: the tools it lists, and one call handed to `callpath`.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use callpath::{Caller, Serves, call, day, logged, stamp, table};
use rmcp::ErrorData;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    InitializeResult, JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities,
    Tool, ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use sign_in::VerifiedCaller;
use tokio_util::sync::CancellationToken;

use crate::{Doors, LAST_ANSWERS};

/// What an agent is told when it connects.
const SAID_FIRST: &str = "The health graph holds findings from published research, each with its source and how that source stands: what a thing contains, what acts on what in the body, and what was measured. It answers what the records held here say, and how strong each step is. It gives leads from research and no proof, and never advice for a person: say with every answer what the answer tells you has to be said. Ask about a group in the research and never about a person, and put nothing of any person into a call.";

/// How a door knows who is calling.
#[derive(Debug, Clone)]
pub(crate) enum Way {
    /// On a person's own machine: the neutral id the program was started with, if any.
    OwnMachine(Option<String>),
    /// Over the web: the gate checked a sign-in, and a tool that writes needs this scope.
    Web { gate: String, write_scope: String },
}

#[derive(Debug, Clone)]
pub(crate) struct Door {
    pub(crate) doors: Doors,
    pub(crate) way: Way,
}

fn listed(tool: &callpath::Tool) -> Tool {
    let takes: JsonObject = match tool.takes() {
        serde_json::Value::Object(takes) => takes,
        _ => JsonObject::new(),
    };
    // Only the tool that writes reaches outside: it asks the public registers for the paper.
    let says = ToolAnnotations::new()
        .read_only(tool.only_reads)
        .destructive(false)
        .open_world(!tool.only_reads);
    Tool::new(tool.name, tool.what_for, Arc::new(takes)).annotate(says)
}

impl Door {
    fn caller(&self, context: &RequestContext<RoleServer>) -> Result<Caller, ErrorData> {
        let caller = match &self.way {
            Way::OwnMachine(person) => Caller::on_own_machine(person.as_deref()),
            Way::Web { gate, write_scope } => {
                // The gate put who it let in beside the request. A request that did not pass it has nobody.
                let parts = context.extensions.get::<http::request::Parts>();
                let Some(let_in) = parts.and_then(|p| p.extensions.get::<VerifiedCaller>()) else {
                    return Err(ErrorData::invalid_request(
                        "No sign-in came with this call.",
                        None,
                    ));
                };
                let Some(subject) = let_in.subject.as_deref() else {
                    let why = "This sign-in names nobody: its token has no subject.";
                    return Err(ErrorData::invalid_request(why, None));
                };
                let may_write = let_in.scopes.iter().any(|s| s == write_scope);
                Caller::signed_in(subject, gate, may_write)
            }
        };
        let agent = context.peer.peer_info();
        Ok(match agent {
            Some(said) => caller.through(&said.client_info.name),
            None => caller,
        })
    }
}

impl rmcp::ServerHandler for Door {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "health-graph",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(SAID_FIRST)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            table().iter().map(listed).collect(),
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = self.caller(&context)?;
        // Held until the call has answered: a stop waits for it.
        let under_way = self.doors.under_way.clone().try_read_owned();
        let stopping = "The program is stopping. Nothing was done: ask again in a moment.";
        let Ok(under_way) = under_way else {
            return Err(ErrorData::internal_error(stopping, None));
        };
        if self.doors.is_stopping() {
            return Err(ErrorData::internal_error(stopping, None));
        }
        let served = self.doors.served.clone();
        let (name, arguments) = (
            request.name.to_string(),
            request.arguments.unwrap_or_default(),
        );
        // A tool reads and writes without waiting on the runtime, and one asks the registers over the web: it runs
        // where that is allowed, and the door goes on listening.
        let answer = tokio::task::spawn_blocking(move || {
            let _under_way = under_way;
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let now = now.map_or(0, |since| since.as_secs());
            let serves = Serves {
                design: &*served.design,
                web: &*served.web,
                most: served.most,
            };
            let answer = call(&serves, &caller, &day(now), &name, &arguments);
            (served.log)(&logged(&name, &caller, &stamp(now), &answer));
            answer
        })
        .await;
        let answer = answer.map_err(|e| {
            ErrorData::internal_error(format!("the call stopped before it answered: {e}"), None)
        })?;
        let said = vec![ContentBlock::text(answer.text)];
        let result = if answer.refused {
            CallToolResult::error(said)
        } else {
            CallToolResult::success(said)
        };
        Ok(result.into())
    }
}

impl Doors {
    /// Serve one agent over `read` and `write`, which on a person's own machine are the program's input and output,
    /// until it leaves or the doors are told to stop. `person` is the neutral id a write is for; with none, nothing
    /// is written.
    pub async fn on_own_machine<R, W>(
        &self,
        person: Option<String>,
        read: R,
        write: W,
    ) -> Result<(), String>
    where
        R: tokio::io::AsyncRead + Send + Unpin + 'static,
        W: tokio::io::AsyncWrite + Send + Unpin + 'static,
    {
        use rmcp::ServiceExt as _;
        let door = Door {
            doors: self.clone(),
            way: Way::OwnMachine(person),
        };
        let transport = rmcp::transport::async_rw::AsyncRwTransport::new_server(read, write);
        // At its own signal the library reads no more and gives what is under way two seconds to answer (rmcp 3.17),
        // and a call that asks the registers may take longer. So it is given the signal only when the calls under
        // way have ended: until then a call that comes is read and told that the program is stopping, and after it
        // the library sees the last answers written.
        let end = CancellationToken::new();
        let opening = door.serve_with_ct(transport, end.clone());
        let running = tokio::select! {
            running = opening => running,
            () = self.stopping.cancelled() => return Ok(()),
        };
        let running = running.map_err(|e| format!("the agent did not open the session: {e}"))?;
        let mut left = std::pin::pin!(running.waiting());
        let ended = tokio::select! {
            ended = left.as_mut() => ended,
            () = self.stopping.cancelled() => {
                self.idle(LAST_ANSWERS).await;
                end.cancel();
                left.await
            }
        };
        ended.map(drop).map_err(|e| e.to_string())
    }
}
