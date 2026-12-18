use crate::codegen::signatures::{Method, MethodKind};
use crate::codegen::{GenerationContext, extract, tree};

pub fn generate_event_params_trait(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let trait_ident = &ctx.idents.event_params_trait;
    let associated_types = extract::events(ctx.fsm).map(|event| {
        let type_ident = event.params_ident();
        let doc = format!("Parameter type carried by the `{}` event", event.ident());
        quote::quote! {
            #[doc = #doc]
            type #type_ident;
        }
    });

    quote::quote! {
        #[doc = "Associates each FSM event with a user-supplied parameter type"]
        pub trait #trait_ident {
            #(#associated_types)*
        }
    }
}

pub fn generate_data_trait(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let defaulted = tree::defaulted_states(ctx.fsm);
    let data_types = ctx.fsm.states().map(|state| {
        let type_ident = state.data_type_ident();
        let doc = format!("Data of `{}`", state.key());
        let bound = defaulted
            .contains(&state.key())
            .then(|| quote::quote! { : Default });
        quote::quote! {
            #[doc = #doc]
            type #type_ident #bound;
        }
    });

    let trait_ident = &ctx.idents.data_trait;
    let trait_doc = format!(
        "Data types of `{}`, without any behaviour.\n\
         \n\
         Every state has a data type, which lives exactly as long as its state is active (use `()`\n\
         for states without data). It is created on entering the state:\n\
         \n\
         - by the action of the transition into it, which returns the data\n\
         - for the initial state by the caller of [`start`] (or [`start_default`])\n\
         - by `Default` otherwise: transitions without an action, initial substates and states\n\
         \x20 entered on the way to a deeper target. Such states require `Default`.\n\
         \n\
         The data is dropped when its state is exited.",
        ctx.idents.fsm
    );

    quote::quote! {
        #[doc = #trait_doc]
        pub trait #trait_ident {
            #[doc = "Shared by all states, readable from outside via [`context`]"]
            type Context;
            #(#data_types)*
        }
    }
}

pub fn generate_action_trait(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let methods = ctx.methods.iter().map(generate_method);

    let event_params_trait = &ctx.idents.event_params_trait;
    let data_trait = &ctx.idents.data_trait;
    let trait_ident = &ctx.idents.action_trait;
    let trait_doc = format!(
        "Implement this trait to provide the behavior for `{}`.\n\
         \n\
         The state machine calls into your implementation at every meaningful transition boundary.\n\
         There are four kinds of methods, distinguished by their signature:\n\
         \n\
         - **Transition actions** (`fn foo(&mut self, ..., params: Self::XxxParams) -> Self::YData`)\n\
         \x20 — called during an event-triggered transition; the event payload is forwarded to you.\n\
         \x20 They return the data of the state they enter.\n\
         - **Direct transition actions** (`fn foo(&mut self, ...) -> Self::YData`) — called during a\n\
         \x20 guard-driven autonomous transition (no event payload).\n\
         - **Enter / exit actions** (`fn foo(&mut self, ...)`) — called when the machine enters or\n\
         \x20 leaves a particular state.\n\
         - **Guards** (`fn foo(&self, ...) -> bool`) — return `true` to allow a transition, `false`\n\
         \x20 to block it.\n\
         \n\
         Each method gets `&mut` (guards `&`) to the data of the state it belongs to and of all its\n\
         superstates, outermost first. For a transition that is its source state. A method used in\n\
         several places gets the data common to all of them.\n\
         \n\
         The implementation owns the shared context and hands it out via `AsRef`, so it can be read\n\
         from outside without exposing the actions.\n\
         \n\
         Pass your implementation to [`start`] to start the machine.",
        ctx.idents.fsm
    );

    quote::quote! {
        #[doc = #trait_doc]
        pub trait #trait_ident:
            #event_params_trait + #data_trait + AsRef<<Self as #data_trait>::Context>
        {
            #(#methods)*
        }
    }
}

fn generate_method(method: &Method) -> proc_macro2::TokenStream {
    let ident = method.name.ident();
    let doc = method_doc(method);
    let (receiver, data_ref) = match method.kind {
        MethodKind::Action => (quote::quote! { &mut self }, quote::quote! { &mut }),
        MethodKind::Guard => (quote::quote! { &self }, quote::quote! { & }),
    };
    let data_params = method.data.iter().map(|state| {
        let var = state.data_var();
        let data_type = state.data_type_ident();
        quote::quote! { #var: #data_ref Self::#data_type }
    });
    let event_param = method.event.map(|event| {
        let params = event.params_ident();
        match method.kind {
            MethodKind::Action => quote::quote! { params: Self::#params },
            MethodKind::Guard => quote::quote! { event: &Self::#params },
        }
    });
    let output = match (method.kind, &method.creates) {
        (MethodKind::Guard, _) => quote::quote! { -> bool },
        (MethodKind::Action, Some(state)) => {
            let data_type = state.data_type_ident();
            quote::quote! { -> Self::#data_type }
        }
        (MethodKind::Action, None) => quote::quote! {},
    };
    let params = data_params.chain(event_param);
    quote::quote! {
        #[doc = #doc]
        fn #ident(#receiver, #(#params),*) #output;
    }
}

fn method_doc(method: &Method) -> String {
    let kind = match method.kind {
        MethodKind::Action => "Action",
        MethodKind::Guard => "Guard",
    };
    let created = method
        .creates
        .map(|state| format!(", creating the data of `{}`", state.key()))
        .unwrap_or_default();
    format!("{kind} for {}{created}", method.origins.join(", "))
}
