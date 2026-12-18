//! The transitions of the machine: event and direct transitions, and the deferral of events.

use crate::codegen::GenerationContext;
use crate::codegen::calls::{self, DataArg};
use crate::codegen::tree::{self, Reach, TransitionPlan};
use crate::fsm::{State, Transition};

type Tokens = proc_macro2::TokenStream;

pub fn generate_transitions(ctx: &GenerationContext) -> Tokens {
    let fsm_inner = &ctx.idents.fsm_inner;
    let action_trait = &ctx.idents.action_trait;
    let states_enum = &ctx.idents.states_enum;
    let event_enum = &ctx.idents.event_enum;
    let outcome = &ctx.idents.outcome_enum;

    let event_arms = post_order(ctx)
        .into_iter()
        .flat_map(|state| event_arms(ctx, &state));
    let direct_arms = ctx
        .fsm
        .states()
        .filter(State::can_be_innermost)
        .flat_map(|state| direct_arms(ctx, &state));
    let defer_event = generate_defer_event(ctx);

    quote::quote! {
        #[allow(unused_variables, unused_mut)]
        impl<A: #action_trait> #fsm_inner<A> {
            // Transitions based on an event. Arms of substates come before those of their
            // composite state, so an event not handled by (or guarded out in) a substate falls
            // through to its parent. Within a state guarded transitions come first, an unguarded
            // one is the default.
            // Order within a transition: guard, action (creating the target's data), exit, enter.
            fn transition(actions: &mut A, state: #states_enum<A>, event: #event_enum<A>) -> #outcome<A> {
                match (state, event) {
                    #(#event_arms)*
                    #[allow(unreachable_patterns)]
                    (state, _) => #outcome::Unchanged(state),
                }
            }

            // Direct transitions of the innermost active state, not based on an event
            fn direct_transition(actions: &mut A, state: #states_enum<A>) -> #outcome<A> {
                match state {
                    #(#direct_arms)*
                    #[allow(unreachable_patterns)]
                    state => #outcome::Unchanged(state),
                }
            }

            #defer_event
        }
    }
}

/// States with descendants before their ancestors.
fn post_order<'a>(ctx: &GenerationContext<'a>) -> Vec<State<'a>> {
    fn visit<'a>(state: State<'a>, out: &mut Vec<State<'a>>) {
        for substate in state.substates() {
            visit(substate, out);
        }
        out.push(state);
    }
    let mut out = Vec::new();
    for state in ctx.fsm.states().filter(|s| s.parent().is_none()) {
        visit(state, &mut out);
    }
    out
}

/// The state's transitions with guarded ones first: an unguarded transition is the default,
/// taken only if no guard on the same trigger matches, whatever the declaration order.
fn guarded_first<'a>(state: &State<'a>) -> Vec<Transition<'a>> {
    let mut transitions: Vec<_> = state.executed_transitions().collect();
    transitions.sort_by_key(|t| t.guard().is_none());
    transitions
}

fn event_arms(ctx: &GenerationContext, state: &State<'_>) -> Vec<Tokens> {
    let event_enum = &ctx.idents.event_enum;
    guarded_first(state)
        .into_iter()
        .filter_map(|transition| {
            let event = transition.event()?.ident();
            let pattern = tree::bind_pattern(ctx, state, Reach::Active);
            let guard = guard(ctx, &transition, true);
            let body = match TransitionPlan::new(&transition) {
                Some(plan) => external_body(ctx, &transition, &plan, Reach::Active),
                None => internal_body(ctx, &transition),
            };
            Some(quote::quote! {
                (#pattern, #event_enum::#event(params)) #guard => { #body }
            })
        })
        .collect()
}

fn direct_arms(ctx: &GenerationContext, state: &State<'_>) -> Vec<Tokens> {
    guarded_first(state)
        .into_iter()
        .filter(|t| t.event().is_none())
        .filter_map(|transition| {
            let plan = TransitionPlan::new(&transition)?;
            let pattern = tree::bind_pattern(ctx, state, Reach::Innermost);
            let guard = guard(ctx, &transition, false);
            let body = external_body(ctx, &transition, &plan, Reach::Innermost);
            Some(quote::quote! { #pattern #guard => { #body } })
        })
        .collect()
}

fn guard(ctx: &GenerationContext, transition: &Transition<'_>, with_event: bool) -> Tokens {
    match transition.guard() {
        Some(guard) => {
            let data = DataArg::owned_data_of(&transition.source().chain());
            let call = calls::call(ctx, guard, &data, with_event);
            quote::quote! { if #call }
        }
        None => quote::quote! {},
    }
}

fn internal_body(ctx: &GenerationContext, transition: &Transition<'_>) -> Tokens {
    let outcome = &ctx.idents.outcome_enum;
    let source = transition.source();
    let action = transition.action().map(|action| {
        let data = DataArg::owned_data_of(&source.chain());
        let call = calls::call(ctx, action, &data, true);
        quote::quote! { #call; }
    });
    let state = tree::rebuild_active(ctx, &source);
    quote::quote! {
        #action
        #outcome::Unchanged(#state)
    }
}

fn external_body(
    ctx: &GenerationContext,
    transition: &Transition<'_>,
    plan: &TransitionPlan<'_>,
    reach: Reach,
) -> Tokens {
    let outcome = &ctx.idents.outcome_enum;
    let action = transition.action().map(|action| {
        let data = DataArg::owned_data_of(&plan.source.chain());
        let call = calls::call(ctx, action, &data, transition.event().is_some());
        match plan.entered_target {
            Some(target) => {
                let var = target.new_data_var();
                quote::quote! { let #var = #call; }
            }
            None => quote::quote! { #call; },
        }
    });
    let exit = exit(ctx, plan, reach);
    if plan.is_final {
        return quote::quote! {
            #action
            #exit
            #outcome::Ended
        };
    }
    let (enter, state) = enter(ctx, plan, transition.action().is_some());
    quote::quote! {
        #action
        #exit
        #enter
        #outcome::Changed(#state)
    }
}

/// Exits the states left by the transition, through the `exit` of the outermost one's states
/// enum, which exits its substates first.
fn exit(ctx: &GenerationContext, plan: &TransitionPlan<'_>, reach: Reach) -> Tokens {
    let source = &plan.source;
    let kept = plan.keep.map(|k| k.chain()).unwrap_or_default();
    let kept_args = DataArg::owned_data_of(&kept);
    let args = calls::mut_args(&kept_args);
    if plan.exits.is_empty() {
        // the source is kept, only its substates are left
        if reach == Reach::Innermost || !source.is_composite() {
            return quote::quote! {};
        }
        let sub = source.sub_var();
        return if source.has_optional_substate() {
            quote::quote! {
                if let Some(substates) = #sub {
                    substates.exit(actions, #(#args),*);
                }
            }
        } else {
            quote::quote! { #sub.exit(actions, #(#args),*); }
        };
    }
    let fields = tree::bound_fields(source, reach);
    let left = tree::nest_below(
        ctx,
        plan.keep.as_ref(),
        source,
        fields,
        tree::data_var_tokens,
    );
    quote::quote! { #left.exit(actions, #(#args),*); }
}

/// Creates the data of the states entered on the way to the target and runs their entry actions,
/// then enters the target, which enters its initial substates. Returns the statements and the
/// new state.
fn enter(ctx: &GenerationContext, plan: &TransitionPlan<'_>, has_action: bool) -> (Tokens, Tokens) {
    let kept = plan.keep.map(|k| k.chain()).unwrap_or_default();
    let mut args = DataArg::owned_data_of(&kept);
    let mut statements = Vec::new();

    let Some((target, intermediates)) = plan.path.split_last() else {
        // the target is kept: restart its substates
        let keep = plan.keep.expect("a kept target");
        let substate = match keep.initial_substate() {
            Some(initial) => {
                let substates_enum = keep.substates_enum_ident();
                let variant = initial.variant_ident();
                let initial_struct = initial.struct_ident();
                let enter_args = calls::mut_args(&args);
                let entered = quote::quote! {
                    #substates_enum::#variant(#initial_struct::enter(actions, #(#enter_args,)* Default::default()))
                };
                tree::wrap_substates(&keep, entered)
            }
            None => quote::quote! { None },
        };
        statements.push(quote::quote! { let entered = #substate; });
        let data = keep.data_var();
        let state = tree::nest(
            ctx,
            &keep,
            quote::quote! { data: #data, substate: entered },
            tree::data_var_tokens,
        );
        return (quote::quote! { #(#statements)* }, state);
    };

    for state in intermediates {
        let var = state.new_data_var();
        statements.push(quote::quote! { let mut #var = Default::default(); });
        args.push(DataArg::owned(var));
        if let Some(action) = state.enter_action() {
            let call = calls::call(ctx, action, &args, false);
            statements.push(quote::quote! { #call; });
        }
    }
    let data = if plan.creates(target, has_action) {
        let var = target.new_data_var();
        quote::quote! { #var }
    } else {
        quote::quote! { Default::default() }
    };
    let target_struct = target.struct_ident();
    let enter_args = calls::mut_args(&args);
    statements.push(quote::quote! {
        let entered = #target_struct::enter(actions, #(#enter_args,)* #data);
    });

    // wrap the entered target into its variant, the intermediates, then the kept states
    let path = tree::enum_path(ctx, target);
    let variant = target.variant_ident();
    let mut value = quote::quote! { #path::#variant(entered) };
    for state in intermediates.iter().rev() {
        let data = state.new_data_var();
        let substate = tree::wrap_substates(state, value);
        value = tree::in_variant(
            ctx,
            state,
            quote::quote! { data: #data, substate: #substate },
        );
    }
    let state = match plan.keep {
        None => value,
        Some(keep) => {
            let data = keep.data_var();
            let substate = tree::wrap_substates(&keep, value);
            tree::nest(
                ctx,
                &keep,
                quote::quote! { data: #data, substate: #substate },
                tree::data_var_tokens,
            )
        }
    };
    (quote::quote! { #(#statements)* }, state)
}

fn generate_defer_event(ctx: &GenerationContext) -> Tokens {
    if !ctx.deferred.enabled {
        return quote::quote! {};
    }
    let states_enum = &ctx.idents.states_enum;
    let event_enum = &ctx.idents.event_enum;
    let arms = ctx
        .fsm
        .states()
        .filter(State::can_be_innermost)
        .filter_map(|state| {
            let events: Vec<_> = state
                .deferred_events()
                .map(|event| {
                    let ident = event.ident();
                    quote::quote! { #event_enum::#ident(_) }
                })
                .collect();
            if events.is_empty() {
                return None;
            }
            let pattern = tree::innermost_wildcard_pattern(ctx, &state);
            Some(quote::quote! { (#pattern, #(#events)|*) => true, })
        });
    quote::quote! {
        fn defer_event(state: &#states_enum<A>, event: &#event_enum<A>) -> bool {
            match (state, event) {
                #(#arms)*
                _ => false,
            }
        }
    }
}
