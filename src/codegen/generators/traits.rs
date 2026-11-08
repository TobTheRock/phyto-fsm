use crate::codegen::state_actions::{Method, StateActions};
use crate::codegen::{GenerationContext, extract};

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

pub fn generate_action_trait(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let event_params_trait = &ctx.idents.event_params_trait;
    let root = StateActions::root(ctx.fsm);
    let traits = root.iter().map(|state_actions| {
        let (trait_ident, generics, params) = match state_actions.state {
            None => (
                ctx.idents.action_trait.clone(),
                quote::quote! {},
                quote::quote! { Self::EventParams },
            ),
            Some(state) => (
                state.actions_trait_ident(),
                quote::quote! { <P: #event_params_trait> },
                quote::quote! { P },
            ),
        };
        let event_params_type = state_actions.state.is_none().then(|| {
            quote::quote! {
                #[doc = "Parameter types of the events"]
                type EventParams: #event_params_trait;
            }
        });
        let accessors = state_actions.children.iter().map(|child| {
            let state = child.state.expect("child state actions belong to a state");
            let child_trait = state.actions_trait_ident();
            let child_type = state.actions_type_ident();
            let accessor = state.actions_accessor_ident();
            let doc = format!("Actions of the `{}` state", state.qualified_name("::"));
            quote::quote! {
                type #child_type: #child_trait<#params>;
                #[doc = #doc]
                fn #accessor(&mut self) -> &mut Self::#child_type;
            }
        });
        let methods = state_actions
            .methods
            .iter()
            .map(|method| generate_method(method, state_actions, &params, event_params_trait));
        let doc = state_actions_doc(ctx, state_actions);

        quote::quote! {
            #[doc = #doc]
            pub trait #trait_ident #generics {
                #event_params_type
                #(#accessors)*
                #(#methods)*
            }
        }
    });

    quote::quote! { #(#traits)* }
}

fn generate_method(
    method: &Method,
    state_actions: &StateActions,
    params: &proc_macro2::TokenStream,
    event_params_trait: &proc_macro2::Ident,
) -> proc_macro2::TokenStream {
    let event_type = |event: &crate::fsm::Event| {
        let params_ident = event.params_ident();
        quote::quote! { <#params as #event_params_trait>::#params_ident }
    };
    let state_name = || {
        state_actions
            .state
            .expect("enter/exit actions belong to a state")
            .qualified_name("::")
    };
    match method {
        Method::Action(action, event) => {
            let action_ident = action.ident();
            let event_type = event_type(event);
            let doc = format!("Action triggered by the `{}` event", event.ident());
            quote::quote! {
                #[doc = #doc]
                fn #action_ident(&mut self, params: #event_type);
            }
        }
        Method::Guard(guard, event) => {
            let guard_ident = guard.ident();
            let event_type = event_type(event);
            let doc = format!(
                "Guard for transitions triggered by the `{}` event",
                event.ident()
            );
            quote::quote! {
                #[doc = #doc]
                fn #guard_ident(&self, event: &#event_type) -> bool;
            }
        }
        Method::DirectAction(action) => {
            let action_ident = action.ident();
            quote::quote! {
                #[doc = "Action on a direct transition"]
                fn #action_ident(&mut self);
            }
        }
        Method::DirectGuard(guard) => {
            let guard_ident = guard.ident();
            quote::quote! {
                #[doc = "Guard for direct transitions"]
                fn #guard_ident(&self) -> bool;
            }
        }
        Method::Enter(action) => {
            let action_ident = action.ident();
            let doc = format!("Action run when entering `{}`", state_name());
            quote::quote! {
                #[doc = #doc]
                fn #action_ident(&mut self);
            }
        }
        Method::Exit(action) => {
            let action_ident = action.ident();
            let doc = format!("Action run when exiting `{}`", state_name());
            quote::quote! {
                #[doc = #doc]
                fn #action_ident(&mut self);
            }
        }
    }
}

fn state_actions_doc(ctx: &GenerationContext, state_actions: &StateActions) -> String {
    match state_actions.state {
        Some(state) => format!(
            "Actions of the `{}` state: its enter/exit actions, the actions of the transitions \
             into it and the guards of the transitions out of it.",
            state.qualified_name("::")
        ),
        None => format!(
            "Implement this trait to provide the behavior for `{}`.\n\
             \n\
             The behavior is split into one actions trait per state, reached through the accessors \
             of this trait and, for substates, of their composite state. The actions of a state \
             are:\n\
             \n\
             - **Enter / exit actions** (`fn foo(&mut self)`) — called when the machine enters or \
             leaves the state.\n\
             - **Transition actions** (`fn foo(&mut self, event: P::XxxParams)`) — called during \
             an event-triggered transition into the state (or an internal transition of the \
             state); the event payload is forwarded to you.\n\
             - **Direct transition actions** (`fn foo(&mut self)`) — called during a guard-driven \
             autonomous transition into the state (no event payload).\n\
             - **Guards** (`fn foo(&self, ...) -> bool`) — decide the transitions out of the \
             state; return `true` to allow a transition, `false` to block it.\n\
             \n\
             States without any of these get no actions trait. As every state has its own \
             actions, each can carry its own, state dependent context. One type may also \
             implement several actions traits and return itself from the accessors.\n\
             \n\
             Pass your implementation to [`start`] to start the machine.",
            ctx.idents.fsm
        ),
    }
}
