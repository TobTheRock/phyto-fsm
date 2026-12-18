/// Test an event-less ("completion") exit: `Done --> [*]` with no trigger fires as soon as
/// `Done` is reached, ending the FSM.
///
/// Covers:
/// - Reaching `Done` immediately follows its triggerless `--> [*]` to the final state
/// - `Done`'s exit action runs as it is torn down
/// - After the completion exit the FSM has no active state
use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/exit_states/completion_exit.puml",
    log_level = "debug"
);

use completion_exit::{
    ICompletionExitActions, ICompletionExitData, ICompletionExitEventParams, NoEventData,
};
use mockall::mock;

mock! {
    CompletionExitActions {}
    impl ICompletionExitActions for CompletionExitActions {
        fn cleanup(&mut self, done: &mut ());
    }
}

impl ICompletionExitEventParams for MockCompletionExitActions {
    type FinishParams = NoEventData;
}

impl ICompletionExitData for MockCompletionExitActions {
    type Context = ();
    type ActiveData = ();
    type DoneData = ();
}

impl AsRef<()> for MockCompletionExitActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn completion_exit_ends_the_fsm() {
    let mut actions = MockCompletionExitActions::new();
    actions.expect_cleanup().returning(|_| ()).times(1);

    let mut fsm = completion_exit::start_default(actions);
    assert_eq!(
        completion_exit::state_of(&fsm).map(|s| s.id()),
        Some(completion_exit::CompletionExitState::Active)
    );

    // Finish -> Done, whose event-less `--> [*]` fires immediately, ending the FSM
    fsm.finish(());
    assert_eq!(
        completion_exit::state_of(&fsm).map(|s| s.id()),
        None,
        "the completion exit ends the FSM"
    );
}

#[test]
fn events_ignored_after_completion_exit() {
    let mut actions = MockCompletionExitActions::new();
    actions.expect_cleanup().returning(|_| ()).times(1);

    let mut fsm = completion_exit::start_default(actions);
    fsm.finish(());

    // FSM has ended: further events are no-ops, exit action does not run again
    fsm.finish(());
    assert_eq!(completion_exit::state_of(&fsm).map(|s| s.id()), None);
}
