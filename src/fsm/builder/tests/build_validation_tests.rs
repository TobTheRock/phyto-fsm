use crate::error::Error;
use crate::fsm::{BuildError, TransitionParameters, UmlFsmBuilder};

/// The validation error rejecting `builder`.
pub(super) fn build_error(builder: UmlFsmBuilder) -> BuildError {
    match builder.build().unwrap_err() {
        Error::Validation(error) => error,
        other => panic!("expected a BuildError, got: {other:?}"),
    }
}

#[test]
fn build_without_enter_state_fails() {
    let builder = UmlFsmBuilder::new("TestFSM");
    let result = builder.build();
    assert!(result.is_err());
}

#[test]
fn build_with_multiple_enter_states_fails() {
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "Start" });
    builder.add_transition(TransitionParameters::Enter {
        target: "AnotherStart",
    });
    let result = builder.build();
    assert!(result.is_err());
}

#[test]
fn build_with_empty_name_fails() {
    let mut builder = UmlFsmBuilder::new("  ");
    builder.add_transition(TransitionParameters::Enter { target: "Start" });
    let result = builder.build();
    assert!(result.is_err());
}

#[test]
fn build_with_duplicate_events_per_action_fails() {
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "Start" });
    builder.add_transition(TransitionParameters::Event {
        source: "Start",
        target: "End",
        event: "EventA".into(),
        action: Some("DuplicateAction".into()),
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "Start",
        target: "End",
        event: "EventB".into(),
        action: Some("DuplicateAction".into()),
        guard: None,
    });
    assert!(matches!(
        build_error(builder),
        BuildError::MultipleEventsPerAction { .. }
    ));
}

#[test]
fn build_with_conflicting_transitions_fails() {
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "A" });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "B",
        event: "EventA".into(),
        action: None,
        guard: None,
    });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "C",
        event: "EventA".into(),
        action: None,
        guard: None,
    });
    let result = builder.build();
    assert!(result.is_err());
}

#[test]
fn build_with_guarded_conflicting_transitions_succeeds() {
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "A" });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "B",
        event: "EventA".into(),
        action: None,
        guard: Some("GuardOne".into()),
    });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "C",
        event: "EventA".into(),
        action: None,
        guard: Some("GuardTwo".into()),
    });
    let result = builder.build();
    assert!(result.is_ok());
}

#[test]
fn build_with_guarded_and_unguarded_default_succeeds() {
    // A guarded transition plus one unguarded "else" branch is deterministic: the guard is tried
    // first, the default catches the rest.
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "A" });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "B",
        event: "EventA".into(),
        action: None,
        guard: Some("GuardOne".into()),
    });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "C",
        event: "EventA".into(),
        action: None,
        guard: None,
    });
    let result = builder.build();
    assert!(result.is_ok());
}

#[test]
fn build_with_substate_exit_but_no_completion_fails() {
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "Working" });
    let working = builder.add_state("Working");

    builder.set_scope(Some(working));
    builder.add_transition(TransitionParameters::Enter { target: "Busy" });
    // `Busy` exits its region to `[*]`, but `Working` has no completion transition to redirect onto.
    builder.add_transition(TransitionParameters::Final {
        source: "Busy",
        event: Some("Finish".into()),
        action: None,
        guard: None,
    });
    builder.set_scope(None);

    assert!(matches!(
        build_error(builder),
        BuildError::SubstateExitWithoutCompletion { .. }
    ));
}

#[test]
fn build_with_duplicate_guards_per_event_fails() {
    let mut builder = UmlFsmBuilder::new("TestFSM");
    builder.add_transition(TransitionParameters::Enter { target: "A" });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "B",
        event: "EventA".into(),
        action: None,
        guard: Some("DuplicateGuard".into()),
    });
    builder.add_transition(TransitionParameters::Event {
        source: "A",
        target: "C",
        event: "EventA".into(),
        action: None,
        guard: Some("DuplicateGuard".into()),
    });
    assert!(matches!(
        build_error(builder),
        BuildError::DuplicateGuard(_)
    ));
}

/// An external transition action returns the data of the state it enters, so it may only be shared
/// between external transitions entering the same target.
mod shared_transition_actions {
    use super::build_error;
    use crate::fsm::{Action, BuildError, TransitionParameters, UmlFsmBuilder};

    const SHARED: &str = "SharedAction";

    fn builder_with_external_action(target: &'static str) -> UmlFsmBuilder {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(external("A", target));
        builder
    }

    fn external(source: &'static str, target: &'static str) -> TransitionParameters<'static> {
        TransitionParameters::Event {
            source,
            target,
            event: "Go".into(),
            action: Some(SHARED.into()),
            guard: None,
        }
    }

    fn assert_rejected(builder: UmlFsmBuilder) {
        let error = build_error(builder);
        assert!(
            matches!(&error, BuildError::ActionWithConflictingUses { action, .. } if action.0 == SHARED),
            "expected ActionWithConflictingUses, got: {error:?}"
        );
    }

    #[test]
    fn same_target_succeeds() {
        let mut builder = builder_with_external_action("C");
        builder.add_transition(external("B", "C"));
        assert!(builder.build().is_ok());
    }

    #[test]
    fn different_targets_fail() {
        let mut builder = builder_with_external_action("C");
        builder.add_transition(external("B", "D"));
        assert_rejected(builder);
    }

    #[test]
    fn direct_transition_with_different_target_fails() {
        let mut builder = builder_with_external_action("C");
        builder.add_transition(TransitionParameters::Direct {
            source: "B",
            target: "D",
            action: Some(SHARED.into()),
            guard: None,
        });
        assert_rejected(builder);
    }

    #[test]
    fn final_transition_and_real_target_fail() {
        let mut builder = builder_with_external_action("C");
        builder.add_transition(TransitionParameters::Final {
            source: "B",
            event: Some("Go".into()),
            action: Some(SHARED.into()),
            guard: None,
        });
        assert_rejected(builder);
    }

    #[test]
    fn internal_transition_fails() {
        let mut builder = builder_with_external_action("C");
        builder.add_transition(TransitionParameters::Internal {
            source: "B",
            event: "Go".into(),
            action: Some(SHARED.into()),
            guard: None,
        });
        assert_rejected(builder);
    }

    #[test]
    fn entry_action_fails() {
        let mut builder = builder_with_external_action("C");
        builder.add_enter_action("C", Action::from(SHARED));
        assert_rejected(builder);
    }

    #[test]
    fn exit_action_fails() {
        let mut builder = builder_with_external_action("C");
        builder.add_exit_action("C", Action::from(SHARED));
        assert_rejected(builder);
    }

    #[test]
    fn local_transition_into_enclosing_composite_and_entering_it_fail() {
        // `A1 --> A` stays inside `A` and enters nothing, `B --> A` enters `A` and creates its data.
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(external("B", "A"));
        let a = builder.add_state("A");
        builder.set_scope(Some(a));
        builder.add_transition(TransitionParameters::Enter { target: "A1" });
        builder.add_transition(external("A1", "A"));
        builder.set_scope(None);
        assert_rejected(builder);
    }

    #[test]
    fn redirected_substate_exits_share_the_completion_action() {
        // Both substate exits are redirected onto `Working --> Done / SharedAction`, copying the
        // action onto every exit with the same target.
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "Working" });
        builder.add_transition(TransitionParameters::Direct {
            source: "Working",
            target: "Done",
            action: Some(SHARED.into()),
            guard: None,
        });
        let working = builder.add_state("Working");
        builder.set_scope(Some(working));
        builder.add_transition(TransitionParameters::Enter { target: "Busy" });
        for source in ["Busy", "Idle"] {
            builder.add_transition(TransitionParameters::Final {
                source,
                event: None,
                action: None,
                guard: None,
            });
        }
        builder.set_scope(None);
        assert!(builder.build().is_ok());
    }
}

/// Every name becomes one method of the actions trait: a name is either a guard or an action, and
/// all its uses share one event.
mod action_signatures {
    use super::build_error;
    use crate::fsm::{Action, BuildError, TransitionParameters, UmlFsmBuilder};

    const SHARED: &str = "Shared";

    /// `A --> B : Go [Shared]`
    fn builder_with_guard() -> UmlFsmBuilder {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(TransitionParameters::Event {
            source: "A",
            target: "B",
            event: "Go".into(),
            action: None,
            guard: Some(SHARED.into()),
        });
        builder
    }

    fn internal(source: &'static str, event: &str) -> TransitionParameters<'static> {
        TransitionParameters::Internal {
            source,
            event: event.into(),
            action: Some(SHARED.into()),
            guard: None,
        }
    }

    fn assert_guard_used_as_action(builder: UmlFsmBuilder) {
        let error = build_error(builder);
        assert!(
            matches!(&error, BuildError::GuardUsedAsAction { guard } if guard.0 == SHARED),
            "expected GuardUsedAsAction, got: {error:?}"
        );
    }

    fn assert_multiple_events(builder: UmlFsmBuilder) {
        let error = build_error(builder);
        assert!(
            matches!(&error, BuildError::MultipleEventsPerAction { action, .. } if action.0 == SHARED),
            "expected MultipleEventsPerAction, got: {error:?}"
        );
    }

    #[test]
    fn guard_and_external_action_fail() {
        let mut builder = builder_with_guard();
        builder.add_transition(TransitionParameters::Event {
            source: "B",
            target: "A",
            event: "Go".into(),
            action: Some(SHARED.into()),
            guard: None,
        });
        assert_guard_used_as_action(builder);
    }

    #[test]
    fn guard_and_internal_action_fail() {
        let mut builder = builder_with_guard();
        builder.add_transition(internal("B", "Go"));
        assert_guard_used_as_action(builder);
    }

    #[test]
    fn guard_and_entry_action_fail() {
        let mut builder = builder_with_guard();
        builder.add_enter_action("B", Action::from(SHARED));
        assert_guard_used_as_action(builder);
    }

    #[test]
    fn guard_and_exit_action_fail() {
        let mut builder = builder_with_guard();
        builder.add_exit_action("B", Action::from(SHARED));
        assert_guard_used_as_action(builder);
    }

    #[test]
    fn guard_on_different_events_fails() {
        let mut builder = builder_with_guard();
        builder.add_transition(TransitionParameters::Event {
            source: "B",
            target: "A",
            event: "Back".into(),
            action: None,
            guard: Some(SHARED.into()),
        });
        assert_multiple_events(builder);
    }

    #[test]
    fn guard_on_the_same_event_may_be_shared() {
        let mut builder = builder_with_guard();
        builder.add_transition(TransitionParameters::Event {
            source: "B",
            target: "A",
            event: "Go".into(),
            action: None,
            guard: Some(SHARED.into()),
        });
        assert!(builder.build().is_ok());
    }

    #[test]
    fn internal_actions_on_the_same_event_may_be_shared() {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(internal("A", "Go"));
        builder.add_transition(internal("B", "Go"));
        assert!(builder.build().is_ok());
    }

    #[test]
    fn internal_actions_on_different_events_fail() {
        // The uses are not adjacent: another action lies between them.
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(internal("A", "Go"));
        builder.add_transition(TransitionParameters::Internal {
            source: "A",
            event: "Stop".into(),
            action: Some("Other".into()),
            guard: None,
        });
        builder.add_transition(internal("B", "Back"));
        assert_multiple_events(builder);
    }

    #[test]
    fn internal_and_entry_action_fail() {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_transition(internal("A", "Go"));
        builder.add_enter_action("A", Action::from(SHARED));
        assert_multiple_events(builder);
    }

    #[test]
    fn entry_and_exit_actions_may_be_shared() {
        let mut builder = UmlFsmBuilder::new("TestFSM");
        builder.add_transition(TransitionParameters::Enter { target: "A" });
        builder.add_state("B");
        builder.add_enter_action("A", Action::from(SHARED));
        builder.add_exit_action("B", Action::from(SHARED));
        assert!(builder.build().is_ok());
    }
}
