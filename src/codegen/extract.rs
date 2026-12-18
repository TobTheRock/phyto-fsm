use itertools::Itertools;

use crate::fsm::{Event, UmlFsm};

pub fn events(fsm: &UmlFsm) -> impl Iterator<Item = &Event> {
    fsm.transitions()
        .filter_map(|t| t.event().copied())
        .unique()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsm::{TransitionParameters, UmlFsmBuilder};

    #[test]
    fn direct_transitions_not_in_events() {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(TransitionParameters::Direct {
            source: "A",
            target: "B",
            action: Some("DoSomething".into()),
            guard: None,
        });
        builder.add_transition(TransitionParameters::Event {
            source: "B",
            target: "A",
            event: "GoBack".into(),
            action: None,
            guard: None,
        });
        let fsm = builder.build().unwrap();

        let evts: Vec<_> = events(&fsm).collect();
        assert_eq!(evts.len(), 1);
        assert_eq!(evts[0], &Event::from("GoBack"));
    }
}
