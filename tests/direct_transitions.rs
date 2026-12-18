use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/transitions/direct_transitions.puml");

use direct_transitions::{
    IDirectTransitionsActions, IDirectTransitionsData, IDirectTransitionsEventParams,
};
use mockall::mock;

mock! {
    Actions {}
    impl IDirectTransitionsActions for Actions {
        // Direct transition actions (no event params)
        fn action_to_b(&mut self, state_a: &mut ());
        fn action_to_c(&mut self, state_b: &mut ());
        // Direct transition guards (no event params)
        fn can_go_to_c(&self, state_b: &()) -> bool;
        fn can_go_to_d(&self, state_b: &()) -> bool;
        // Enter actions
        fn enter_state_d(&mut self, state_d: &mut ());
    }
}

impl IDirectTransitionsEventParams for MockActions {
    type GoToAParams = ();
}

impl IDirectTransitionsData for MockActions {
    type Context = ();
    type StateAData = ();
    type StateBData = ();
    type StateCData = ();
    type StateDData = ();
}

impl AsRef<()> for MockActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn direct_transition_fires_on_start() {
    let mut actions = MockActions::new();

    // On start, StateA is entered, then direct transition to StateB fires
    actions.expect_action_to_b().returning(|_| ()).times(1);
    // No direct transitions from StateB match (guards return false)
    actions.expect_can_go_to_c().returning(|_| false);
    actions.expect_can_go_to_d().returning(|_| false);

    let _fsm = direct_transitions::start_default(actions);
}

#[test]
fn guarded_direct_transition_fires_when_guard_passes() {
    let mut actions = MockActions::new();

    // On start: direct transition StateA -> StateB
    actions.expect_action_to_b().returning(|_| ()).times(1);
    // StateB: CanGoToC returns true -> direct transition to StateC with action
    actions.expect_can_go_to_c().returning(|_| true);
    actions.expect_action_to_c().returning(|_| ()).times(1);

    let _fsm = direct_transitions::start_default(actions);
}

#[test]
fn guarded_direct_transition_to_state_with_enter_action() {
    let mut actions = MockActions::new();

    // On start: direct transition StateA -> StateB
    actions.expect_action_to_b().returning(|_| ()).times(1);
    // StateB: CanGoToC false, CanGoToD true -> direct transition to StateD
    actions.expect_can_go_to_c().returning(|_| false);
    actions.expect_can_go_to_d().returning(|_| true);
    actions.expect_enter_state_d().returning(|_| ()).times(1);

    let _fsm = direct_transitions::start_default(actions);
}

#[test]
fn direct_transition_after_event() {
    let mut actions = MockActions::new();

    // direct transition StateA -> StateB on start and after GoToA avent
    actions.expect_action_to_b().returning(|_| ()).times(2);
    actions.expect_can_go_to_c().returning(|_| false);
    actions.expect_can_go_to_d().returning(|_| false);

    let mut fsm = direct_transitions::start_default(actions);

    // Event-based transition back to StateA, which triggers direct to StateB again
    fsm.go_to_a(());
}
