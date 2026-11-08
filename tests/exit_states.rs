/// Test that an event-triggered transition to the top-level final state `[*]` ends the FSM.
///
/// Covers:
/// - The exit action of the state being left runs on the way to `[*]`
/// - The transition action on the `--> [*]` edge runs
/// - After reaching `[*]` the FSM has no active state and ignores further events
use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/exit_states/exit_states.puml",
    log_level = "debug"
);

use exit_states::{IActiveActions, IExitStatesActions, IExitStatesEventParams, NoEventData};
use mockall::mock;

// `goodbye` is the action on the top-level `Active --> [*]` transition, so it lives on the
// root trait itself rather than on a state actions trait; it's mocked as an inherent method
// alongside the `Active` state actions' `cleanup`, and the root trait impl below forwards to it.
mock! {
    ExitStatesActions {
        fn goodbye(&mut self, event: <MockExitStatesActions as IExitStatesEventParams>::ShutdownParams);
    }
    impl IActiveActions<MockExitStatesActions> for ExitStatesActions {
        fn cleanup(&mut self);
    }
}

impl IExitStatesEventParams for MockExitStatesActions {
    type WorkParams = NoEventData;
    type ShutdownParams = NoEventData;
}

impl IExitStatesActions for MockExitStatesActions {
    type EventParams = Self;
    type ActiveActions = Self;
    fn active(&mut self) -> &mut Self {
        self
    }
    fn goodbye(&mut self, params: <Self::EventParams as IExitStatesEventParams>::ShutdownParams) {
        MockExitStatesActions::goodbye(self, params)
    }
}

#[test]
fn shutdown_ends_the_fsm() {
    let mut actions = MockExitStatesActions::new();
    actions.expect_cleanup().returning(|| ()).times(1);
    actions.expect_goodbye().returning(|_| ()).times(1);

    let mut fsm = exit_states::start(actions);
    assert_eq!(
        fsm.active_state(),
        Some(exit_states::ExitStatesState::Active)
    );

    // Active --[Shutdown / Goodbye]--> [*]: exit action runs, then the FSM ends
    fsm.shutdown(());
    assert_eq!(fsm.active_state(), None, "reaching [*] ends the FSM");
}

#[test]
fn events_ignored_after_exit() {
    let mut actions = MockExitStatesActions::new();
    actions.expect_cleanup().returning(|| ()).times(1);
    actions.expect_goodbye().returning(|_| ()).times(1);

    let mut fsm = exit_states::start(actions);
    fsm.shutdown(());

    // FSM has ended: further events are no-ops, no actions fire
    fsm.work(());
    assert_eq!(fsm.active_state(), None);
}
