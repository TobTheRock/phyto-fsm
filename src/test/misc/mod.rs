use crate::{
    error::Result,
    fsm::{Event, TransitionParameters, UmlFsm, UmlFsmBuilder},
    test::{FsmTestData, utils::get_adjacent_file_path},
};

fn build_internal_names_fsm() -> Result<UmlFsm> {
    let mut builder = UmlFsmBuilder::new("InternalNames");
    builder.add_transition(TransitionParameters::Enter { target: "StateA" });
    builder.add_transition(TransitionParameters::Event {
        source: "StateA",
        target: "StateB",
        event: Event("TriggerEvent".into()),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "StateA",
        target: "StateB",
        event: Event("ChangeState".into()),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "StateA",
        target: "StateB",
        event: Event("Start".into()),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "StateA",
        target: "StateB",
        event: Event("Completion".into()),
        action: None,
        guard: None,
    });
    builder.build()
}

fn build_internal_type_names_fsm() -> Result<UmlFsm> {
    let mut builder = UmlFsmBuilder::new("Step");
    builder.add_transition(TransitionParameters::Enter { target: "Region" });
    builder.add_transition(TransitionParameters::Event {
        source: "Region",
        target: "Final",
        event: Event("Event".into()),
        action: None,
        guard: None,
    });
    builder.build()
}

impl FsmTestData {
    pub fn misc() -> Self {
        let path = get_adjacent_file_path(file!(), "internal_names.puml");
        Self {
            name: "internal_names",
            content: include_str!("./internal_names.puml"),
            parsed: build_internal_names_fsm().expect("Failed to create expected FSM"),
            path,
        }
    }

    pub fn internal_type_names() -> Self {
        let path = get_adjacent_file_path(file!(), "internal_type_names.puml");
        Self {
            name: "internal_type_names",
            content: include_str!("./internal_type_names.puml"),
            parsed: build_internal_type_names_fsm().expect("Failed to create expected FSM"),
            path,
        }
    }
}
