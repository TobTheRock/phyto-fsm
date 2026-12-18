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

use exit_states::{IExitStatesActions, IExitStatesData, IExitStatesEventParams, NoEventData};
use mockall::mock;

mock! {
    ExitStatesActions {}
    impl IExitStatesActions for ExitStatesActions {
        fn cleanup(&mut self, active: &mut ());
        fn goodbye(&mut self, active: &mut (), event: <MockExitStatesActions as IExitStatesEventParams>::ShutdownParams);
    }
}

impl IExitStatesEventParams for MockExitStatesActions {
    type WorkParams = NoEventData;
    type ShutdownParams = NoEventData;
}

impl IExitStatesData for MockExitStatesActions {
    type Context = ();
    type ActiveData = ();
}

impl AsRef<()> for MockExitStatesActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn shutdown_ends_the_fsm() {
    let mut actions = MockExitStatesActions::new();
    actions.expect_cleanup().returning(|_| ()).times(1);
    actions.expect_goodbye().returning(|_, _| ()).times(1);

    let mut fsm = exit_states::start_default(actions);
    assert_eq!(
        exit_states::state_of(&fsm).map(|s| s.id()),
        Some(exit_states::ExitStatesState::Active)
    );

    // Active --[Shutdown / Goodbye]--> [*]: exit action runs, then the FSM ends
    fsm.shutdown(());
    assert_eq!(
        exit_states::state_of(&fsm).map(|s| s.id()),
        None,
        "reaching [*] ends the FSM"
    );
}

#[test]
fn events_ignored_after_exit() {
    let mut actions = MockExitStatesActions::new();
    actions.expect_cleanup().returning(|_| ()).times(1);
    actions.expect_goodbye().returning(|_, _| ()).times(1);

    let mut fsm = exit_states::start_default(actions);
    fsm.shutdown(());

    // FSM has ended: further events are no-ops, no actions fire
    fsm.work(());
    assert_eq!(exit_states::state_of(&fsm).map(|s| s.id()), None);
}
