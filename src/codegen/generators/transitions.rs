//! The transitions of the machine: event and direct transitions, and the deferral of events.

use crate::codegen::GenerationContext;
use crate::codegen::calls;
use crate::codegen::tree::{self, Reach, TransitionPlan};
use crate::fsm::{State, Transition};

type Tokens = proc_macro2::TokenStream;

pub fn generate_transitions(ctx: &GenerationContext) -> Tokens {
    let fsm_inner = &ctx.idents.fsm_inner;
    let action_trait = &ctx.idents.action_trait;
    let event_enum = &ctx.idents.event_enum;
    let region = &ctx.idents.region_enum;
    let outcome = &ctx.idents.transition_outcome_enum;

    let event_arms = post_order(ctx)
        .into_iter()
        .flat_map(|state| event_arms(ctx, &state));
    let direct_arms = ctx
        .fsm
        .states()
        .filter(State::can_be_innermost)
        .flat_map(|state| direct_arms(ctx, &state));
    let defer_event = generate_defer_event(ctx);
    let asyncness = ctx.asyncness.keyword();

    quote::quote! {
        #[allow(unused_variables, unreachable_patterns, irrefutable_let_patterns)]
        impl<A: #action_trait> #fsm_inner<A> {
            // Transitions based on an event, on the state in place. Arms of substates come before
            // those of their composite state, so an event not handled by (or guarded out in) a
            // substate falls through to its parent. Within a state guarded transitions come first,
            // an unguarded one is the default.
            // Steps of an external transition, the commit being the only change of the active
            // state: 1. guard (in the match guard), 2. action (creating the target's data),
            // 3. exit actions, 4. commit: replace the exited part with the target built by `new`
            // and owe its completion, 5. entry actions.
            #asyncness fn transition(&mut self, event: #event_enum<A>) -> #outcome {
                let #region::Active(state) = &mut self.state else {
                    return #outcome::Unhandled;
                };
                let (actions, events) = (&mut self.actions, &mut self.events);
                match (&mut *state, event) {
                    #(#event_arms)*
                    _ => #outcome::Unhandled,
                }
            }

            // Direct transitions of the innermost active state, not based on an event. Returns
            // whether one was taken. Same steps as `transition`.
            #asyncness fn direct_transition(&mut self) -> bool {
                let #region::Active(state) = &mut self.state else {
                    return false;
                };
                let (actions, events) = (&mut self.actions, &mut self.events);
                let taken = match &mut *state {
                    #(#direct_arms)*
                    _ => #outcome::Unhandled,
                };
                taken != #outcome::Unhandled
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
                Some(plan) => external_body(ctx, &transition, &plan),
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
            let body = external_body(ctx, &transition, &plan);
            Some(quote::quote! { #pattern #guard => { #body } })
        })
        .collect()
}

fn guard(ctx: &GenerationContext, transition: &Transition<'_>, with_event: bool) -> Tokens {
    match transition.guard() {
        Some(guard) => {
            let data = calls::data_of(&transition.source().chain());
            let call = calls::call(ctx, guard, &data, with_event);
            quote::quote! { if #call }
        }
        None => quote::quote! {},
    }
}

fn internal_body(ctx: &GenerationContext, transition: &Transition<'_>) -> Tokens {
    let outcome = &ctx.idents.transition_outcome_enum;
    let action = transition.action().map(|action| {
        let data = calls::data_of(&transition.source().chain());
        let call = calls::call(ctx, action, &data, true);
        quote::quote! { #call; }
    });
    quote::quote! {
        #action
        #outcome::Internal
    }
}

fn external_body(
    ctx: &GenerationContext,
    transition: &Transition<'_>,
    plan: &TransitionPlan<'_>,
) -> Tokens {
    let outcome = &ctx.idents.transition_outcome_enum;
    let region = &ctx.idents.region_enum;
    let awaited = ctx.asyncness.awaited();
    let action = transition.action().map(|action| {
        let data = calls::data_of(&plan.source.chain());
        let call = calls::call(ctx, action, &data, transition.event().is_some());
        match plan.entered_target {
            Some(target) => {
                let var = target.new_data_var();
                quote::quote! { let #var = #call; }
            }
            None => quote::quote! { #call; },
        }
    });
    if plan.is_final {
        return quote::quote! {
            #action
            state.exit(actions) #awaited;
            self.state = #region::Final;
            #outcome::Ended
        };
    }
    let subtree = subtree(ctx, plan, transition.action().is_some());
    let (kept, step) = match plan.keep {
        // the whole active state is exited and replaced
        None => (
            None,
            Step {
                exit: quote::quote! { state.exit(actions) #awaited; },
                commit: quote::quote! { *state = #subtree; },
                enter: quote::quote! { state.enter(actions) #awaited; },
            },
        ),
        // only the substates of the kept state are, reached again from the state in place
        Some(keep) => {
            let pattern = tree::bind_pattern(ctx, &keep, Reach::Active);
            let sub = keep.sub_var();
            let kept = calls::data_of(&keep.chain());
            let args: Vec<_> = calls::mut_args(&kept).collect();
            let on_substates = |step: Tokens| {
                if keep.has_optional_substate() {
                    quote::quote! {
                        if let Some(substates) = #sub.as_mut() {
                            substates.#step(actions, #(#args),*) #awaited;
                        }
                    }
                } else {
                    quote::quote! { #sub.#step(actions, #(#args),*) #awaited; }
                }
            };
            (
                Some(pattern),
                Step {
                    exit: on_substates(quote::quote! { exit }),
                    commit: quote::quote! { *#sub = #subtree; },
                    enter: on_substates(quote::quote! { enter }),
                },
            )
        }
    };
    let Step {
        exit,
        commit,
        enter,
    } = step;
    let changed = quote::quote! {
        #exit
        #commit
        owe_completion(events);
        #enter
        #outcome::Changed
    };
    match kept {
        None => quote::quote! { #action #changed },
        // The arm matched the kept state already, so the else never runs. It yields `Unhandled`
        // instead of panicking: the generated code panics nowhere.
        Some(pattern) => quote::quote! {
            #action
            if let #pattern = &mut *state { #changed } else { #outcome::Unhandled }
        },
    }
}

/// The statements exiting, replacing and entering the exited part of the active state.
struct Step {
    exit: Tokens,
    commit: Tokens,
    enter: Tokens,
}

/// The part of the active state replacing the exited one: the states entered on the way to the
/// target with `Default` data, then the target built by `new` (with the data created by the
/// action, else `Default`), which builds its initial substates. If the target is kept, its initial
/// substates.
fn subtree(ctx: &GenerationContext, plan: &TransitionPlan<'_>, has_action: bool) -> Tokens {
    let Some((target, intermediates)) = plan.path.split_last() else {
        let keep = plan.keep.expect("a kept target");
        return match keep.initial_substate() {
            Some(initial) => tree::wrap_substates(
                &keep,
                tree::built(ctx, &initial, quote::quote! { Default::default() }),
            ),
            None => quote::quote! { None },
        };
    };
    let data = if plan.creates(target, has_action) {
        let var = target.new_data_var();
        quote::quote! { #var }
    } else {
        quote::quote! { Default::default() }
    };
    let mut value = tree::built(ctx, target, data);
    for state in intermediates.iter().rev() {
        let substate = tree::wrap_substates(state, value);
        value = tree::in_variant(
            ctx,
            state,
            quote::quote! { data: Default::default(), substate: #substate },
        );
    }
    match plan.keep {
        Some(keep) => tree::wrap_substates(&keep, value),
        None => value,
    }
}

fn generate_defer_event(ctx: &GenerationContext) -> Tokens {
    let states_enum = &ctx.idents.states_enum;
    let event_enum = &ctx.idents.event_enum;
    let patterns: Vec<_> = ctx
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
            Some(quote::quote! { (#pattern, #(#events)|*) })
        })
        .collect();
    let body = if patterns.is_empty() {
        quote::quote! { false }
    } else {
        quote::quote! { matches!((state, event), #(#patterns)|*) }
    };
    quote::quote! {
        fn defer_event(state: &#states_enum<A>, event: &#event_enum<A>) -> bool {
            #body
        }
    }
}
