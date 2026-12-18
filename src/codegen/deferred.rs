use crate::fsm;

use super::ident;

/// The parts of the FSM that only exist if any state defers events.
pub struct DeferredEventsCodegen {
    pub enabled: bool,
    pub fsm_field: proc_macro2::TokenStream,
    pub fsm_init_field: proc_macro2::TokenStream,
    pub entry_method: proc_macro2::Ident,
    pub entry_point: proc_macro2::TokenStream,
}

impl DeferredEventsCodegen {
    pub fn new(fsm: &fsm::UmlFsm, idents: &ident::Idents, log_level: Option<log::Level>) -> Self {
        let has_deferred = fsm.states().any(|s| s.deferred_events().next().is_some());
        if has_deferred {
            Self::enabled(idents, Self::log_deferral(fsm, log_level))
        } else {
            Self::disabled(idents)
        }
    }

    fn disabled(idents: &ident::Idents) -> Self {
        let event_enum = &idents.event_enum;
        Self {
            enabled: false,
            fsm_field: quote::quote! {},
            fsm_init_field: quote::quote! {},
            entry_method: quote::format_ident!("trigger_event"),
            entry_point: quote::quote! {
                fn trigger_event(&mut self, event: #event_enum<A>) {
                    self.try_event_based_transition(event);
                    self.try_direct_transition();
                }
            },
        }
    }

    fn log_deferral(fsm: &fsm::UmlFsm, log_level: Option<log::Level>) -> proc_macro2::TokenStream {
        let Some(level) = log_level else {
            return quote::quote! {};
        };
        let level = super::generators::log_level_token(level);
        let message = format!("{}: deferring event {{}}", fsm.name());
        quote::quote! { ::log::log!(#level, #message, event); }
    }

    fn enabled(idents: &ident::Idents, log_deferral: proc_macro2::TokenStream) -> Self {
        let event_enum = &idents.event_enum;
        let region = &idents.region_enum;
        Self {
            enabled: true,
            fsm_field: quote::quote! { deferred_events: std::collections::VecDeque<#event_enum<A>>, },
            fsm_init_field: quote::quote! { deferred_events: std::collections::VecDeque::new(), },
            entry_method: quote::format_ident!("run_event_loop"),
            entry_point: quote::quote! {
                fn run_event_loop(&mut self, event: #event_enum<A>) {
                    let pending = std::mem::take(&mut self.deferred_events);
                    std::iter::once(event)
                        .chain(pending.into_iter())
                        .for_each(|event| {
                            self.process_event(event);
                        });
                }

                fn process_event(&mut self, event: #event_enum<A>) {
                    let Some(event) = self.try_defer_event(event) else {
                        return;
                    };
                    if self.try_event_based_transition(event) {
                        self.try_direct_transition();
                    }
                }

                fn try_defer_event(&mut self, event: #event_enum<A>) -> Option<#event_enum<A>> {
                    let defer = match &self.state {
                        #region::Active(state) => Self::defer_event(state, &event),
                        #region::Final => false,
                    };
                    if defer {
                        #log_deferral
                        self.deferred_events.push_back(event);
                        None
                    } else {
                        Some(event)
                    }
                }
            },
        }
    }
}
