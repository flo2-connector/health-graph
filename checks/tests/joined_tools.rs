//! `propose_finding` on the real `graph`: the modules joined.

mod proposals;

use graph::{
    Design, GraphError, Identity, OpenMode, Place, Reader, Rule, Settings, Writer, WriterFacts,
};
use std::sync::Arc;
use std::time::Duration;

struct Real(Design);

impl tools::Keeps for Real {
    fn view(&self) -> Arc<dyn Reader> {
        Arc::new(self.0.view())
    }
    fn write(
        &self,
        facts: &WriterFacts,
        write: &mut dyn FnMut(&mut dyn Writer) -> bool,
    ) -> Result<(), GraphError> {
        let mut batch = self.0.batch(Duration::from_secs(5), facts.clone())?;
        if write(&mut batch) {
            batch.commit().map(drop)
        } else {
            Ok(())
        }
    }
}
impl proposals::Holds for Real {
    fn with(rule: Option<Rule>) -> Self {
        let id = Identity::new("health", "Health");
        let d = Design::open(
            Settings::new(&kinds::HEALTH),
            &Place::Memory,
            OpenMode::MakeNew,
            Some(id),
        )
        .unwrap();
        kinds::register(&d).unwrap();
        rule.into_iter().for_each(|r| d.register_rule(r).unwrap());
        Real(d)
    }
    fn is_free(&self) -> bool {
        self.0
            .batch(Duration::ZERO, WriterFacts::nobody("a look"))
            .is_ok()
    }
}

proposals::every_proposal!(Real);
