use crate::codegen::calls::{self, DataArg};
use crate::codegen::{GenerationContext, tree};
use crate::fsm::State;

pub fn generate_state_id_enum(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let state_id_enum = &ctx.idents.state_id_enum;

    let variants = ctx.fsm.states().map(|state| {
        let variant_ident = state.state_id_variant_ident();
        quote::quote! { #variant_ident, }
    });

    let from_match_arms = ctx.fsm.states().map(|state| {
        let variant_ident = state.state_id_variant_ident();
        let name_literal = state.name_literal();
        quote::quote! { #state_id_enum::#variant_ident => #name_literal, }
    });

    quote::quote! {
        #[derive(Copy, Clone, PartialEq, Eq, Debug)]
        pub enum #state_id_enum {
            #(#variants)*
        }

        impl From<#state_id_enum> for &'static str {
            fn from(id: #state_id_enum) -> Self {
                match id {
                    #(#from_match_arms)*
                }
            }
        }

        impl std::fmt::Display for #state_id_enum {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                let name: &'static str = (*self).into();
                write!(f, "{}", name)
            }
        }
    }
}

/// The active states: one struct per state holding its data (and, for a composite, its active
/// substates), the enums listing the alternatives, and `id()`.
pub fn generate_states_enums(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let data_trait = &ctx.idents.data_trait;
    let states_enum = &ctx.idents.states_enum;
    let state_id_enum = &ctx.idents.state_id_enum;

    let top_variants = top_level(ctx).into_iter().map(|s| variant(&s));
    let substates_enums = ctx
        .fsm
        .states()
        .filter(State::is_composite)
        .map(|composite| {
            let ident = composite.substates_enum_ident();
            let doc = format!("Substates of `{}`", composite.key());
            let variants = composite.substates().map(|s| variant(&s));
            quote::quote! {
                #[doc = #doc]
                pub enum #ident<D: #data_trait> {
                    #(#variants)*
                }
            }
        });
    let structs = ctx.fsm.states().map(|state| state_struct(ctx, &state));
    let behaviour = generate_behaviour(ctx);

    let id_arms = ctx
        .fsm
        .states()
        .filter(State::can_be_innermost)
        .map(|state| {
            let pattern = tree::innermost_wildcard_pattern(ctx, &state);
            let id = state.state_id_variant_ident();
            quote::quote! { #pattern => #state_id_enum::#id, }
        });

    quote::quote! {
        #[doc = "The active states with their data. Composite states hold the enum of their substates."]
        pub enum #states_enum<D: #data_trait> {
            #(#top_variants)*
        }

        #(#substates_enums)*

        #(#structs)*

        impl<D: #data_trait> #states_enum<D> {
            #[doc = "Id of the innermost active state"]
            pub fn id(&self) -> #state_id_enum {
                match self {
                    #(#id_arms)*
                }
            }
        }

        #behaviour
    }
}

fn top_level<'a>(ctx: &GenerationContext<'a>) -> Vec<State<'a>> {
    ctx.fsm.states().filter(|s| s.parent().is_none()).collect()
}

fn variant(state: &State<'_>) -> proc_macro2::TokenStream {
    let ident = state.variant_ident();
    let state_struct = state.struct_ident();
    quote::quote! { #ident(#state_struct<D>), }
}

fn state_struct(ctx: &GenerationContext, state: &State<'_>) -> proc_macro2::TokenStream {
    let data_trait = &ctx.idents.data_trait;
    let ident = state.struct_ident();
    let data_type = state.data_type_ident();
    let doc = format!("`{}` with its data", state.key());
    let substate = state.is_composite().then(|| {
        let substates = state.substates_enum_ident();
        if state.has_optional_substate() {
            quote::quote! { pub substate: Option<#substates<D>>, }
        } else {
            quote::quote! { pub substate: #substates<D>, }
        }
    });
    quote::quote! {
        #[doc = #doc]
        #[allow(dead_code)] // the data may never be read, e.g. without exit action
        pub struct #ident<D: #data_trait> {
            pub data: D::#data_type,
            #substate
        }
    }
}

/// Every state enters and exits itself, getting the data of its enclosing states, outermost
/// first:
/// - `enter` takes the state's data, runs its entry action and enters its initial substate (with
///   `Default` data)
/// - `exit` exits the active substate first, runs the exit action and drops the data
///
/// The states enums only dispatch `exit` to the active state.
fn generate_behaviour(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let action_trait = &ctx.idents.action_trait;
    let states_enum = &ctx.idents.states_enum;
    let top_dispatch = exit_dispatch(&top_level(ctx), &[]);
    let substates_dispatch = ctx
        .fsm
        .states()
        .filter(State::is_composite)
        .map(|composite| {
            let ident = composite.substates_enum_ident();
            let substates: Vec<_> = composite.substates().collect();
            let dispatch = exit_dispatch(&substates, &composite.chain());
            quote::quote! {
                #[allow(unused_variables, unused_mut, dead_code)]
                impl<A: #action_trait> #ident<A> {
                    #dispatch
                }
            }
        });
    let state_impls = ctx.fsm.states().map(|state| {
        let ident = state.struct_ident();
        let enter = generate_enter(ctx, &state);
        let exit = generate_exit(ctx, &state);
        quote::quote! {
            #[allow(unused_variables, unused_mut, dead_code)]
            impl<A: #action_trait> #ident<A> {
                #enter
                #exit
            }
        }
    });
    quote::quote! {
        #[allow(unused_variables, unused_mut, dead_code)]
        impl<A: #action_trait> #states_enum<A> {
            #top_dispatch
        }

        #(#substates_dispatch)*

        #(#state_impls)*
    }
}

/// Parameters passing the data of the enclosing states, outermost first.
fn enclosing_params(state: &State<'_>) -> Vec<proc_macro2::TokenStream> {
    enclosing(state)
        .iter()
        .map(|s| {
            let var = s.data_var();
            let data_type = s.data_type_ident();
            quote::quote! { #var: &mut A::#data_type }
        })
        .collect()
}

fn enclosing<'a>(state: &State<'a>) -> Vec<State<'a>> {
    state.parent().map(|p| p.chain()).unwrap_or_default()
}

fn exit_dispatch(states: &[State<'_>], enclosing: &[State<'_>]) -> proc_macro2::TokenStream {
    let params = enclosing.iter().map(|s| {
        let var = s.data_var();
        let data_type = s.data_type_ident();
        quote::quote! { #var: &mut A::#data_type }
    });
    let args: Vec<_> = enclosing.iter().map(State::data_var).collect();
    let arms = states.iter().map(|state| {
        let variant = state.variant_ident();
        quote::quote! { Self::#variant(state) => state.exit(actions, #(#args),*), }
    });
    quote::quote! {
        fn exit(self, actions: &mut A, #(#params),*) {
            match self {
                #(#arms)*
            }
        }
    }
}

fn generate_enter(ctx: &GenerationContext, state: &State<'_>) -> proc_macro2::TokenStream {
    let params = enclosing_params(state);
    let data_type = state.data_type_ident();
    let data = quote::format_ident!("data");
    let mut args = DataArg::borrowed_data_of(&enclosing(state));
    args.push(DataArg::owned(data.clone()));
    let entry = state.enter_action().map(|action| {
        let call = calls::call(ctx, action, &args, false);
        quote::quote! { #call; }
    });
    let substate = state.is_composite().then(|| match state.initial_substate() {
        Some(initial) => {
            let substates_enum = state.substates_enum_ident();
            let variant = initial.variant_ident();
            let initial_struct = initial.struct_ident();
            let enter_args = calls::mut_args(&args);
            let entered = quote::quote! {
                #substates_enum::#variant(#initial_struct::enter(actions, #(#enter_args,)* Default::default()))
            };
            let substate = tree::wrap_substates(state, entered);
            quote::quote! { let substate = #substate; }
        }
        None => quote::quote! { let substate = None; },
    });
    let value = if state.is_composite() {
        quote::quote! { Self { data, substate } }
    } else {
        quote::quote! { Self { data } }
    };
    quote::quote! {
        fn enter(actions: &mut A, #(#params,)* mut data: A::#data_type) -> Self {
            #entry
            #substate
            #value
        }
    }
}

fn generate_exit(ctx: &GenerationContext, state: &State<'_>) -> proc_macro2::TokenStream {
    let params = enclosing_params(state);
    let mut args = DataArg::borrowed_data_of(&enclosing(state));
    args.push(DataArg::owned(quote::format_ident!("data")));
    let exit_substate = state.is_composite().then(|| {
        let exit_args = calls::mut_args(&args);
        if state.has_optional_substate() {
            quote::quote! {
                if let Some(substate) = substate {
                    substate.exit(actions, #(#exit_args),*);
                }
            }
        } else {
            quote::quote! { substate.exit(actions, #(#exit_args),*); }
        }
    });
    let exit = state.exit_action().map(|action| {
        let call = calls::call(ctx, action, &args, false);
        quote::quote! { #call; }
    });
    let fields = if state.is_composite() {
        quote::quote! { mut data, substate }
    } else {
        quote::quote! { mut data }
    };
    quote::quote! {
        fn exit(self, actions: &mut A, #(#params),*) {
            let Self { #fields } = self;
            #exit_substate
            #exit
        }
    }
}
