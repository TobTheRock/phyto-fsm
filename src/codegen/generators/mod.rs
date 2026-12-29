mod events;
mod fsm;
mod state;
mod traits;
mod transitions;

pub use events::{generate_event_enum, generate_event_id_enum};
pub use fsm::generate_fsm;
pub use state::{generate_state_id_enum, generate_states_enums};
pub use traits::{
    check_hook_names, generate_action_trait, generate_data_trait, generate_event_params_trait,
};
pub use transitions::generate_transitions;
