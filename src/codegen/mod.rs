mod calls;
mod extract;
mod generators;
mod ident;
mod naming;
mod signatures;
mod tree;

pub use naming::NamingTemplate;

use crate::{error, fsm};

type GeneratedCode = proc_macro2::TokenStream;

#[derive(Default, Debug, Clone)]
pub struct Options<'a> {
    pub log_level: Option<log::Level>,
    pub naming: naming::NamingTemplate<'a>,
    pub async_actions: bool,
    /// The visibility of the generated module, as `pub(crate)` or empty for private
    pub vis: GeneratedCode,
}

pub fn generate(fsm: fsm::UmlFsm, options: Options) -> error::Result<GeneratedCode> {
    let idents: ident::Idents = options.naming.render(fsm.name())?.into();
    tree::check_generated_names(&fsm, &idents)?;
    let methods = signatures::methods(&fsm);
    let ctx = GenerationContext {
        fsm: &fsm,
        idents: &idents,
        methods,
        log_level: options.log_level,
        asyncness: Asyncness(options.async_actions),
    };

    generators::check_hook_names(&ctx)?;

    let event_params_trait = generators::generate_event_params_trait(&ctx);
    let data_trait = generators::generate_data_trait(&ctx);
    let action_trait = generators::generate_action_trait(&ctx);
    let event_enum = generators::generate_event_enum(&ctx);
    let event_id_enum = generators::generate_event_id_enum(&ctx);
    let state_id_enum = generators::generate_state_id_enum(&ctx);
    let states_enums = generators::generate_states_enums(&ctx);
    let transitions = generators::generate_transitions(&ctx);
    let fsm = generators::generate_fsm(&ctx);

    let module_name = &idents.module;
    let vis = &options.vis;
    Ok(quote::quote! {
        #vis mod #module_name {
            pub type NoEventData = ();
            #event_params_trait
            #data_trait
            #action_trait
            #state_id_enum
            #event_id_enum
            #states_enums
            #fsm
            #event_enum
            #transitions
        }
    })
}

pub struct GenerationContext<'a> {
    pub fsm: &'a fsm::UmlFsm,
    pub idents: &'a ident::Idents,
    pub methods: Vec<signatures::Method<'a>>,
    pub log_level: Option<log::Level>,
    pub asyncness: Asyncness,
}

/// Whether actions, and so everything calling them, are `async`.
#[derive(Clone, Copy)]
pub struct Asyncness(bool);

impl Asyncness {
    /// `async` in front of a `fn`, if async.
    pub fn keyword(self) -> GeneratedCode {
        if self.0 {
            quote::quote! { async }
        } else {
            quote::quote! {}
        }
    }

    /// `.await` after a call, if async.
    pub fn awaited(self) -> GeneratedCode {
        if self.0 {
            quote::quote! { .await }
        } else {
            quote::quote! {}
        }
    }

    pub fn is_async(self) -> bool {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::{codegen::Options, test::FsmTestData};

    fn create_codegen_test(
        test_data: FsmTestData,
        options: &Options,
        test_name: &str,
    ) -> std::path::PathBuf {
        let module_code = super::generate(test_data.parsed, options.clone()).unwrap();
        let complete_code = format!("#![allow(warnings)] {module_code}\n\nfn main() {{}}\n");

        let base_name = format!("target/tests/data/codegen/{test_name}");
        let base_path = Path::new(&base_name);
        std::fs::create_dir_all(base_path).unwrap();
        let file_path = base_path.join(format!("{}.rs", test_data.name));
        std::fs::write(&file_path, complete_code).unwrap();

        file_path
    }

    fn test_all_generators_with_options(options: &Options, test_name: &str) {
        let test_data = FsmTestData::all();
        let test_files = test_data.map(|data| create_codegen_test(data, options, test_name));
        let t = trybuild::TestCases::new();
        for test_file in test_files {
            t.pass(&test_file);
        }
    }

    /// The idents of the calls that panic: the generated code reaches none of them
    const PANICKING: [&str; 4] = ["unreachable", "panic", "unwrap", "expect"];

    /// The panicking idents `code` holds, also inside its groups
    fn panicking_idents(code: proc_macro2::TokenStream) -> Vec<String> {
        code.into_iter()
            .flat_map(|token| match token {
                proc_macro2::TokenTree::Group(group) => panicking_idents(group.stream()),
                proc_macro2::TokenTree::Ident(ident)
                    if PANICKING.contains(&&*ident.to_string()) =>
                {
                    vec![ident.to_string()]
                }
                _ => vec![],
            })
            .collect()
    }

    #[test]
    fn generated_code_has_no_panicking_calls() {
        let options = [
            Options::default(),
            Options {
                log_level: Some(log::Level::Info),
                ..Default::default()
            },
            Options {
                async_actions: true,
                ..Default::default()
            },
        ];
        for options in options {
            for test_data in FsmTestData::all() {
                let name = test_data.name;
                let code = super::generate(test_data.parsed, options.clone()).unwrap();
                let found = panicking_idents(code);
                assert!(found.is_empty(), "{name}: {found:?}");
            }
        }
    }

    #[test]
    fn state_named_like_the_fsm_is_rejected() {
        use crate::fsm::{TransitionParameters, UmlFsmBuilder};
        let mut builder = UmlFsmBuilder::new("Machine");
        builder.add_transition(TransitionParameters::Enter { target: "Machine" });
        let machine = builder.add_state("Machine");
        builder.set_scope(Some(machine));
        builder.add_transition(TransitionParameters::Enter { target: "Inner" });
        let fsm = builder.build().unwrap();

        let error = super::generate(fsm, Options::default()).unwrap_err();
        assert!(
            matches!(error, crate::error::Error::GeneratedNameClash { .. }),
            "{error:?}"
        );
    }

    /// `[*] --> A`, `A --> B` with `action`, and `B --> [*]` if `ends`
    fn fsm_with_action(action: &str, ends: bool) -> crate::fsm::UmlFsm {
        use crate::fsm::{TransitionParameters, UmlFsmBuilder};
        let mut builder = UmlFsmBuilder::new("Machine");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(TransitionParameters::Direct {
            source: "A",
            target: "B",
            action: Some(action.into()),
            guard: None,
        });
        if ends {
            builder.add_transition(TransitionParameters::Final {
                source: "B",
                event: None,
                action: None,
                guard: None,
            });
        }
        builder.build().unwrap()
    }

    #[test]
    fn action_named_like_a_hook_is_rejected() {
        for (action, ends) in [
            ("OnTransition", false),
            ("OnDiscarded", false),
            ("OnEnd", true),
        ] {
            let error =
                super::generate(fsm_with_action(action, ends), Options::default()).unwrap_err();
            assert!(
                matches!(error, crate::error::Error::GeneratedNameClash { .. }),
                "{action}: {error:?}"
            );
        }
    }

    #[test]
    fn action_named_on_end_is_accepted_without_a_final_state() {
        assert!(super::generate(fsm_with_action("OnEnd", false), Options::default()).is_ok());
    }

    #[test]
    fn all_generators_default_options() {
        let options = Options::default();
        test_all_generators_with_options(&options, "default_options");
    }

    #[test]
    fn all_generators_logging() {
        let options = Options {
            log_level: Some(log::Level::Info),
            ..Default::default()
        };
        test_all_generators_with_options(&options, "logging_options");
    }

    #[test]
    fn all_generators_async_actions() {
        let options = Options {
            log_level: Some(log::Level::Info),
            async_actions: true,
            ..Default::default()
        };
        test_all_generators_with_options(&options, "async_options");
    }
}
