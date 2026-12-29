use crate::codegen::{GenerationContext, extract};

/// The internal event enum, carrying the parameters, with `id()`
pub fn generate_event_enum(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let event_variants = extract::events(ctx.fsm).map(|event| {
        let params_ident = event.params_ident();
        let event_ident = event.ident();
        quote::quote! { #event_ident(P::#params_ident),}
    });
    let event_id_enum = &ctx.idents.event_id_enum;
    let id_arms = extract::events(ctx.fsm).map(|event| {
        let event_ident = event.ident();
        quote::quote! { Self::#event_ident(_) => #event_id_enum::#event_ident, }
    });

    let event_enum_ident = &ctx.idents.event_enum;
    let action_ident = &ctx.idents.action_trait;
    quote::quote! {
        // An event with its parameters. Named apart from the public event id enum.
        enum #event_enum_ident<P: #action_ident> {
            #(#event_variants)*
        }

        impl<P: #action_ident> #event_enum_ident<P> {
            fn id(&self) -> #event_id_enum {
                match self {
                    #(#id_arms)*
                }
            }
        }
    }
}

/// The public id of an event, without its parameters
pub fn generate_event_id_enum(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let event_id_enum = &ctx.idents.event_id_enum;
    let variants = extract::events(ctx.fsm).map(|event| {
        let event_ident = event.ident();
        quote::quote! { #event_ident, }
    });
    let name_arms = extract::events(ctx.fsm).map(|event| {
        let event_ident = event.ident();
        let event_name = &event.0;
        quote::quote! { #event_id_enum::#event_ident => #event_name, }
    });

    quote::quote! {
        #[doc = "Id of an event, without its parameters"]
        #[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
        pub enum #event_id_enum {
            #(#variants)*
        }

        impl From<#event_id_enum> for &'static str {
            fn from(id: #event_id_enum) -> Self {
                match id {
                    #(#name_arms)*
                }
            }
        }

        impl std::fmt::Display for #event_id_enum {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let name: &'static str = (*self).into();
                write!(f, "{}", name)
            }
        }
    }
}
