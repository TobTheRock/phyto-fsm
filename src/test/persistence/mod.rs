use crate::{
    error::Result,
    fsm::{Action, Event, TransitionParameters, UmlFsm, UmlFsmBuilder},
    test::{FsmTestData, utils::get_adjacent_file_path},
};

fn build_garden_fsm() -> Result<UmlFsm> {
    let mut builder = UmlFsmBuilder::new("Plant");

    builder.add_transition(TransitionParameters::Enter { target: "Seed" });
    builder.add_transition(TransitionParameters::Event {
        source: "Seed",
        target: "Growing",
        event: Event::from("Water"),
        action: Some(Action::from("Germinate")),
        guard: Some(Action::from("IsEnough")),
    });

    let growing = builder.add_state("Growing");
    builder.set_scope(Some(growing));
    builder.add_transition(TransitionParameters::Enter {
        target: "Sprouting",
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Sprouting",
        target: "Flowering",
        event: Event::from("Sun"),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Internal {
        source: "Flowering",
        event: Event::from("Sun"),
        action: Some(Action::from("Bloom")),
        guard: None,
    });
    builder.set_scope(None);

    builder.add_transition(TransitionParameters::Event {
        source: "Growing",
        target: "Wilting",
        event: Event::from("Drought"),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Wilting",
        target: "Growing",
        event: Event::from("Water"),
        action: None,
        guard: None,
    });

    builder.build()
}

impl FsmTestData {
    pub fn garden() -> Self {
        let path = get_adjacent_file_path(file!(), "garden.puml");
        Self {
            name: "garden",
            content: include_str!("./garden.puml"),
            parsed: build_garden_fsm().expect("Failed to create expected FSM"),
            path,
        }
    }
}
