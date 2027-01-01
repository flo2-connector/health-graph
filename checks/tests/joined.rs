//! The same cases on the real `graph`: the modules joined.

mod cases;

use graph::{Batch, Design, Identity, OpenMode, Place, Reader, Settings, WriterFacts};
use std::sync::Arc;
use std::time::Duration;

struct Real(Design);

impl cases::Holds for Real {
    type Batch = Batch;
    fn new() -> Self {
        let id = Identity::new("health", "Health");
        let d = Design::open(
            Settings::new(&kinds::HEALTH),
            &Place::Memory,
            OpenMode::MakeNew,
            Some(id),
        )
        .unwrap();
        kinds::register(&d).unwrap();
        Real(d)
    }
    fn batch(&self, facts: WriterFacts) -> Batch {
        self.0.batch(Duration::from_secs(5), facts).unwrap()
    }
    fn commit(batch: Batch) {
        batch.commit().unwrap();
    }
    fn view(&self) -> Arc<dyn Reader> {
        Arc::new(self.0.view())
    }
}

cases::every_case!(Real);
