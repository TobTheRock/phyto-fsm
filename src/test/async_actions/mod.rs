use crate::{
    error::Result,
    fsm::{Action, Event, TransitionParameters, UmlFsm, UmlFsmBuilder},
    test::{FsmTestData, utils::get_adjacent_file_path},
};

fn build_door_fsm() -> Result<UmlFsm> {
    let mut builder = UmlFsmBuilder::new("Door");

    // Composite Open built first like the parser does, so `Open` below resolves to it
    let open = builder.add_state("Open");
    builder.add_enter_action("Open", Action::from("StartTimer"));
    builder.add_exit_action("Open", Action::from("StopTimer"));
    builder.add_deferred_event("Open", Event::from("Lock"));
    builder.set_scope(Some(open));
    builder.add_transition(TransitionParameters::Enter { target: "Swinging" });
    builder.add_transition(TransitionParameters::Direct {
        source: "Swinging",
        target: "Resting",
        action: None,
        guard: Some(Action::from("HasStopped")),
    });
    builder.set_scope(None);

    builder.add_transition(TransitionParameters::Enter { target: "Closed" });
    builder.add_transition(TransitionParameters::Internal {
        source: "Closed",
        event: Event::from("Lock"),
        action: Some(Action::from("EngageLock")),
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Closed",
        target: "Open",
        event: Event::from("Push"),
        action: Some(Action::from("SwingOpen")),
        guard: Some(Action::from("IsUnlocked")),
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Open",
        target: "Closed",
        event: Event::from("Pull"),
        action: None,
        guard: None,
    });

    builder.build()
}

impl FsmTestData {
    pub fn async_actions() -> Self {
        let path = get_adjacent_file_path(file!(), "async_actions.puml");
        Self {
            name: "async_actions",
            content: include_str!("./async_actions.puml"),
            parsed: build_door_fsm().expect("Failed to create expected FSM"),
            path,
        }
    }
}
