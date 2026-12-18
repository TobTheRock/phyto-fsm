use crate::{
    error::Result,
    fsm::{Action, Event, TransitionParameters, UmlFsm, UmlFsmBuilder},
    test::{FsmTestData, utils::get_adjacent_file_path},
};

/// Reconnecting TCP client: every state carries typed data, see `examples/state_data.rs`
fn build_client_fsm() -> Result<UmlFsm> {
    let mut builder = UmlFsmBuilder::new("Client");
    builder.add_transition(TransitionParameters::Enter {
        target: "Disconnected",
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Disconnected",
        target: "Reconnecting",
        event: Event("Connect".into()),
        action: Some(Action::from("StartConnecting")),
        guard: None,
    });
    let reconnecting = builder.add_state("Reconnecting");

    builder.set_scope(Some(reconnecting));
    builder.add_transition(TransitionParameters::Enter {
        target: "Connecting",
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Connecting",
        target: "Backoff",
        event: Event("Failed".into()),
        action: Some(Action::from("ScheduleRetry")),
        guard: Some(Action::from("CanRetry")),
    });
    builder.add_transition(TransitionParameters::Internal {
        source: "Backoff",
        event: Event("Tick".into()),
        action: Some(Action::from("CountDown")),
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Backoff",
        target: "Connecting",
        event: Event("Retry".into()),
        action: None,
        guard: Some(Action::from("BackoffElapsed")),
    });
    builder.set_scope(None);

    // Giving up: no action, so Disconnected's data is created by Default
    builder.add_transition(TransitionParameters::Event {
        source: "Connecting",
        target: "Disconnected",
        event: Event("Failed".into()),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Reconnecting",
        target: "Connected",
        event: Event("Established".into()),
        action: Some(Action::from("Open")),
        guard: None,
    });
    builder.add_transition(TransitionParameters::Internal {
        source: "Connected",
        event: Event("Received".into()),
        action: Some(Action::from("Store")),
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Connected",
        target: "Reconnecting",
        event: Event("Lost".into()),
        action: Some(Action::from("Reconnect")),
        guard: None,
    });

    builder.build()
}

impl FsmTestData {
    pub fn client() -> Self {
        let path = get_adjacent_file_path(file!(), "client.puml");
        Self {
            name: "client",
            content: include_str!("./client.puml"),
            parsed: build_client_fsm().expect("Failed to create expected FSM"),
            path,
        }
    }
}
