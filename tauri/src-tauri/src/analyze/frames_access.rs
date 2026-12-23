//! The app's `ProjectAccess`: the store the Frames step holds (SIDEREA-259). One adapter serves the Analyze, Export and Stack steps.

use std::sync::Arc;

use super::access::ProjectAccess;
use crate::frames::state::FramesState;
use crate::frames::store::ProjectStore;

pub struct FramesAccess(pub Arc<FramesState>);

impl ProjectAccess for FramesAccess {
    fn with_store(&self, work: &mut dyn FnMut(&mut ProjectStore)) -> bool {
        self.0.with_project_store(work)
    }
}
