use super::fsm::can_end;
use crate::codegen::signatures::{Method, MethodKind};
use crate::codegen::{GenerationContext, extract, tree};

pub fn generate_event_params_trait(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let trait_ident = &ctx.idents.event_params_trait;
    let type_idents: Vec<_> = extract::events(ctx.fsm)
        .map(|event| event.params_ident())
        .collect();
    let types_macro = generate_types_macro(
        quote::format_ident!("event_params"),
        trait_ident,
        "`NoEventData`",
        &type_idents,
    );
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
        #types_macro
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
    let type_idents: Vec<_> = std::iter::once(quote::format_ident!("Context"))
        .chain(ctx.fsm.states().map(|state| state.data_type_ident()))
        .collect();
    let types_macro = generate_types_macro(
        quote::format_ident!("data_types"),
        trait_ident,
        "`()`",
        &type_idents,
    );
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
        #types_macro
    }
}

/// A `macro_rules!` implementing every associated type of `trait_ident`: the ones named in its
/// call as given (in any order), the rest as `()`. It forwards the trait's type names to
/// `phyto_fsm::__default_types!`, which does the work.
fn generate_types_macro(
    macro_ident: proc_macro2::Ident,
    trait_ident: &proc_macro2::Ident,
    default_doc: &str,
    type_idents: &[proc_macro2::Ident],
) -> proc_macro2::TokenStream {
    let doc = format!(
        "Implements [`{trait_ident}`] with only the types you name, in any order; every other \
         one is {default_doc}:\n\
         \n\
         ```ignore\n\
         impl {trait_ident} for MyActions {{\n\
         \x20   {macro_ident}! {{ type {example} = u32; }}\n\
         }}\n\
         ```",
        example = type_idents
            .last()
            .map(ToString::to_string)
            .unwrap_or_default(),
    );
    quote::quote! {
        #[doc = #doc]
        macro_rules! #macro_ident {
            ($($types:tt)*) => {
                ::phyto_fsm::__default_types! { [#(#type_idents),*] $($types)* }
            };
        }
        #[allow(unused_imports)]
        pub(crate) use #macro_ident;
    }
}

pub fn generate_action_trait(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let asyncness = ctx.asyncness.keyword();
    let methods = ctx
        .methods
        .iter()
        .map(|method| generate_method(method, &asyncness));
    let hooks = generate_hooks(ctx);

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
         Pass your implementation to [`start`] to start the machine.{}",
        ctx.idents.fsm,
        if ctx.asyncness.is_async() {
            "\n\nEvery method is `async`. The machine stays valid if an event's future is dropped at\n\
             any `.await`: a transition commits its target state in one synchronous step, so it\n\
             is either in the source or the target state."
        } else {
            ""
        }
    );
    // `async fn` in a public trait doesn't let callers require `Send` futures, which is fine for
    // concrete implementations: their futures are `Send` if their data is
    let allow_async = ctx
        .asyncness
        .is_async()
        .then(|| quote::quote! { #[allow(async_fn_in_trait)] });

    quote::quote! {
        #[doc = #trait_doc]
        #allow_async
        pub trait #trait_ident:
            #event_params_trait + #data_trait + AsRef<<Self as #data_trait>::Context>
        {
            #(#methods)*

            #hooks
        }
    }
}

/// The provided methods of the actions trait: `on_transition`, `on_discarded`, and `on_end` for
/// diagrams that can end
const HOOKS: [&str; 3] = ["on_transition", "on_discarded", "on_end"];

/// Rejects actions and guards named like a hook, as their methods would clash.
pub fn check_hook_names(ctx: &GenerationContext) -> crate::error::Result<()> {
    let [on_transition, on_discarded, on_end] = HOOKS;
    let hooks = [on_transition, on_discarded]
        .into_iter()
        .chain(can_end(ctx).then_some(on_end));
    for hook in hooks {
        if let Some(method) = ctx
            .methods
            .iter()
            .find(|method| method.name.ident() == hook)
        {
            return Err(crate::error::Error::HookNameClash {
                name: method.name.0.clone(),
            });
        }
    }
    Ok(())
}

/// Provided methods called on state changes, e.g. to count them. Synchronous with async actions
/// too, so a dropped event future can skip them but never stop one halfway.
fn generate_hooks(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let state = &ctx.idents.state_id_enum;
    let event = &ctx.idents.event_id_enum;
    let [on_transition, on_discarded, on_end] = HOOKS.map(|hook| quote::format_ident!("{hook}"));
    let dropped = if ctx.asyncness.is_async() {
        "\n\nIf an event's future is dropped after the commit, before the entry actions finished, \
         the call is skipped."
    } else {
        ""
    };
    let transition_doc = format!(
        "Hook called after each external transition, once the entry actions ran. `from` and `to` \
         are the innermost active states, `event` is `None` for a direct transition. Not called \
         for internal transitions. Does nothing by default.{dropped}"
    );
    let after_end = if can_end(ctx) {
        " Not called after the machine ended."
    } else {
        ""
    };
    let discarded_doc = format!(
        "Hook called for each discarded event: no transition for it in the active state, or every \
         guard was false. `state` is the innermost active state.{after_end} Does nothing by default."
    );
    let on_end = can_end(ctx).then(|| {
        quote::quote! {
            #[doc = "Hook called when the machine ends, once the exit actions ran, instead of \
                     `on_transition`. `from` is the innermost state left. Does nothing by default."]
            #[allow(unused_variables)]
            fn #on_end(&mut self, from: #state, event: Option<#event>) {}
        }
    });
    quote::quote! {
        #[doc = #transition_doc]
        #[allow(unused_variables)]
        fn #on_transition(&mut self, from: #state, to: #state, event: Option<#event>) {}
        #[doc = #discarded_doc]
        #[allow(unused_variables)]
        fn #on_discarded(&mut self, state: #state, event: #event) {}
        #on_end
    }
}

fn generate_method(
    method: &Method,
    asyncness: &proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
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
        #asyncness fn #ident(#receiver, #(#params),*) #output;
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
