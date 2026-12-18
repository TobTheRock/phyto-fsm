use crate::codegen::{GenerationContext, extract};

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
    let entry_method = &ctx.deferred.entry_method;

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

    let methods = extract::events(ctx.fsm).map(|event| {
        let fn_ident = event.method_ident();
        let event_ident = event.ident();
        let params_ident = event.params_ident();
        let doc = format!("Triggers a `{}` event", event.ident());
        quote::quote! {
            #[doc = #doc]
            pub fn #fn_ident(&mut self, params: <A as #event_params_trait>::#params_ident) {
                self.0.#entry_method(#event_enum::#event_ident(params));
            }
        }
    });

    quote::quote! {
        pub struct #fsm<A: #action>(#fsm_inner<A>);

        #[doc = #initial_doc]
        pub fn start<A: #action>(actions: A, initial: A::#initial_data) -> #fsm<A> {
            #fsm(#fsm_inner::start(actions, initial))
        }

        #[doc = #initial_default_doc]
        pub fn start_default<A: #action>(actions: A) -> #fsm<A>
        where
            A::#initial_data: Default,
        {
            start(actions, Default::default())
        }

        // Accessors are free functions rather than methods, so they can't clash with the event
        // methods of the machine.

        #[doc = "Returns the active states with their data. If the FSM has ended None is returned."]
        pub fn state_of<A: #action>(fsm: &#fsm<A>) -> Option<&#states_enum<A>> {
            match &fsm.0.state {
                #region::Active(state) => Some(state),
                #region::Final => None,
            }
        }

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

/// The machine's internals: the region holding the state, the outcome of a transition and the
/// event loop running transitions.
fn generate_internals(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let fsm_inner = &ctx.idents.fsm_inner;
    let action = &ctx.idents.action_trait;
    let states_enum = &ctx.idents.states_enum;
    let event_enum = &ctx.idents.event_enum;
    let region = &ctx.idents.region_enum;
    let outcome = &ctx.idents.outcome_enum;

    let deferred_field = &ctx.deferred.fsm_field;
    let deferred_init = &ctx.deferred.fsm_init_field;
    let entry_point = &ctx.deferred.entry_point;
    let initial = ctx.fsm.initial_state();
    let initial_data = initial.data_type_ident();
    let initial_variant = initial.variant_ident();
    let initial_struct = initial.struct_ident();
    let (capture_event, log_event, log_direct) = log_statements(ctx);

    quote::quote! {
        // A region is either in one of its states or has reached its final state. The machine is
        // the top-level region. Kept apart from the diagram's states, so `Final` can't clash with
        // a state name. `Final` is also the placeholder while a transition is in progress.
        enum #region<S> {
            Active(S),
            Final,
        }

        // Outcome of handling an event: the state is moved through the handler and handed back
        #[allow(dead_code)]
        enum #outcome<A: #action> {
            // ignored or internal transition
            Unchanged(#states_enum<A>),
            // external transition, may enable direct transitions
            Changed(#states_enum<A>),
            // the machine reached its final state
            Ended,
        }

        struct #fsm_inner<A: #action> {
            actions: A,
            state: #region<#states_enum<A>>,
            #deferred_field
        }

        impl<A> #fsm_inner<A>
        where
            A: #action,
        {
            fn start(mut actions: A, initial: A::#initial_data) -> Self {
                let state = #states_enum::#initial_variant(#initial_struct::enter(&mut actions, initial));
                let mut fsm = Self {
                    actions,
                    state: #region::Active(state),
                    #deferred_init
                };
                fsm.try_direct_transition();
                fsm
            }

            // --- Events ---

            #entry_point

            fn try_event_based_transition(&mut self, event: #event_enum<A>) -> bool {
                let Some(state) = self.take_state() else {
                    return false;
                };
                #capture_event
                let outcome = Self::transition(&mut self.actions, state, event);
                let changed = self.apply(outcome);
                #log_event
                changed
            }

            // --- Direct transitions ---

            fn try_direct_transition(&mut self) {
                while let Some(state) = self.take_state() {
                    let from = state.id();
                    let outcome = Self::direct_transition(&mut self.actions, state);
                    if !self.apply(outcome) {
                        return;
                    }
                    #log_direct
                }
            }

            // --- State handling ---

            // Moves the state out for a transition, leaving `Final` behind until it is put back.
            // None if the machine has ended.
            fn take_state(&mut self) -> Option<#states_enum<A>> {
                match std::mem::replace(&mut self.state, #region::Final) {
                    #region::Active(state) => Some(state),
                    #region::Final => None,
                }
            }

            // Puts the outcome of a transition back, returns whether the state changed.
            fn apply(&mut self, outcome: #outcome<A>) -> bool {
                match outcome {
                    #outcome::Unchanged(state) => {
                        self.state = #region::Active(state);
                        false
                    }
                    #outcome::Changed(state) => {
                        self.state = #region::Active(state);
                        true
                    }
                    #outcome::Ended => true,
                }
            }
        }
    }
}

/// Logging of transitions, empty without a log level.
fn log_statements(
    ctx: &GenerationContext,
) -> (
    proc_macro2::TokenStream,
    proc_macro2::TokenStream,
    proc_macro2::TokenStream,
) {
    let Some(level) = ctx.log_level else {
        return Default::default();
    };
    let level = log_level_token(level);
    let region = &ctx.idents.region_enum;
    let log_event = format!("{}: {{}} -[{{}}]-> {{}}", ctx.fsm.name());
    let log_direct = format!("{}: {{}} -[direct]-> {{}}", ctx.fsm.name());
    let current = quote::quote! {
        match &self.state {
            #region::Active(state) => state.id().to_string(),
            #region::Final => "[*]".to_string(),
        }
    };
    (
        quote::quote! { let (from, event_name) = (state.id(), event.to_string()); },
        quote::quote! {
            if changed {
                ::log::log!(#level, #log_event, from, event_name, #current);
            }
        },
        quote::quote! {
            ::log::log!(#level, #log_direct, from, #current);
        },
    )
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
