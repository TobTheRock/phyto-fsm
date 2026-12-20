use crate::codegen::{GenerationContext, extract, tree};
use crate::fsm::Transition;

/// Whether the diagram has a top-level final state. The builder moves the final states of
/// substates onto their composite's completion transitions, so every final state left is one.
fn can_end(ctx: &GenerationContext) -> bool {
    ctx.fsm
        .transitions()
        .any(|transition| matches!(transition, Transition::Final { .. }))
}

pub fn generate_fsm(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let machine = generate_machine(ctx);
    let internals = generate_internals(ctx);
    quote::quote! {
        #machine
        #internals
    }
}

/// The public machine: struct, start, accessors and event methods.
fn generate_machine(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let fsm = &ctx.idents.fsm;
    let fsm_inner = &ctx.idents.fsm_inner;
    let action = &ctx.idents.action_trait;
    let states_enum = &ctx.idents.states_enum;
    let event_enum = &ctx.idents.event_enum;
    let event_params_trait = &ctx.idents.event_params_trait;
    let region = &ctx.idents.region_enum;
    let event_outcome = &ctx.idents.event_outcome_enum;
    let (asyncness, awaited) = (ctx.asyncness.keyword(), ctx.asyncness.awaited());

    let initial = ctx.fsm.initial_state();
    let initial_data = initial.data_type_ident();
    let initial_doc = format!(
        "Starts the machine in `{}` with the given data. This may already trigger actions.",
        initial.key()
    );
    let initial_default_doc = format!(
        "Starts the machine in `{}` with default data. This may already trigger actions.",
        initial.key()
    );

    let state_of = if can_end(ctx) {
        quote::quote! {
            #[doc = "Returns the active states with their data. If the FSM has ended None is returned."]
            pub fn state_of<A: #action>(fsm: &#fsm<A>) -> Option<&#states_enum<A>> {
                match &fsm.0.state {
                    #region::Active(state) => Some(state),
                    #region::Final => None,
                }
            }
        }
    } else {
        quote::quote! {
            #[doc = "Returns the active states with their data. The diagram has no final state, so the machine never ends."]
            pub fn state_of<A: #action>(fsm: &#fsm<A>) -> &#states_enum<A> {
                match &fsm.0.state {
                    #region::Active(state) => state,
                    #region::Final(never) => match *never {},
                }
            }
        }
    };

    let methods = extract::events(ctx.fsm).map(|event| {
        let fn_ident = event.method_ident();
        let event_ident = event.ident();
        let params_ident = event.params_ident();
        let doc = format!("Triggers a `{}` event", event.ident());
        quote::quote! {
            #[doc = #doc]
            pub #asyncness fn #fn_ident(&mut self, params: <A as #event_params_trait>::#params_ident) -> #event_outcome {
                self.0.run_event_loop(#event_enum::#event_ident(params)) #awaited
            }
        }
    });

    quote::quote! {
        #[doc = "What happened to an event"]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum #event_outcome {
            #[doc = "A transition (external or internal) ran for it"]
            Handled,
            #[doc = "It was queued, and is processed after the next state change"]
            Deferred,
            #[doc = "Nothing handled it: no transition for it in the active state, every guard was false, or the machine has ended"]
            Discarded,
        }

        pub struct #fsm<A: #action>(#fsm_inner<A>);

        #[doc = #initial_doc]
        pub #asyncness fn start<A: #action>(actions: A, initial: A::#initial_data) -> #fsm<A> {
            #fsm(#fsm_inner::start(actions, initial) #awaited)
        }

        #[doc = #initial_default_doc]
        pub #asyncness fn start_default<A: #action>(actions: A) -> #fsm<A>
        where
            A::#initial_data: Default,
        {
            start(actions, Default::default()) #awaited
        }

        #[doc = "Resumes the machine in the given states with their data, e.g. restored from a database. No action runs: the states count as entered and their direct transitions as already tried."]
        pub fn resume<A: #action>(actions: A, state: #states_enum<A>) -> #fsm<A> {
            #fsm(#fsm_inner {
                actions,
                state: #region::Active(state),
                events: std::collections::VecDeque::new(),
            })
        }

        // Accessors are free functions rather than methods, so they can't clash with the event
        // methods of the machine.

        #state_of

        #[doc = "Returns the shared context, without access to the actions"]
        pub fn context<A: #action>(fsm: &#fsm<A>) -> &A::Context {
            fsm.0.actions.as_ref()
        }

        impl<A> #fsm<A>
        where
            A: #action,
        {
            #(#methods)*
        }
    }
}

/// The machine's internals: the region holding the state, the event queue and the event loop
/// running transitions.
fn generate_internals(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let fsm_inner = &ctx.idents.fsm_inner;
    let action = &ctx.idents.action_trait;
    let states_enum = &ctx.idents.states_enum;
    let event_enum = &ctx.idents.event_enum;
    let region = &ctx.idents.region_enum;
    let outcome = &ctx.idents.transition_outcome_enum;
    let queued = &ctx.idents.queued_enum;
    let event_outcome = &ctx.idents.event_outcome_enum;
    let (asyncness, awaited) = (ctx.asyncness.keyword(), ctx.asyncness.awaited());

    let initial = ctx.fsm.initial_state();
    let initial_data = initial.data_type_ident();
    let initial_state = tree::built(ctx, &initial, quote::quote! { initial });
    // Without a final state, `Final` holds an uninhabited type: it can't be built, and a match
    // on the region needs no value for it.
    let final_variant = if can_end(ctx) {
        quote::quote! { Final }
    } else {
        quote::quote! { Final(std::convert::Infallible) }
    };
    let Logging {
        current,
        capture_event,
        log_event,
        capture_direct,
        log_direct,
        log_deferral,
    } = logging(ctx);

    quote::quote! {
        // An entry of the event queue. The completion is kept apart from the diagram's events, so
        // it can't clash with an event called `Completion`.
        enum #queued<A: #action> {
            // The active state has been entered, its direct transitions are due
            Completion,
            // A deferred event
            Event(#event_enum<A>),
        }

        // A region is either in one of its states or has reached its final state. The machine is
        // the top-level region. Kept apart from the diagram's states, so `Final` can't clash with
        // a state name. With the state changed in place, `Final` only ever means "ended".
        enum #region<S> {
            Active(S),
            #[allow(dead_code)]
            #final_variant,
        }

        // What one transition step did. The state itself stays in the machine.
        #[derive(PartialEq)]
        #[allow(dead_code)]
        enum #outcome {
            // no transition for the event, or every guard was false
            Unhandled,
            // an internal transition ran, the state is unchanged
            Internal,
            // an external transition, may enable direct transitions
            Changed,
            // the machine reached its final state
            Ended,
        }

        struct #fsm_inner<A: #action> {
            actions: A,
            state: #region<#states_enum<A>>,
            // Events waiting to be processed: a `Completion` at the front, owed since the last
            // commit, then the deferred events.
            events: std::collections::VecDeque<#queued<A>>,
        }

        // Called at every commit, in the same step: the entered state's direct transitions are
        // due. Idempotent, so a chain of direct transitions keeps a single completion.
        fn owe_completion<A: #action>(events: &mut std::collections::VecDeque<#queued<A>>) {
            if !matches!(events.front(), Some(#queued::Completion)) {
                events.push_front(#queued::Completion);
            }
        }

        impl<A> #fsm_inner<A>
        where
            A: #action,
        {
            #asyncness fn start(actions: A, initial: A::#initial_data) -> Self {
                let mut fsm = Self {
                    actions,
                    state: #region::Active(#initial_state),
                    events: std::collections::VecDeque::from([#queued::Completion]),
                };
                if let #region::Active(state) = &mut fsm.state {
                    state.enter(&mut fsm.actions) #awaited;
                }
                fsm.complete() #awaited;
                fsm
            }

            // --- Events ---

            // Processes the event, then the events deferred before it, taken one at a time.
            // Returns the outcome of `event` itself.
            #asyncness fn run_event_loop(&mut self, event: #event_enum<A>) -> #event_outcome {
                self.complete() #awaited;
                let deferred = self.events.len();
                let outcome = self.process_event(event) #awaited;
                for _ in 0..deferred {
                    // A completion is always handled right after its commit, so only events are left
                    let Some(#queued::Event(event)) = self.events.pop_front() else {
                        break;
                    };
                    self.process_event(event) #awaited;
                }
                outcome
            }

            #asyncness fn process_event(&mut self, event: #event_enum<A>) -> #event_outcome {
                let Some(event) = self.try_defer_event(event) else {
                    return #event_outcome::Deferred;
                };
                #capture_event
                let outcome = self.transition(event) #awaited;
                if outcome == #outcome::Changed || outcome == #outcome::Ended {
                    #log_event
                    self.complete() #awaited;
                }
                match outcome {
                    #outcome::Unhandled => #event_outcome::Discarded,
                    _ => #event_outcome::Handled,
                }
            }

            fn try_defer_event(&mut self, event: #event_enum<A>) -> Option<#event_enum<A>> {
                let #region::Active(state) = &self.state else {
                    return Some(event);
                };
                if Self::defer_event(state, &event) {
                    #log_deferral
                    self.events.push_back(#queued::Event(event));
                    None
                } else {
                    Some(event)
                }
            }

            // --- Direct transitions ---

            // Handles the completion at the front of the queue: takes the direct transitions of
            // the active state, one after another. The completion is removed once none is taken.
            #asyncness fn complete(&mut self) {
                while matches!(self.events.front(), Some(#queued::Completion)) {
                    #capture_direct
                    if self.direct_transition() #awaited {
                        #log_direct
                    } else {
                        self.events.pop_front();
                    }
                }
            }

            #current
        }
    }
}

/// Logging of transitions, empty without a log level.
#[derive(Default)]
struct Logging {
    current: proc_macro2::TokenStream,
    capture_event: proc_macro2::TokenStream,
    log_event: proc_macro2::TokenStream,
    capture_direct: proc_macro2::TokenStream,
    log_direct: proc_macro2::TokenStream,
    log_deferral: proc_macro2::TokenStream,
}

fn logging(ctx: &GenerationContext) -> Logging {
    let Some(level) = ctx.log_level else {
        return Logging::default();
    };
    let level = log_level_token(level);
    let region = &ctx.idents.region_enum;
    let name = ctx.fsm.name();
    let log_event = format!("{name}: {{}} -[{{}}]-> {{}}");
    let log_direct = format!("{name}: {{}} -[direct]-> {{}}");
    let log_deferral = format!("{name}: deferring event {{}}");
    Logging {
        current: quote::quote! {
            // Name of the active state for logging
            fn current(&self) -> String {
                match &self.state {
                    #region::Active(state) => state.id().to_string(),
                    // matches the unit and the uninhabited `Final` alike
                    #region::Final { .. } => "[*]".to_string(),
                }
            }
        },
        capture_event: quote::quote! { let (from, event_name) = (self.current(), event.to_string()); },
        log_event: quote::quote! { ::log::log!(#level, #log_event, from, event_name, self.current()); },
        capture_direct: quote::quote! { let from = self.current(); },
        log_direct: quote::quote! { ::log::log!(#level, #log_direct, from, self.current()); },
        log_deferral: quote::quote! { ::log::log!(#level, #log_deferral, event); },
    }
}

pub fn log_level_token(level: log::Level) -> proc_macro2::TokenStream {
    match level {
        log::Level::Error => quote::quote! {log::Level::Error},
        log::Level::Warn => quote::quote! {log::Level::Warn},
        log::Level::Info => quote::quote! {log::Level::Info},
        log::Level::Debug => quote::quote! {log::Level::Debug},
        log::Level::Trace => quote::quote! {log::Level::Trace},
    }
}
