use itertools::Itertools;

use crate::error::Result;
use crate::fsm::model::{ActionUse, ActionUseKind, StateData, StateId, TransitionData, UmlFsm};
use crate::fsm::types::Action;

use super::error::BuildError;
use super::scoped_arena::ScopedArena;

/// Every action or guard name becomes one method of the generated actions trait, so all uses of a
/// name must agree on its signature. Runs on the built model, i.e. after the substate-exit
/// redirect, whose copies of a completion action all enter the completion's target.
pub fn consistent_action_uses(fsm: &UmlFsm) -> Result<()> {
    let uses = fsm.action_uses().collect_vec();
    uses.iter()
        .map(|action_use| action_use.name)
        .unique()
        .try_for_each(|name| {
            let named = uses.iter().filter(|u| u.name == name).collect_vec();
            guards_are_no_actions(name, &named)?;
            transition_actions_enter_single_state(name, &named)?;
            single_event_per_action(name, &named)
        })
}

/// A guard returns `bool`, an action may return data: a name cannot be both.
fn guards_are_no_actions(name: &Action, uses: &[&ActionUse]) -> Result<()> {
    let guards = uses.iter().filter(|u| u.is_guard()).count();
    if guards > 0 && guards < uses.len() {
        return Err(BuildError::GuardUsedAsAction {
            guard: name.clone(),
        }
        .into());
    }
    Ok(())
}

/// An external transition action returns the data of the state it enters, so its name may only be
/// shared with external transitions entering the same state.
fn transition_actions_enter_single_state(name: &Action, uses: &[&ActionUse]) -> Result<()> {
    let roles = uses.iter().map(|u| Role::of(u)).unique().collect_vec();
    let is_transition_action = roles.iter().any(|role| matches!(role, Role::Enters(_)));
    if is_transition_action && roles.len() > 1 {
        let uses = uses
            .iter()
            .unique_by(|u| Role::of(u))
            .map(|u| describe(u))
            .join(", ");
        return Err(BuildError::ActionWithConflictingUses {
            action: name.clone(),
            uses,
        }
        .into());
    }
    Ok(())
}

/// The generated method takes the event's data, so all uses must share one event (or none).
fn single_event_per_action(name: &Action, uses: &[&ActionUse]) -> Result<()> {
    let events = uses.iter().map(|u| u.event()).unique().collect_vec();
    if events.len() > 1 {
        let events = events
            .into_iter()
            .map(|event| event.map_or("(no event)".to_string(), ToString::to_string))
            .join(", ");
        return Err(BuildError::MultipleEventsPerAction {
            action: name.clone(),
            events,
        }
        .into());
    }
    Ok(())
}

/// The part of a use determining the generated method's signature.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Role {
    /// External transition action entering a state (`None`: entering none).
    Enters(Option<StateId>),
    Internal,
    Entry,
    Exit,
    Guard,
}

impl Role {
    fn of(action_use: &ActionUse) -> Self {
        match action_use.kind {
            ActionUseKind::External(_) => {
                Self::Enters(action_use.entered_state().map(|state| state.id()))
            }
            ActionUseKind::Internal(_) => Self::Internal,
            ActionUseKind::Entry => Self::Entry,
            ActionUseKind::Exit => Self::Exit,
            ActionUseKind::Guard(_) => Self::Guard,
        }
    }
}

fn describe(action_use: &ActionUse) -> String {
    match action_use.kind {
        ActionUseKind::External(_) => match action_use.entered_state() {
            Some(state) => format!("transition entering '{}'", state.name()),
            None => "transition entering no state".to_string(),
        },
        ActionUseKind::Internal(_) => "internal transition".to_string(),
        ActionUseKind::Entry => "entry action".to_string(),
        ActionUseKind::Exit => "exit action".to_string(),
        ActionUseKind::Guard(_) => "guard".to_string(),
    }
}

/// The guards of one state's transitions on one event are tried in turn, so each may appear once.
pub fn unique_guards_per_event(fsm: &UmlFsm) -> Result<()> {
    let duplicate = fsm
        .action_uses()
        .filter(ActionUse::is_guard)
        .map(|guard| (guard.state.id(), guard.event(), guard.name))
        .duplicates()
        .next();
    match duplicate {
        Some((_, event, _)) => Err(BuildError::DuplicateGuard(event.cloned()).into()),
        None => Ok(()),
    }
}

/// Exactly one top-level state must be an enter state (`[*] -->`), i.e. the FSM's initial state.
pub fn single_root_enter(arena: &ScopedArena<StateData>) -> Result<()> {
    let enter_states = arena.root_nodes().filter(|node| node.get().is_enter());
    enter_states.clone().exactly_one().map(|_| ()).map_err(|_| {
        let names = enter_states
            .map(|node| node.get().name.as_str())
            .collect_vec()
            .join(", ");
        BuildError::InvalidEnterStates(names).into()
    })
}

/// Every substate `--> [*]` (a parented `Final`) needs a completion target on its parent
/// composite (`Parent --> Target`) to lower onto. A top-level `[*]` genuinely terminates the
/// FSM and is exempt.
pub fn substate_exits_have_completion(arena: &ScopedArena<StateData>) -> Result<()> {
    for id in arena.node_ids() {
        let Some(parent) = arena[id].parent() else {
            continue; // top-level `[*]` terminates the FSM
        };
        let has_substate_exit = arena[id]
            .get()
            .transitions
            .iter()
            .any(|t| matches!(t, TransitionData::Final { .. }));
        if has_substate_exit
            && arena[parent]
                .get()
                .completion_transitions()
                .next()
                .is_none()
        {
            return Err(BuildError::SubstateExitWithoutCompletion {
                composite: arena[parent].get().name.clone(),
            }
            .into());
        }
    }
    Ok(())
}

/// A guarded set may carry one unguarded default (the "else" branch, tried last); two or more
/// unguarded transitions of one state on the same event are genuinely ambiguous.
pub fn no_conflicting_transitions(arena: &ScopedArena<StateData>) -> Result<()> {
    arena
        .iter()
        .flat_map(|node| node.get().transitions.iter())
        .filter(|t| !matches!(t, TransitionData::Enter { .. }))
        .chunk_by(|t| (t.source(), t.event().cloned()))
        .into_iter()
        .try_for_each(|((source, event), group)| {
            let unguarded = group.filter(|t| t.guard().is_none()).count();
            if unguarded > 1 {
                return Err(BuildError::ConflictingTransitions {
                    state: arena[source].get().name.clone(),
                    event,
                }
                .into());
            }
            Ok(())
        })
}
