use exchange_common::AuditEvent;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub events: Arc<Mutex<Vec<AuditEvent>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
