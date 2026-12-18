use crate::fsm::{Action, Event};

#[derive(PartialEq, Eq, Debug, thiserror::Error)]
pub enum BuildError {
    #[error("FSM name cannot be empty")]
    EmptyName,
    #[error("FSM must have exactly one enter state, found {0}")]
    InvalidEnterStates(String),
    #[error("Action {action} is associated with multiple events: {events}")]
    MultipleEventsPerAction { action: Action, events: String },
    #[error("{guard} is used both as a guard and as an action")]
    GuardUsedAsAction { guard: Action },
    #[error(
        "Action {action} is shared by uses with different signatures: {uses}; an external transition action returns the data of the state it enters, so it may only be shared by external transitions entering the same state"
    )]
    ActionWithConflictingUses { action: Action, uses: String },
    #[error("State '{state}' has multiple transitions for event {event:?}")]
    ConflictingTransitions { state: String, event: Option<Event> },
    #[error("Duplicate guard for event {0:?}")]
    DuplicateGuard(Option<Event>),
    #[error(
        "substate of '{composite}' exits to [*] but '{composite}' has no completion transition; add `{composite} --> <target>`"
    )]
    SubstateExitWithoutCompletion { composite: String },
}
