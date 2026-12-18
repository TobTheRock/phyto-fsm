//! Where each action and guard name is used. Every name becomes one method of the generated actions
//! trait, so the builder validates these uses and the code generation derives the signatures from
//! them.

use crate::fsm::types::{Action, Event};

use super::state::State;
use super::transition::Transition;

/// One place an action or guard name is called from.
#[derive(Debug, Clone)]
pub struct ActionUse<'a> {
    pub name: &'a Action,
    /// The state the use belongs to: the source of its transition, or the entered/exited state.
    pub state: State<'a>,
    pub kind: ActionUseKind<'a>,
}

#[derive(Debug, Clone)]
pub enum ActionUseKind<'a> {
    /// Action of an external transition (event, direct or to the `[*]` final pseudo-state).
    External(Transition<'a>),
    /// Action of an internal transition.
    Internal(Transition<'a>),
    /// Guard of a transition.
    Guard(Transition<'a>),
    Entry,
    Exit,
}

impl<'a> ActionUse<'a> {
    pub fn transition(&self) -> Option<&Transition<'a>> {
        match &self.kind {
            ActionUseKind::External(transition)
            | ActionUseKind::Internal(transition)
            | ActionUseKind::Guard(transition) => Some(transition),
            ActionUseKind::Entry | ActionUseKind::Exit => None,
        }
    }

    /// The event triggering the use; `None` for entry/exit actions and event-less transitions.
    pub fn event(&self) -> Option<&'a Event> {
        self.transition().and_then(|t| t.event().copied())
    }

    pub fn is_guard(&self) -> bool {
        matches!(self.kind, ActionUseKind::Guard(_))
    }

    /// The state an external transition action enters, i.e. whose data it creates. `None` for any
    /// other use and for external transitions entering no state: to the `[*]` final pseudo-state,
    /// or a local transition into the composite enclosing its source.
    pub fn entered_state(&self) -> Option<State<'a>> {
        let ActionUseKind::External(transition) = &self.kind else {
            return None;
        };
        transition
            .destination()
            .filter(|target| !target.encloses(&transition.source()))
    }
}

impl<'a> State<'a> {
    /// The uses of this state's names: per transition its guard, then its action; then the entry
    /// and exit actions.
    pub fn action_uses(&self) -> impl Iterator<Item = ActionUse<'a>> + use<'a> {
        let state = *self;
        let use_of = move |name, kind| ActionUse { name, state, kind };
        let transition_uses = self.transitions().flat_map(move |transition| {
            let guard = transition
                .guard()
                .map(|guard| use_of(guard, ActionUseKind::Guard(transition.clone())));
            let action = transition.action().map(|action| {
                let kind = match transition {
                    Transition::Internal { .. } => ActionUseKind::Internal(transition.clone()),
                    _ => ActionUseKind::External(transition.clone()),
                };
                use_of(action, kind)
            });
            guard.into_iter().chain(action)
        });
        let entry = self
            .enter_action()
            .map(move |name| use_of(name, ActionUseKind::Entry));
        let exit = self
            .exit_action()
            .map(move |name| use_of(name, ActionUseKind::Exit));
        transition_uses.chain(entry).chain(exit)
    }
}
