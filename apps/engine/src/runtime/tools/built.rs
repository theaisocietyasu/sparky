//! Built: what an integration adds to the engine.

use std::sync::Arc;

use crate::core::traits::tools::Tool;
use crate::core::traits::tools::upcoming::UpcomingSource;

/// What an integration adds: tools for the model, and sources for the upcoming tool.
#[derive(Default)]
pub struct Built {
    /// Tools to register.
    pub tools: Vec<Arc<dyn Tool>>,
    /// Sources the upcoming tool reads.
    pub upcoming: Vec<Arc<dyn UpcomingSource>>,
}

impl From<Vec<Arc<dyn Tool>>> for Built {
    fn from(tools: Vec<Arc<dyn Tool>>) -> Self {
        Self {
            tools,
            upcoming: Vec::new(),
        }
    }
}
