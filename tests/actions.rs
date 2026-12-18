use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "../src/test/actions/actions.puml",
    log_level = "debug"
);

use mockall::{mock, predicate};
use test_fsm::{ITestFsmActions, ITestFsmData, ITestFsmEventParams};

mock! {
    TestFsmActions {}
    impl ITestFsmActions for TestFsmActions {
        fn handle_go_to_b(&mut self, state_a: &mut (), event: <MockTestFsmActions as ITestFsmEventParams>::GoToBParams);
        fn handle_go_to_a(&mut self, state_b: &mut (), event: <MockTestFsmActions as ITestFsmEventParams>::GoToAParams);
    }
}

impl ITestFsmEventParams for MockTestFsmActions {
    type GoToBParams = ();
    type GoToAParams = i32;
}

impl ITestFsmData for MockTestFsmActions {
    type Context = ();
    type StateAData = ();
    type StateBData = ();
}

impl AsRef<()> for MockTestFsmActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn actions_are_called_when_transitioning() {
    let param_for_handle_go_to_a = 7;
    let mut actions = MockTestFsmActions::new();

    actions
        .expect_handle_go_to_b()
        .returning(|_, _| ())
        .times(1);
    actions
        .expect_handle_go_to_a()
        .with(predicate::always(), predicate::eq(param_for_handle_go_to_a))
        .returning(|_, _| ())
        .times(1);
    let mut fsm = test_fsm::start_default(actions);
    fsm.go_to_b(());
    fsm.go_to_a(param_for_handle_go_to_a);
}

#[test]
fn no_action_called_when_no_transition() {
    let mut actions = MockTestFsmActions::new();
    actions.expect_handle_go_to_b().times(0);
    actions.expect_handle_go_to_a().times(0);
    let mut fsm = test_fsm::start_default(actions);
    // Trigger event that does not cause a transition from the initial state
    fsm.go_to_a(42);
}
