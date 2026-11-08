use itertools::Itertools;

use crate::fsm::{Action, Event, State, Transition, UmlFsm};

/// A method of a state actions trait
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Method {
    Action(Action, Event),
    Guard(Action, Event),
    DirectAction(Action),
    DirectGuard(Action),
    Enter(Action),
    Exit(Action),
}

/// The actions of a state (or of the whole FSM, if `state` is `None`): the enter/exit
/// actions of its state, the actions of the transitions into it and the guards of the
/// transitions out of it, plus the state actions of its substates.
pub struct StateActions<'a> {
    pub state: Option<State<'a>>,
    pub methods: Vec<Method>,
    pub children: Vec<StateActions<'a>>,
}

impl<'a> StateActions<'a> {
    /// The root actions; states without methods in their whole subtree get no state actions.
    pub fn root(fsm: &'a UmlFsm) -> Self {
        let owned = owned_methods(fsm);
        Self {
            state: None,
            methods: methods_of(&owned, None),
            children: fsm
                .states()
                .filter(|s| s.parent().is_none())
                .filter_map(|s| Self::state(&owned, s))
                .collect(),
        }
    }

    fn state(owned: &[(Option<State<'a>>, Method)], state: State<'a>) -> Option<Self> {
        let methods = methods_of(owned, Some(state));
        let children: Vec<_> = state
            .substates()
            .filter_map(|s| Self::state(owned, s))
            .collect();
        (!methods.is_empty() || !children.is_empty()).then_some(Self {
            state: Some(state),
            methods,
            children,
        })
    }

    /// All state actions of the tree, depth first
    pub fn iter(&self) -> Box<dyn Iterator<Item = &StateActions<'a>> + '_> {
        Box::new(std::iter::once(self).chain(self.children.iter().flat_map(StateActions::iter)))
    }
}

/// The state whose actions run a transition's action: the target for external transitions, the
/// source for internal ones, `None` (root) for top-level final transitions.
pub fn action_owner<'a>(transition: &Transition<'a>) -> Option<State<'a>> {
    match transition {
        Transition::Event { target, .. } | Transition::Direct { target, .. } => Some(*target),
        Transition::Internal { source, .. } => Some(*source),
        Transition::Final { .. } | Transition::Enter { .. } => None,
    }
}

/// The state whose actions decide a transition's guard: always the state being left.
pub fn guard_owner<'a>(transition: &Transition<'a>) -> Option<State<'a>> {
    match transition {
        Transition::Enter { .. } => None,
        _ => Some(transition.source()),
    }
}

fn owned_methods(fsm: &UmlFsm) -> Vec<(Option<State<'_>>, Method)> {
    let transition_methods = fsm.transitions().flat_map(|t| {
        let (action_owner, guard_owner) = (action_owner(&t), guard_owner(&t));
        let (action, guard) = match t.event() {
            Some(event) => (
                t.action()
                    .map(|a| Method::Action((*a).clone(), (*event).clone())),
                t.guard()
                    .map(|g| Method::Guard((*g).clone(), (*event).clone())),
            ),
            None => (
                t.action().map(|a| Method::DirectAction((*a).clone())),
                t.guard().map(|g| Method::DirectGuard((*g).clone())),
            ),
        };
        let action = action.map(|m| (action_owner, m));
        let guard = guard.map(|m| (guard_owner, m));
        [action, guard].into_iter().flatten()
    });
    let state_methods = fsm.states().flat_map(|s| {
        let enter = s.enter_action().cloned().map(Method::Enter);
        let exit = s.exit_action().cloned().map(Method::Exit);
        [enter, exit]
            .into_iter()
            .flatten()
            .map(move |m| (Some(s), m))
    });
    transition_methods.chain(state_methods).collect()
}

fn methods_of(owned: &[(Option<State<'_>>, Method)], state: Option<State<'_>>) -> Vec<Method> {
    owned
        .iter()
        .filter(|(owner, _)| *owner == state)
        .map(|(_, method)| method.clone())
        .unique()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsm::{TransitionParameters, UmlFsmBuilder};

    #[test]
    fn target_owns_action_source_owns_guard() {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(TransitionParameters::Event {
            source: "A",
            target: "B",
            event: "Go".into(),
            action: Some("OnGo".into()),
            guard: Some("CanGo".into()),
        });
        let fsm = builder.build().unwrap();

        let root = StateActions::root(&fsm);

        assert!(root.methods.is_empty());
        let [a, b] = root.children.as_slice() else {
            panic!("expected state actions for A and B");
        };
        assert_eq!(a.state.unwrap().name(), "A");
        assert_eq!(a.methods, vec![Method::Guard("CanGo".into(), "Go".into())]);
        assert_eq!(b.state.unwrap().name(), "B");
        assert_eq!(b.methods, vec![Method::Action("OnGo".into(), "Go".into())]);
    }
}
