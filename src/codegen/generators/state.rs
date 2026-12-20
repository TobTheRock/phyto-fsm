use crate::codegen::calls;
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

    let top_level = top_level(ctx);
    let top_variants = top_level.iter().map(variant);
    let top_serde = serde_derive(ctx, top_level.iter().map(struct_type));
    let substates_enums = ctx
        .fsm
        .states()
        .filter(State::is_composite)
        .map(|composite| {
            let ident = composite.substates_enum_ident();
            let doc = format!("Substates of `{}`", composite.key());
            let variants = composite.substates().map(|s| variant(&s));
            let serde = serde_derive(ctx, composite.substates().map(|s| struct_type(&s)));
            quote::quote! {
                #[doc = #doc]
                #serde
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
        #top_serde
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

fn struct_type(state: &State<'_>) -> proc_macro2::TokenStream {
    let ident = state.struct_ident();
    quote::quote! { #ident<D> }
}

/// With the `serde` option: derives `Serialize` and `Deserialize`, bounded by the types of the
/// fields, so only the data types need to be serializable, not `D` itself (the actions).
fn serde_derive(
    ctx: &GenerationContext,
    field_types: impl Iterator<Item = proc_macro2::TokenStream>,
) -> proc_macro2::TokenStream {
    if !ctx.serde {
        return quote::quote! {};
    }
    let field_types: Vec<_> = field_types.map(|t| t.to_string()).collect();
    let bound = |trait_path: &str| {
        field_types
            .iter()
            .map(|t| format!("{t}: {trait_path}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let serialize = bound("::serde::Serialize");
    let deserialize = bound("::serde::Deserialize<'de>");
    quote::quote! {
        #[derive(::serde::Serialize, ::serde::Deserialize)]
        #[serde(bound(serialize = #serialize, deserialize = #deserialize))]
    }
}

fn state_struct(ctx: &GenerationContext, state: &State<'_>) -> proc_macro2::TokenStream {
    let data_trait = &ctx.idents.data_trait;
    let ident = state.struct_ident();
    let data_type = state.data_type_ident();
    let doc = format!("`{}` with its data", state.key());
    let mut field_types = vec![quote::quote! { D::#data_type }];
    let substate = state.is_composite().then(|| {
        let substates = state.substates_enum_ident();
        field_types.push(quote::quote! { #substates<D> });
        if state.has_optional_substate() {
            quote::quote! { pub substate: Option<#substates<D>>, }
        } else {
            quote::quote! { pub substate: #substates<D>, }
        }
    });
    let serde = serde_derive(ctx, field_types.into_iter());
    quote::quote! {
        #[doc = #doc]
        #serde
        #[allow(dead_code)] // the data may never be read, e.g. without exit action
        pub struct #ident<D: #data_trait> {
            pub data: D::#data_type,
            #substate
        }
    }
}

/// Every state builds, enters and exits itself, in place, getting the data of its enclosing
/// states, outermost first:
/// - `new` builds the state with its data and its initial substates (with `Default` data). It is
///   synchronous, so a transition switches to the target in one step: the commit.
/// - `enter` runs the entry action, then enters the active substate (outermost first)
/// - `exit` exits the active substate, then runs the exit action (innermost first)
///
/// `enter` and `exit` only borrow the state. The states enums dispatch to the active state.
fn generate_behaviour(ctx: &GenerationContext) -> proc_macro2::TokenStream {
    let action_trait = &ctx.idents.action_trait;
    let states_enum = &ctx.idents.states_enum;
    let top_dispatch = dispatch(ctx, &top_level(ctx), &[]);
    let substates_dispatch = ctx
        .fsm
        .states()
        .filter(State::is_composite)
        .map(|composite| {
            let ident = composite.substates_enum_ident();
            let substates: Vec<_> = composite.substates().collect();
            let dispatch = dispatch(ctx, &substates, &composite.chain());
            quote::quote! {
                #[allow(unused_variables, dead_code)]
                impl<A: #action_trait> #ident<A> {
                    #dispatch
                }
            }
        });
    let state_impls = ctx.fsm.states().map(|state| {
        let ident = state.struct_ident();
        let new = generate_new(ctx, &state);
        let enter = generate_enter_exit(ctx, &state, Step::Enter);
        let exit = generate_enter_exit(ctx, &state, Step::Exit);
        quote::quote! {
            #[allow(unused_variables, dead_code)]
            impl<A: #action_trait> #ident<A> {
                #new
                #enter
                #exit
            }
        }
    });
    quote::quote! {
        #[allow(unused_variables, dead_code)]
        impl<A: #action_trait> #states_enum<A> {
            #top_dispatch
        }

        #(#substates_dispatch)*

        #(#state_impls)*
    }
}

#[derive(Clone, Copy)]
enum Step {
    Enter,
    Exit,
}

/// Parameters passing the data of `states`, outermost first.
fn data_params(states: &[State<'_>]) -> Vec<proc_macro2::TokenStream> {
    states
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

fn dispatch(
    ctx: &GenerationContext,
    states: &[State<'_>],
    enclosing: &[State<'_>],
) -> proc_macro2::TokenStream {
    let (asyncness, awaited) = (ctx.asyncness.keyword(), ctx.asyncness.awaited());
    let params = data_params(enclosing);
    let args = calls::data_of(enclosing);
    let arms = |step: proc_macro2::Ident| -> Vec<_> {
        states
            .iter()
            .map(|state| {
                let variant = state.variant_ident();
                quote::quote! { Self::#variant(state) => state.#step(actions, #(#args),*) #awaited, }
            })
            .collect()
    };
    let (enter, exit) = (
        arms(quote::format_ident!("enter")),
        arms(quote::format_ident!("exit")),
    );
    quote::quote! {
        #asyncness fn enter(&mut self, actions: &mut A, #(#params),*) {
            match self {
                #(#enter)*
            }
        }

        #asyncness fn exit(&mut self, actions: &mut A, #(#params),*) {
            match self {
                #(#exit)*
            }
        }
    }
}

fn generate_new(ctx: &GenerationContext, state: &State<'_>) -> proc_macro2::TokenStream {
    let data_type = state.data_type_ident();
    let substate = state.is_composite().then(|| {
        let substate = match state.initial_substate() {
            Some(initial) => tree::wrap_substates(
                state,
                tree::built(ctx, &initial, quote::quote! { Default::default() }),
            ),
            None => quote::quote! { None },
        };
        quote::quote! { substate: #substate, }
    });
    quote::quote! {
        fn new(data: A::#data_type) -> Self {
            Self { data, #substate }
        }
    }
}

/// `enter` runs the entry action before entering the active substate, `exit` exits the active
/// substate before running the exit action.
fn generate_enter_exit(
    ctx: &GenerationContext,
    state: &State<'_>,
    step: Step,
) -> proc_macro2::TokenStream {
    let params = data_params(&enclosing(state));
    let mut args = calls::data_of(&enclosing(state));
    args.push(quote::format_ident!("data"));
    let (name, action) = match step {
        Step::Enter => (quote::format_ident!("enter"), state.enter_action()),
        Step::Exit => (quote::format_ident!("exit"), state.exit_action()),
    };
    let action = action.map(|action| {
        let call = calls::call(ctx, action, &args, false);
        quote::quote! { #call; }
    });
    let fields = if state.is_composite() {
        quote::quote! { data, substate }
    } else {
        quote::quote! { data }
    };
    let (asyncness, awaited) = (ctx.asyncness.keyword(), ctx.asyncness.awaited());
    let substate = state.is_composite().then(|| {
        let args = calls::mut_args(&args);
        if state.has_optional_substate() {
            quote::quote! {
                if let Some(substate) = substate {
                    substate.#name(actions, #(#args),*) #awaited;
                }
            }
        } else {
            quote::quote! { substate.#name(actions, #(#args),*) #awaited; }
        }
    });
    let body = match step {
        Step::Enter => quote::quote! { #action #substate },
        Step::Exit => quote::quote! { #substate #action },
    };
    quote::quote! {
        #asyncness fn #name(&mut self, actions: &mut A, #(#params),*) {
            let Self { #fields } = self;
            #body
        }
    }
}
