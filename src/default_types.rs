//! `__default_types! { [A, B, C] type B = u8; }` expands to the associated types `A`, `B` and `C`,
//! each one not given as `()`. The outer attributes of a given type, such as doc comments, go on
//! its generated item. Backs the `data_types!` and `event_params!` macros generated per FSM.

use std::collections::HashMap;

use quote::quote;
use syn::{
    Attribute, Ident, Token, Type, bracketed,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
};

pub struct DefaultTypes {
    names: Punctuated<Ident, Token![,]>,
    given: Vec<GivenType>,
}

struct GivenType {
    attrs: Vec<Attribute>,
    name: Ident,
    ty: Type,
}

impl Parse for DefaultTypes {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let content;
        bracketed!(content in input);
        let names = content.parse_terminated(Ident::parse, Token![,])?;

        let mut given = Vec::new();
        while !input.is_empty() {
            let attrs = input.call(Attribute::parse_outer)?;
            input.parse::<Token![type]>()?;
            let name = input.parse()?;
            input.parse::<Token![=]>()?;
            let ty = input.parse()?;
            input.parse::<Token![;]>()?;
            given.push(GivenType { attrs, name, ty });
        }
        Ok(Self { names, given })
    }
}

pub fn expand(input: DefaultTypes) -> syn::Result<proc_macro2::TokenStream> {
    let mut given = HashMap::new();
    for GivenType { attrs, name, ty } in input.given {
        if !input.names.iter().any(|known| *known == name) {
            let expected = input.names.iter().map(Ident::to_string);
            let expected = expected.collect::<Vec<_>>().join(", ");
            let message = format!("unknown type `{name}`, expected one of: {expected}");
            return Err(syn::Error::new(name.span(), message));
        }
        if given.contains_key(&name) {
            let message = format!("type `{name}` is given more than once");
            return Err(syn::Error::new(name.span(), message));
        }
        given.insert(name, (attrs, ty));
    }

    let types = input.names.iter().map(|name| match given.get(name) {
        Some((attrs, ty)) => quote! { #(#attrs)* type #name = #ty; },
        None => quote! { type #name = (); },
    });
    Ok(quote! { #(#types)* })
}

#[cfg(test)]
mod test {
    use super::expand;
    use pretty_assertions::assert_eq;
    use quote::quote;

    fn expand_ok(input: proc_macro2::TokenStream) -> String {
        expand(syn::parse2(input).unwrap()).unwrap().to_string()
    }

    fn expand_err(input: proc_macro2::TokenStream) -> String {
        expand(syn::parse2(input).unwrap()).unwrap_err().to_string()
    }

    #[test]
    fn fills_omitted_types_with_unit() {
        let expanded = expand_ok(quote! { [A, B] });
        assert_eq!(expanded, quote! { type A = (); type B = (); }.to_string());
    }

    #[test]
    fn keeps_named_types_in_any_order() {
        let expanded = expand_ok(quote! { [A, B, C] type C = u8; type A = Vec<u32>; });
        assert_eq!(
            expanded,
            quote! { type A = Vec<u32>; type B = (); type C = u8; }.to_string()
        );
    }

    #[test]
    fn passes_attributes_on_to_named_types() {
        let expanded = expand_ok(quote! {
            [A, B]
            /// The first
            #[allow(dead_code)]
            type A = u8;
        });
        assert_eq!(
            expanded,
            quote! {
                /// The first
                #[allow(dead_code)]
                type A = u8;
                type B = ();
            }
            .to_string()
        );
    }

    #[test]
    fn rejects_unknown_name() {
        let error = expand_err(quote! { [A, B] type Typo = u8; });
        assert_eq!(error, "unknown type `Typo`, expected one of: A, B");
    }

    #[test]
    fn rejects_duplicate_name() {
        let error = expand_err(quote! { [A] type A = u8; type A = u16; });
        assert_eq!(error, "type `A` is given more than once");
    }
}
