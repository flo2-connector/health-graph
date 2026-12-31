//! What the graph must refuse, and what must happen when evidence moves. Tried on `graph`'s stand-in: no store.

#[path = "../../../checks/tests/cases/mod.rs"]
mod cases;

use graph::stand_in::{StandInBatch, StandInDesign, StandInReader};
use graph::{Reader, Settings, WriterFacts};
use std::sync::Arc;
use std::time::Duration;

struct StandIn(StandInDesign);

impl cases::Holds for StandIn {
    type Batch = StandInBatch;
    fn new() -> Self {
        let d = StandInDesign::new(
            "health",
            StandInReader::new().with_settings(Settings::new(&kinds::HEALTH)),
        );
        kinds::register(&d).unwrap();
        StandIn(d)
    }
    fn batch(&self, facts: WriterFacts) -> StandInBatch {
        self.0.batch(Duration::from_secs(5), facts).unwrap()
    }
    fn commit(batch: StandInBatch) {
        batch.commit().unwrap();
    }
    fn view(&self) -> Arc<dyn Reader> {
        self.0.view()
    }
}

cases::every_case!(StandIn);
