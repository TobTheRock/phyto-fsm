pub type Result<T> = std::result::Result<T, Error>;

#[derive(PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid macro input: {0}")]
    InvalidInput(String),
    #[error("Failed to open file {0}: {1}")]
    InvalidFile(String, String),
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("Build error: {0}")]
    Validation(#[from] crate::fsm::BuildError),
    #[error("Naming template error: {0}")]
    NamingTemplate(String),
    #[error(
        "Two generated items would be named `{name}`, e.g. a state named like the FSM. Rename the \
         state or change the naming template."
    )]
    GeneratedNameClash { name: String },
    #[error(
        "The action or guard `{name}` is named like a hook of the actions trait. Rename the action \
         or guard."
    )]
    HookNameClash { name: String },
}
