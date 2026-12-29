use crate::codegen::{GenerationContext, extract, tree};
use crate::fsm::Transition;

/// Whether the diagram has a top-level final state. The builder moves the final states of
/// substates onto their composite's completion transitions, so every final state left is one.
pub fn can_end(ctx: &GenerationContext) -> bool {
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
    let Hooks {
        active,
        from_event,
        from_direct,
        report_event,
        report_direct,
    } = hooks(ctx);
    let log_deferral = log(ctx, "deferring event {}", quote::quote! { event.id() });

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
                #from_event
                let id = event.id();
                match self.transition(event) #awaited {
                    #outcome::Unhandled => {
                        self.actions.on_discarded(from, id);
                        #event_outcome::Discarded
                    }
                    #outcome::Internal => {
                        self.actions.on_transition(from, from, Some(id));
                        #event_outcome::Handled
                    }
                    #outcome::Changed | #outcome::Ended => {
                        #report_event
                        self.complete() #awaited;
                        #event_outcome::Handled
                    }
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
                    #from_direct
                    if self.direct_transition() #awaited {
                        #report_direct
                    } else {
                        self.events.pop_front();
                    }
                }
            }

            #active
        }
    }
}

/// The calls of the hooks, with the logging of transitions.
struct Hooks {
    // `fn active`, the id of the innermost active state
    active: proc_macro2::TokenStream,
    // `from`, the innermost active state before an event or a direct transition
    from_event: proc_macro2::TokenStream,
    from_direct: proc_macro2::TokenStream,
    // reports a state change from `from`
    report_event: proc_macro2::TokenStream,
    report_direct: proc_macro2::TokenStream,
}

type Tokens = proc_macro2::TokenStream;

fn hooks(ctx: &GenerationContext) -> Hooks {
    if can_end(ctx) {
        hooks_with_end(ctx)
    } else {
        hooks_without_end(ctx)
    }
}

/// The diagram has no final state: every state change is reported by `on_transition`
fn hooks_without_end(ctx: &GenerationContext) -> Hooks {
    let region = &ctx.idents.region_enum;
    let state_id = &ctx.idents.state_id_enum;
    let report = |event: Tokens, log: Tokens| {
        quote::quote! {
            let to = self.active();
            #log
            self.actions.on_transition(from, to, #event);
        }
    };
    let from = quote::quote! { let from = self.active(); };
    Hooks {
        active: quote::quote! {
            // Id of the innermost active state, for the hooks and logging. The diagram has no
            // final state, so there always is one.
            fn active(&self) -> #state_id {
                match &self.state {
                    #region::Active(state) => state.id(),
                    #region::Final(never) => match *never {},
                }
            }
        },
        from_event: from.clone(),
        from_direct: from,
        report_event: report(
            quote::quote! { Some(id) },
            log_event(ctx, quote::quote! { to }),
        ),
        report_direct: report(
            quote::quote! { None },
            log_direct(ctx, quote::quote! { to }),
        ),
    }
}

/// The diagram can end: reaching the final state is reported by `on_end` instead of
/// `on_transition`, and an ended machine reports nothing
fn hooks_with_end(ctx: &GenerationContext) -> Hooks {
    let region = &ctx.idents.region_enum;
    let state_id = &ctx.idents.state_id_enum;
    let event_outcome = &ctx.idents.event_outcome_enum;
    let report = |event: Tokens, log: fn(&GenerationContext, Tokens) -> Tokens| {
        let log_to = log(ctx, quote::quote! { to });
        let log_end = log(ctx, quote::quote! { "[*]" });
        quote::quote! {
            match self.active() {
                Some(to) => {
                    #log_to
                    self.actions.on_transition(from, to, #event);
                }
                None => {
                    #log_end
                    self.actions.on_end(from, #event);
                }
            }
        }
    };
    Hooks {
        active: quote::quote! {
            // Id of the innermost active state, for the hooks and logging. None once ended.
            fn active(&self) -> Option<#state_id> {
                match &self.state {
                    #region::Active(state) => Some(state.id()),
                    #region::Final => None,
                }
            }
        },
        from_event: quote::quote! {
            // An ended machine handles no event, and no hook reports it
            let Some(from) = self.active() else {
                return #event_outcome::Discarded;
            };
        },
        from_direct: quote::quote! {
            let Some(from) = self.active() else {
                self.events.pop_front();
                break;
            };
        },
        report_event: report(quote::quote! { Some(id) }, log_event),
        report_direct: report(quote::quote! { None }, log_direct),
    }
}

/// Logs a transition from `from` on the event `id` to `to`
fn log_event(ctx: &GenerationContext, to: Tokens) -> Tokens {
    log(ctx, "{} -[{}]-> {}", quote::quote! { from, id, #to })
}

/// Logs a direct transition from `from` to `to`
fn log_direct(ctx: &GenerationContext, to: Tokens) -> Tokens {
    log(ctx, "{} -[direct]-> {}", quote::quote! { from, #to })
}

/// A log statement of the machine, empty without a log level.
fn log(
    ctx: &GenerationContext,
    format: &str,
    args: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    let Some(level) = ctx.log_level else {
        return quote::quote! {};
    };
    let level = log_level_token(level);
    let format = format!("{}: {format}", ctx.fsm.name());
    quote::quote! { ::log::log!(#level, #format, #args); }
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
