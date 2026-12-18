//! Hierarchy helpers for the nested state enums: idents per state, patterns/expressions reaching a
//! state through its ancestors, and the static plan of what an external transition exits and
//! enters.

use heck::ToUpperCamelCase;

use crate::codegen::GenerationContext;
use crate::fsm::{State, Transition};

type Tokens = proc_macro2::TokenStream;

impl<'a> State<'a> {
    /// The state and its ancestors, outermost first.
    pub fn chain(&self) -> Vec<State<'a>> {
        let mut chain: Vec<_> = std::iter::successors(Some(*self), |s| s.parent()).collect();
        chain.reverse();
        chain
    }

    pub fn is_composite(&self) -> bool {
        self.substates().next().is_some()
    }

    pub fn initial_substate(&self) -> Option<State<'a>> {
        self.substates().find(|s| s.is_enter())
    }

    /// A composite without initial substate stores its substates as `Option`, `None` while the
    /// composite itself is the innermost active state.
    pub fn has_optional_substate(&self) -> bool {
        self.is_composite() && self.initial_substate().is_none()
    }

    /// Whether the state can be the innermost active state.
    pub fn can_be_innermost(&self) -> bool {
        !self.is_composite() || self.has_optional_substate()
    }

    /// The transitions the engine executes: event transitions always, event-less (direct or final)
    /// ones only from a state that can be the innermost active one.
    pub fn executed_transitions(&self) -> impl Iterator<Item = Transition<'a>> + 'a {
        let state = *self;
        self.transitions().filter(move |t| state.executes(t))
    }

    /// Whether the engine executes `transition` of this state, see [`Self::executed_transitions`].
    pub fn executes(&self, transition: &Transition<'_>) -> bool {
        transition.event().is_some() || self.can_be_innermost()
    }

    pub fn key(&self) -> String {
        self.qualified_name("::")
    }

    pub fn same_as(&self, other: &State<'_>) -> bool {
        self.id() == other.id()
    }

    pub fn data_type_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}Data", self.state_id_variant_ident())
    }

    pub fn substates_enum_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}States", self.state_id_variant_ident())
    }

    pub fn variant_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}", self.name().to_upper_camel_case())
    }

    /// Local holding the data of an active state.
    pub fn data_var(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}_data", self.function_ident())
    }

    /// Local holding the freshly created data of an entered state.
    pub fn new_data_var(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}_new", self.function_ident())
    }

    /// Local holding the active substates of a composite.
    pub fn sub_var(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}_sub", self.function_ident())
    }

    /// Struct holding the state's data (and active substates), named like its id.
    pub fn struct_ident(&self) -> proc_macro2::Ident {
        self.state_id_variant_ident()
    }
}

/// Path of the enum holding `state`'s variant: the FSM's states enum or its parent's substates.
pub fn enum_path(ctx: &GenerationContext, state: &State<'_>) -> Tokens {
    match state.parent() {
        Some(parent) => {
            let ident = parent.substates_enum_ident();
            quote::quote! { #ident }
        }
        None => {
            let ident = &ctx.idents.states_enum;
            quote::quote! { #ident }
        }
    }
}

/// Nests `fields` (the fields of the innermost state's struct) into the structs of its
/// ancestors, each wrapped into its variant. `ancestor_data` renders an ancestor's `data` field
/// (`None`: left out with `..`). Works for patterns and expressions alike.
pub fn nest(
    ctx: &GenerationContext,
    state: &State<'_>,
    fields: Tokens,
    ancestor_data: impl Fn(&State<'_>) -> Option<Tokens>,
) -> Tokens {
    nest_below(ctx, None, state, fields, ancestor_data)
}

/// Like [`nest`], but only into the ancestors below `outer` (`None`: the machine), giving the
/// value of the subtree of `outer`'s substates.
pub fn nest_below(
    ctx: &GenerationContext,
    outer: Option<&State<'_>>,
    state: &State<'_>,
    fields: Tokens,
    ancestor_data: impl Fn(&State<'_>) -> Option<Tokens>,
) -> Tokens {
    let depth = outer.map_or(0, |o| o.chain().len());
    let chain: Vec<_> = state.chain().into_iter().skip(depth).collect();
    let (innermost, ancestors) = chain.split_last().expect("state lies below `outer`");
    let mut nested = in_variant(ctx, innermost, fields);
    for ancestor in ancestors.iter().rev() {
        let substate = wrap_substates(ancestor, nested);
        let fields = match ancestor_data(ancestor) {
            Some(data) => quote::quote! { data: #data, substate: #substate },
            None => quote::quote! { substate: #substate, .. },
        };
        nested = in_variant(ctx, ancestor, fields);
    }
    nested
}

/// `state`'s struct with `fields`, wrapped into its variant.
pub fn in_variant(ctx: &GenerationContext, state: &State<'_>, fields: Tokens) -> Tokens {
    let path = enum_path(ctx, state);
    let variant = state.variant_ident();
    let state_struct = state.struct_ident();
    quote::quote! { #path::#variant(#state_struct { #fields }) }
}

/// Wraps a composite's substates value/pattern into `Some` if it is stored as `Option`.
pub fn wrap_substates(composite: &State<'_>, substates: Tokens) -> Tokens {
    if composite.has_optional_substate() {
        quote::quote! { Some(#substates) }
    } else {
        substates
    }
}

/// How the innermost state of a pattern is matched.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The state is active, whatever substates are: binds data and substates by value.
    Active,
    /// The state is the innermost active state (no substate active).
    Innermost,
}

/// Pattern matching `state` as active, binding the data of the state and its ancestors
/// (`<state>_data`) and, for `Reach::Active` composites, its substates (`<state>_sub`).
pub fn bind_pattern(ctx: &GenerationContext, state: &State<'_>, reach: Reach) -> Tokens {
    let data = state.data_var();
    let fields = match (state.is_composite(), reach) {
        (false, _) => quote::quote! { data: mut #data },
        (true, Reach::Active) => {
            let sub = state.sub_var();
            quote::quote! { data: mut #data, substate: mut #sub }
        }
        (true, Reach::Innermost) => quote::quote! { data: mut #data, substate: None },
    };
    nest(ctx, state, fields, |ancestor| {
        let data = ancestor.data_var();
        Some(quote::quote! { mut #data })
    })
}

/// Fields of a state's struct holding the data bound by [`bind_pattern`]: its `<state>_data` and,
/// for a composite, its substates (`<state>_sub`, or none if it is the innermost state).
pub fn bound_fields(state: &State<'_>, reach: Reach) -> Tokens {
    let data = state.data_var();
    match (state.is_composite(), reach) {
        (false, _) => quote::quote! { data: #data },
        (true, Reach::Active) => {
            let sub = state.sub_var();
            quote::quote! { data: #data, substate: #sub }
        }
        (true, Reach::Innermost) => quote::quote! { data: #data, substate: None },
    }
}

/// Renders the local holding an ancestor's data, for [`nest`] into an expression.
pub fn data_var_tokens(state: &State<'_>) -> Option<Tokens> {
    let data = state.data_var();
    Some(quote::quote! { #data })
}

/// Pattern matching `state` as the innermost active state, binding nothing.
pub fn innermost_wildcard_pattern(ctx: &GenerationContext, state: &State<'_>) -> Tokens {
    let fields = if state.is_composite() {
        quote::quote! { substate: None, .. }
    } else {
        quote::quote! { .. }
    };
    nest(ctx, state, fields, |_| None)
}

/// Rebuilds the value bound by [`bind_pattern`] with `Reach::Active`.
pub fn rebuild_active(ctx: &GenerationContext, state: &State<'_>) -> Tokens {
    nest(
        ctx,
        state,
        bound_fields(state, Reach::Active),
        data_var_tokens,
    )
}

/// What an external transition exits and enters, decided statically from its source and target.
pub struct TransitionPlan<'a> {
    pub source: State<'a>,
    /// Innermost state staying active (`None`: the machine itself).
    pub keep: Option<State<'a>>,
    /// States exited after the source's active substates, innermost first.
    pub exits: Vec<State<'a>>,
    /// States entered, outermost first, including the default entry of composites.
    pub enters: Vec<State<'a>>,
    /// States entered on the way to the target, outermost first, ending with the target (empty
    /// if the target is kept). The default entry below the target is left to its states enum.
    pub path: Vec<State<'a>>,
    /// The target if it is entered, its data is created by the transition's action.
    pub entered_target: Option<State<'a>>,
    /// Whether the machine ends (`--> [*]`).
    pub is_final: bool,
}

impl<'a> TransitionPlan<'a> {
    /// `None` for internal transitions, which neither exit nor enter.
    pub fn new(transition: &Transition<'a>) -> Option<Self> {
        let source = transition.source();
        match transition {
            Transition::Internal { .. } | Transition::Enter { .. } => None,
            Transition::Final { .. } => Some(Self {
                source,
                keep: None,
                exits: source.chain().into_iter().rev().collect(),
                enters: Vec::new(),
                path: Vec::new(),
                entered_target: None,
                is_final: true,
            }),
            Transition::Event { target, .. } | Transition::Direct { target, .. } => {
                Some(Self::between(source, *target))
            }
        }
    }

    fn between(source: State<'a>, target: State<'a>) -> Self {
        // A self transition leaves and re-enters its state, any other keeps the innermost state
        // containing both ends (local transitions keep the source or target they lie in)
        let keep = if source.same_as(&target) {
            source.parent()
        } else {
            common_ancestor(&source, &target)
        };
        let depth = keep.map_or(0, |k| k.chain().len());
        let exits = source.chain().into_iter().skip(depth).rev().collect();
        let path: Vec<_> = target.chain().into_iter().skip(depth).collect();
        let entered_target = path.last().copied();
        let mut enters = path.clone();
        enters.extend(default_descent(&target));
        Self {
            source,
            keep,
            exits,
            enters,
            path,
            entered_target,
            is_final: false,
        }
    }

    /// The initial entry of the machine: its top-level initial state and the default descent.
    pub fn initial(initial: State<'a>) -> Self {
        let mut enters = vec![initial];
        enters.extend(default_descent(&initial));
        Self {
            source: initial,
            keep: None,
            exits: Vec::new(),
            enters,
            path: vec![initial],
            entered_target: Some(initial),
            is_final: false,
        }
    }

    /// Whether `state`'s data is created by the transition's action (else by `Default`).
    pub fn creates(&self, state: &State<'_>, has_action: bool) -> bool {
        has_action && self.entered_target.is_some_and(|t| t.same_as(state))
    }

    /// Entered states whose data is not created by the transition, i.e. by `Default`.
    pub fn defaulted(&self, has_action: bool) -> impl Iterator<Item = &State<'a>> {
        self.enters
            .iter()
            .filter(move |s| !self.creates(s, has_action))
    }
}

/// Initial substates entered below `state`, outermost first.
fn default_descent<'a>(state: &State<'a>) -> Vec<State<'a>> {
    std::iter::successors(state.initial_substate(), |s| s.initial_substate()).collect()
}

fn common_ancestor<'a>(a: &State<'a>, b: &State<'a>) -> Option<State<'a>> {
    a.chain()
        .into_iter()
        .zip(b.chain())
        .take_while(|(x, y)| x.same_as(y))
        .map(|(x, _)| x)
        .last()
}

/// Keys of the states entered without their data being created by a transition action or by the
/// caller of `start`: their data type must implement `Default`.
pub fn defaulted_states(fsm: &crate::fsm::UmlFsm) -> std::collections::HashSet<String> {
    let initial = TransitionPlan::initial(fsm.initial_state());
    let transitions = fsm
        .states()
        .flat_map(|state| state.executed_transitions().collect::<Vec<_>>());
    let mut defaulted: std::collections::HashSet<String> =
        initial.defaulted(true).map(|state| state.key()).collect();
    for transition in transitions {
        if let Some(plan) = TransitionPlan::new(&transition) {
            let has_action = transition.action().is_some();
            defaulted.extend(plan.defaulted(has_action).map(|state| state.key()));
        }
    }
    defaulted
}

/// Rejects diagrams for which two generated items would get the same name, e.g. a state named
/// like the FSM.
pub fn check_generated_names(
    fsm: &crate::fsm::UmlFsm,
    idents: &crate::codegen::ident::Idents,
) -> crate::error::Result<()> {
    let state_names = fsm.states().flat_map(|state| {
        let substates = state.is_composite().then(|| state.substates_enum_ident());
        std::iter::once(state.struct_ident()).chain(substates)
    });
    let mut seen = std::collections::HashSet::new();
    match idents
        .generated_items()
        .into_iter()
        .chain(state_names)
        .find(|name| !seen.insert(name.to_string()))
    {
        Some(name) => Err(crate::error::Error::GeneratedNameClash {
            name: name.to_string(),
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsm::{Event, TransitionParameters, UmlFsm, UmlFsmBuilder};

    /// ```text
    /// [*] --> A
    /// state A { [*] --> A1
    ///           state A1 { [*] --> A11; A11 --> A12 : E1 }
    ///           A1 --> A2 : E2 }
    /// state B { B1 }                                  ' no initial: Option substates
    /// A --> A : SelfComposite;  A11 --> A11 : SelfLeaf
    /// A --> A12 : Into;  A12 --> A : Up;  A11 --> B1 : Across
    /// ```
    fn fsm() -> UmlFsm {
        let event = |source, target, name: &str| TransitionParameters::Event {
            source,
            target,
            event: Event::from(name),
            action: None,
            guard: None,
        };
        let mut b = UmlFsmBuilder::new("Fsm");
        b.add_transition(TransitionParameters::Enter { target: "A" });
        let a = b.add_state("A");
        b.set_scope(Some(a));
        b.add_transition(TransitionParameters::Enter { target: "A1" });
        let a1 = b.add_state("A1");
        b.set_scope(Some(a1));
        b.add_transition(TransitionParameters::Enter { target: "A11" });
        b.add_transition(event("A11", "A12", "E1"));
        b.set_scope(Some(a));
        b.add_transition(event("A1", "A2", "E2"));
        b.set_scope(None);
        let bb = b.add_state("B");
        b.set_scope(Some(bb));
        b.add_state("B1");
        b.set_scope(None);
        b.add_transition(event("A", "A", "SelfComposite"));
        b.add_transition(event("A11", "A11", "SelfLeaf"));
        b.add_transition(event("A", "A12", "Into"));
        b.add_transition(event("A12", "A", "Up"));
        b.add_transition(event("A11", "B1", "Across"));
        b.build().unwrap()
    }

    struct Expected<'e> {
        keep: Option<&'e str>,
        exits: &'e [&'e str],
        enters: &'e [&'e str],
        target: Option<&'e str>,
    }

    fn assert_plan(event: &str, expected: Expected) {
        let fsm = fsm();
        let transition = fsm
            .transitions()
            .find(|t| t.event().is_some_and(|e| e.0 == event))
            .unwrap();
        let plan = TransitionPlan::new(&transition).unwrap();
        let keys = |states: &[State]| states.iter().map(State::key).collect::<Vec<_>>();
        assert_eq!(plan.keep.map(|s| s.key()).as_deref(), expected.keep, "keep");
        assert_eq!(keys(&plan.exits), expected.exits, "exits");
        assert_eq!(keys(&plan.enters), expected.enters, "enters");
        let target = plan.entered_target.map(|s| s.key());
        assert_eq!(target.as_deref(), expected.target, "entered target");
    }

    #[test]
    fn self_transition_of_a_leaf_reenters_it() {
        assert_plan(
            "SelfLeaf",
            Expected {
                keep: Some("A::A1"),
                exits: &["A::A1::A11"],
                enters: &["A::A1::A11"],
                target: Some("A::A1::A11"),
            },
        );
    }

    #[test]
    fn self_transition_of_a_composite_reenters_it_with_default_descent() {
        assert_plan(
            "SelfComposite",
            Expected {
                keep: None,
                exits: &["A"],
                enters: &["A", "A::A1", "A::A1::A11"],
                target: Some("A"),
            },
        );
    }

    #[test]
    fn transition_into_own_substate_keeps_the_source() {
        assert_plan(
            "Into",
            Expected {
                keep: Some("A"),
                exits: &[],
                enters: &["A::A1", "A::A1::A12"],
                target: Some("A::A1::A12"),
            },
        );
    }

    #[test]
    fn transition_to_an_ancestor_keeps_it_and_reenters_its_default_descent() {
        assert_plan(
            "Up",
            Expected {
                keep: Some("A"),
                exits: &["A::A1::A12", "A::A1"],
                enters: &["A::A1", "A::A1::A11"],
                target: None,
            },
        );
    }

    #[test]
    fn transition_between_siblings_keeps_the_parent() {
        assert_plan(
            "E2",
            Expected {
                keep: Some("A"),
                exits: &["A::A1"],
                enters: &["A::A2"],
                target: Some("A::A2"),
            },
        );
    }

    #[test]
    fn transition_across_composites_exits_and_enters_up_to_the_machine() {
        assert_plan(
            "Across",
            Expected {
                keep: None,
                exits: &["A::A1::A11", "A::A1", "A"],
                enters: &["B", "B::B1"],
                target: Some("B::B1"),
            },
        );
    }

    #[test]
    fn data_of_states_not_created_by_the_action_is_defaulted() {
        let fsm = fsm();
        let into = fsm
            .transitions()
            .find(|t| t.event().is_some_and(|e| e.0 == "Into"))
            .unwrap();
        let plan = TransitionPlan::new(&into).unwrap();
        let keys = |has_action| {
            plan.defaulted(has_action)
                .map(State::key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(true), ["A::A1"]);
        assert_eq!(keys(false), ["A::A1", "A::A1::A12"]);
    }
}
