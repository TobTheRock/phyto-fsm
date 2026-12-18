mod action_use;
mod fsm;
mod state;
pub mod transition;

pub type StateId = indextree::NodeId;

pub use action_use::{ActionUse, ActionUseKind};
pub use fsm::UmlFsm;
pub use state::{State, StateData};
pub use transition::{Transition, TransitionData, TransitionParameters};
