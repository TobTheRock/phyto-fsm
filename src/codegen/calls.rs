//! Calls of the actions trait's methods from generated code.

use crate::codegen::GenerationContext;
use crate::codegen::signatures::{self, MethodKind};
use crate::fsm::{Action, State};

type Tokens = proc_macro2::TokenStream;

/// A state's data passed to an action or guard: a local holding the data itself, or one that
/// already borrows it (`&mut`).
pub struct DataArg {
    var: proc_macro2::Ident,
    borrowed: bool,
}

impl DataArg {
    pub fn owned(var: proc_macro2::Ident) -> Self {
        Self {
            var,
            borrowed: false,
        }
    }

    pub fn borrowed(var: proc_macro2::Ident) -> Self {
        Self {
            var,
            borrowed: true,
        }
    }

    /// The data of `states` held in their `<state>_data` locals.
    pub fn owned_data_of(states: &[State<'_>]) -> Vec<Self> {
        states.iter().map(|s| Self::owned(s.data_var())).collect()
    }

    /// The data of `states` borrowed by their `<state>_data` parameters.
    pub fn borrowed_data_of(states: &[State<'_>]) -> Vec<Self> {
        states
            .iter()
            .map(|s| Self::borrowed(s.data_var()))
            .collect()
    }

    /// The argument passing this data mutably (`Action`) or shared (`Guard`).
    pub fn arg(&self, kind: MethodKind) -> Tokens {
        let var = &self.var;
        match (kind, self.borrowed) {
            (MethodKind::Action, false) => quote::quote! { &mut #var },
            (MethodKind::Action, true) => quote::quote! { &mut *#var },
            (MethodKind::Guard, false) => quote::quote! { &#var },
            (MethodKind::Guard, true) => quote::quote! { &*#var },
        }
    }
}

/// Passes all of `args` mutably, e.g. to a generated enter/exit function.
pub fn mut_args(args: &[DataArg]) -> impl Iterator<Item = Tokens> + '_ {
    args.iter().map(|a| a.arg(MethodKind::Action))
}

/// Calls the method `name` with the leading data its signature takes, plus the event params.
pub fn call(ctx: &GenerationContext, name: &Action, data: &[DataArg], with_event: bool) -> Tokens {
    let method = signatures::find(&ctx.methods, name);
    let ident = name.ident();
    let data = data[..method.data.len()].iter().map(|d| d.arg(method.kind));
    let event = with_event.then(|| match method.kind {
        MethodKind::Action => quote::quote! { params },
        MethodKind::Guard => quote::quote! { &params },
    });
    let args = data.chain(event);
    quote::quote! { actions.#ident(#(#args),*) }
}
