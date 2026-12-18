//! Signatures of the actions trait's methods. A method name may be used in several places (e.g.
//! one guard on several transitions): it then gets the data common to all uses.

use crate::codegen::tree::TransitionPlan;
use crate::fsm::{Action, ActionUse, ActionUseKind, Event, State, UmlFsm};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MethodKind {
    /// `&mut self`, may return the data of the entered target
    Action,
    /// `&self`, returns `bool`
    Guard,
}

/// One place a method is called from.
struct Use<'a> {
    kind: MethodKind,
    /// Data passed from the state the use belongs to, outermost first.
    chain: Vec<State<'a>>,
    event: Option<&'a Event>,
    /// State whose data the method returns.
    creates: Option<State<'a>>,
    /// Human readable origin for docs.
    origin: String,
}

pub struct Method<'a> {
    pub name: &'a Action,
    pub kind: MethodKind,
    /// Data parameters: the states common to all uses, outermost first.
    pub data: Vec<State<'a>>,
    pub event: Option<&'a Event>,
    pub creates: Option<State<'a>>,
    pub origins: Vec<String>,
}

/// All methods of the actions trait, in order of first use. The builder validated that all uses
/// of a name agree on its kind, event and created state.
pub fn methods(fsm: &UmlFsm) -> Vec<Method<'_>> {
    let mut methods: Vec<Method> = Vec::new();
    for (name, usage) in uses(fsm) {
        match methods.iter_mut().find(|m| m.name == name) {
            Some(method) => merge(method, usage),
            None => methods.push(Method {
                name,
                kind: usage.kind,
                data: usage.chain,
                event: usage.event,
                creates: usage.creates,
                origins: vec![usage.origin],
            }),
        }
    }
    methods
}

/// Looks up the method `name`.
pub fn find<'m, 'a>(methods: &'m [Method<'a>], name: &Action) -> &'m Method<'a> {
    methods
        .iter()
        .find(|m| m.name == name)
        .expect("every used action has a method")
}

/// Narrows the method's data parameters to the states common to both uses.
fn merge<'a>(method: &mut Method<'a>, usage: Use<'a>) {
    debug_assert!(
        method.kind == usage.kind
            && method.event == usage.event
            && same_state(method.creates, usage.creates),
        "the builder validates consistent uses of `{}`",
        method.name.0
    );
    let common = method
        .data
        .iter()
        .zip(&usage.chain)
        .take_while(|(a, b)| a.same_as(b))
        .count();
    method.data.truncate(common);
    method.origins.push(usage.origin);
}

fn same_state(a: Option<State<'_>>, b: Option<State<'_>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_as(&b),
        _ => false,
    }
}

/// The uses of the model the engine executes.
fn uses(fsm: &UmlFsm) -> impl Iterator<Item = (&Action, Use<'_>)> {
    fsm.action_uses()
        .filter(|action_use| {
            action_use
                .transition()
                .is_none_or(|transition| action_use.state.executes(transition))
        })
        .map(|action_use| (action_use.name, Use::from(&action_use)))
}

impl<'a> From<&ActionUse<'a>> for Use<'a> {
    fn from(action_use: &ActionUse<'a>) -> Self {
        let name = action_use.state.qualified_name("::");
        let event = action_use.event();
        let origin = match (&action_use.kind, event) {
            (ActionUseKind::Entry, _) => format!("entering `{name}`"),
            (ActionUseKind::Exit, _) => format!("exiting `{name}`"),
            (_, Some(event)) => format!("`{name}` on `{}`", event.0),
            (_, None) => format!("`{name}`"),
        };
        let kind = if action_use.is_guard() {
            MethodKind::Guard
        } else {
            MethodKind::Action
        };
        let creates = match &action_use.kind {
            ActionUseKind::External(transition) => {
                TransitionPlan::new(transition).and_then(|plan| plan.entered_target)
            }
            _ => None,
        };
        debug_assert!(same_state(creates, action_use.entered_state()));
        Use {
            kind,
            chain: action_use.state.chain(),
            event,
            creates,
            origin,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsm::{TransitionParameters, UmlFsmBuilder};

    /// `state A { [*] --> A1 }` with `A --> B : [G]`: a composite's own direct transition never
    /// fires (only the innermost active state's are checked), so it gets no method.
    fn composite_with_direct_transition() -> UmlFsm {
        let mut builder = UmlFsmBuilder::new("Fsm");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(TransitionParameters::Direct {
            source: "A",
            target: "B",
            action: None,
            guard: Some(Action::from("G")),
        });
        let a = builder.add_state("A");
        builder.set_scope(Some(a));
        builder.add_transition(TransitionParameters::Enter { target: "A1" });
        builder.build().unwrap()
    }

    #[test]
    fn unexecuted_transitions_get_no_methods() {
        let fsm = composite_with_direct_transition();
        let methods = methods(&fsm);
        assert!(methods.iter().all(|m| m.name != &Action::from("G")));
    }

    #[test]
    fn unexecuted_transitions_need_no_default() {
        let fsm = composite_with_direct_transition();
        let defaulted = crate::codegen::tree::defaulted_states(&fsm);
        assert!(!defaulted.contains("B"), "{defaulted:?}");
    }
}
