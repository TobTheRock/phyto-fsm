//! Calls of the actions trait's methods from generated code.

use crate::codegen::GenerationContext;
use crate::codegen::signatures::{self, MethodKind};
use crate::fsm::{Action, State};

type Tokens = proc_macro2::TokenStream;

/// A state's data passed to an action or guard: a local borrowing it (`&mut`), reborrowed
/// mutably (`Action`) or shared (`Guard`).
fn arg(var: &proc_macro2::Ident, kind: MethodKind) -> Tokens {
    match kind {
        MethodKind::Action => quote::quote! { &mut *#var },
        MethodKind::Guard => quote::quote! { &*#var },
    }
}

/// The locals borrowing the data of `states`, `<state>_data`.
pub fn data_of(states: &[State<'_>]) -> Vec<proc_macro2::Ident> {
    states.iter().map(State::data_var).collect()
}

/// Passes all of `vars` mutably, e.g. to a generated enter/exit function.
pub fn mut_args(vars: &[proc_macro2::Ident]) -> impl Iterator<Item = Tokens> + '_ {
    vars.iter().map(|v| arg(v, MethodKind::Action))
}

/// Calls the method `name` with the leading data its signature takes, plus the event params.
pub fn call(
    ctx: &GenerationContext,
    name: &Action,
    data: &[proc_macro2::Ident],
    with_event: bool,
) -> Tokens {
    let method = signatures::find(&ctx.methods, name);
    let ident = name.ident();
    let data = data[..method.data.len()]
        .iter()
        .map(|d| arg(d, method.kind));
    let event = with_event.then(|| match method.kind {
        MethodKind::Action => quote::quote! { params },
        MethodKind::Guard => quote::quote! { &params },
    });
    let args = data.chain(event);
    let awaited = ctx.asyncness.awaited();
    quote::quote! { actions.#ident(#(#args),*) #awaited }
}
