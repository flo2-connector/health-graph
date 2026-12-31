//! `propose_finding` on `graph`'s stand-in: no store, and no web.

#[path = "../../../checks/tests/proposals/mod.rs"]
mod proposals;

use graph::stand_in::{StandInDesign, StandInReader};
use graph::{GraphError, Reader, Rule, Settings, Writer, WriterFacts};
use std::sync::Arc;
use std::time::Duration;

struct StandIn(StandInDesign);

impl tools::Keeps for StandIn {
    fn view(&self) -> Arc<dyn Reader> {
        self.0.view()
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
impl proposals::Holds for StandIn {
    fn with(rule: Option<Rule>) -> Self {
        let holding = StandInReader::new().with_settings(Settings::new(&kinds::HEALTH));
        let d = StandInDesign::new("health", holding);
        kinds::register(&d).unwrap();
        rule.into_iter()
            .for_each(|r| graph::RunsRules::register_rule(&d, r).unwrap());
        StandIn(d)
    }
    fn is_free(&self) -> bool {
        self.0
            .batch(Duration::ZERO, WriterFacts::nobody("a look"))
            .is_ok()
    }
}

proposals::every_proposal!(StandIn);
