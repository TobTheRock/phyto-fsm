/// Test that a top-level composite region can exit to `[*]`, ending the FSM.
///
/// Covers:
/// - The active substate is torn down (its exit runs) on the way to `[*]`
/// - The composite's own exit action runs
/// - The transition action on the `--> [*]` edge runs
/// - After reaching `[*]` the FSM has no active state and ignores further events
use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/exit_states/composite_exit.puml",
    log_level = "debug"
);

use composite_exit::{
    ICompositeExitActions, ICompositeExitData, ICompositeExitEventParams, NoEventData,
};
use mockall::mock;

mock! {
    CompositeExitActions {}
    impl ICompositeExitActions for CompositeExitActions {
        fn cleanup(&mut self, working: &mut ());
        fn goodbye(&mut self, working: &mut (), event: <MockCompositeExitActions as ICompositeExitEventParams>::ShutdownParams);
    }
}

impl ICompositeExitEventParams for MockCompositeExitActions {
    type PauseParams = NoEventData;
    type ResumeParams = NoEventData;
    type ShutdownParams = NoEventData;
}

impl ICompositeExitData for MockCompositeExitActions {
    type Context = ();
    type WorkingData = ();
    type WorkingBusyData = ();
    type WorkingIdleData = ();
}

impl AsRef<()> for MockCompositeExitActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn shutdown_from_composite_ends_the_fsm() {
    let mut actions = MockCompositeExitActions::new();
    actions.expect_cleanup().returning(|_| ()).times(1);
    actions.expect_goodbye().returning(|_, _| ()).times(1);

    let mut fsm = composite_exit::start_default(actions);
    assert_eq!(
        composite_exit::state_of(&fsm).map(|s| s.id()),
        Some(composite_exit::CompositeExitState::WorkingBusy),
        "starts in the composite's initial substate"
    );

    // Working --[Shutdown / Goodbye]--> [*]: the substate and composite exit, then the FSM ends
    fsm.shutdown(());
    assert_eq!(
        composite_exit::state_of(&fsm).map(|s| s.id()),
        None,
        "reaching [*] ends the FSM"
    );
}

#[test]
fn events_ignored_after_composite_exit() {
    let mut actions = MockCompositeExitActions::new();
    actions.expect_cleanup().returning(|_| ()).times(1);
    actions.expect_goodbye().returning(|_, _| ()).times(1);

    let mut fsm = composite_exit::start_default(actions);
    fsm.shutdown(());

    // FSM has ended: further events are no-ops
    fsm.pause(());
    assert_eq!(composite_exit::state_of(&fsm).map(|s| s.id()), None);
}
