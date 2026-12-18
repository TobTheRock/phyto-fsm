use heck::{ToSnakeCase, ToUpperCamelCase};

use super::naming::RenderedNames;
use crate::fsm;
use crate::fsm::{Action, Event};

pub struct Idents {
    pub fsm: proc_macro2::Ident,
    pub fsm_inner: proc_macro2::Ident,
    pub module: proc_macro2::Ident,
    pub event_params_trait: proc_macro2::Ident,
    pub event_enum: proc_macro2::Ident,
    pub data_trait: proc_macro2::Ident,
    pub action_trait: proc_macro2::Ident,
    pub state_id_enum: proc_macro2::Ident,
    pub states_enum: proc_macro2::Ident,
    pub region_enum: proc_macro2::Ident,
    pub outcome_enum: proc_macro2::Ident,
}

impl Idents {
    /// The items generated independently of the diagram's states.
    pub fn generated_items(&self) -> Vec<proc_macro2::Ident> {
        vec![
            self.fsm.clone(),
            self.fsm_inner.clone(),
            self.event_params_trait.clone(),
            self.event_enum.clone(),
            self.data_trait.clone(),
            self.action_trait.clone(),
            self.state_id_enum.clone(),
            self.states_enum.clone(),
            self.region_enum.clone(),
            self.outcome_enum.clone(),
            quote::format_ident!("NoEventData"),
        ]
    }
}

// Internal items are prefixed with the FSM name, so they can't clash with it
impl From<RenderedNames> for Idents {
    fn from(names: RenderedNames) -> Self {
        Self {
            fsm: quote::format_ident!("{}", names.fsm),
            fsm_inner: quote::format_ident!("{}Inner", names.fsm),
            module: quote::format_ident!("{}", names.module),
            event_params_trait: quote::format_ident!("{}", names.event_params_trait),
            event_enum: quote::format_ident!("{}Event", names.fsm),
            data_trait: quote::format_ident!("{}", names.data_trait),
            action_trait: quote::format_ident!("{}", names.action_trait),
            state_id_enum: quote::format_ident!("{}", names.state_id_enum),
            states_enum: quote::format_ident!("{}", names.states_enum),
            region_enum: quote::format_ident!("{}Region", names.fsm),
            outcome_enum: quote::format_ident!("{}Outcome", names.fsm),
        }
    }
}

impl Event {
    pub fn params_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}Params", self.0.to_upper_camel_case())
    }

    pub fn ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}", self.0.to_upper_camel_case())
    }

    pub fn method_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}", self.0.to_snake_case())
    }
}

impl Action {
    pub fn ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}", self.0.to_snake_case())
    }
}

impl fsm::State<'_> {
    pub fn function_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}", self.qualified_name("_").to_snake_case())
    }

    pub fn state_id_variant_ident(&self) -> proc_macro2::Ident {
        quote::format_ident!("{}", self.qualified_name("").to_upper_camel_case())
    }

    pub fn name_literal(&self) -> proc_macro2::Literal {
        proc_macro2::Literal::string(&self.qualified_name("::"))
    }

    pub fn qualified_name(&self, separator: impl Into<String>) -> String {
        let mut names: Vec<_> = std::iter::successors(Some(*self), |next| next.parent())
            .map(|s| s.name().to_string())
            .collect();
        names.reverse();
        names.join(&separator.into())
    }
}

impl quote::ToTokens for fsm::State<'_> {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        self.name().to_tokens(tokens);
    }
}
