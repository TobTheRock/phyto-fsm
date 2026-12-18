use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "../src/test/composite_states/composite_states.puml",
    log_level = "debug"
);

use composite_states::{
    ICompositeStatesActions, ICompositeStatesData, ICompositeStatesEventParams,
};
use mockall::mock;

mock! {
    CompositeStatesActions {}
    impl ICompositeStatesActions for CompositeStatesActions {
        fn handle_go_to_aab(&mut self, state_a: &mut (), state_aa: &mut (), state_aaa: &mut (), event: <MockCompositeStatesActions as ICompositeStatesEventParams>::GoToAabParams);
        fn handle_go_to_ab(&mut self, state_a: &mut (), state_aa: &mut (), event: <MockCompositeStatesActions as ICompositeStatesEventParams>::GoToAbParams);
        fn handle_go_to_b(&mut self, state_a: &mut (), event: <MockCompositeStatesActions as ICompositeStatesEventParams>::GoToBParams);
    }
}

impl ICompositeStatesEventParams for MockCompositeStatesActions {
    type GoToAabParams = ();
    type GoToAbParams = ();
    type GoToBParams = ();
}

impl ICompositeStatesData for MockCompositeStatesActions {
    type Context = ();
    type StateAData = ();
    type StateAStateAaData = ();
    type StateAStateAaStateAaaData = ();
    type StateAStateAaStateAabData = ();
    type StateAStateAbData = ();
    type StateBData = ();
}

impl AsRef<()> for MockCompositeStatesActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn should_change_between_nested_substates() {
    let _ = stderrlog::new().verbosity(log::Level::Trace).init();
    let mut actions = MockCompositeStatesActions::new();
    // Only way to reach state AAB is through AAA -> entering substates works
    actions
        .expect_handle_go_to_aab()
        .returning(|_, _, _, _| ())
        .times(1);

    let mut fsm = composite_states::start_default(actions);
    fsm.go_to_aab(());
}

#[test]
fn should_change_between_substates() {
    let mut actions = MockCompositeStatesActions::new();
    // This guaranteses we can exit nested substates, if the parent has a respective transition for
    // the event
    actions
        .expect_handle_go_to_ab()
        .returning(|_, _, _| ())
        .times(1);
    let mut fsm = composite_states::start_default(actions);
    fsm.go_to_ab(());
}

#[test]
fn should_change_between_top_level_states() {
    let mut actions = MockCompositeStatesActions::new();
    // This guaranteses we can exit nested substates, if the parent has a respective transition for
    // the event
    actions
        .expect_handle_go_to_b()
        .returning(|_, _| ())
        .times(1);
    let mut fsm = composite_states::start_default(actions);
    fsm.go_to_b(());
}
