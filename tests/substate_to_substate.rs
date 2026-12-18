use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "../src/test/composite_states/substate_to_substate.puml",
    log_level = "debug"
);

use mockall::mock;
use substate_to_substate::{
    ISubstateToSubstateActions, ISubstateToSubstateData, ISubstateToSubstateEventParams,
};

mock! {
    SubstateToSubstateActions {}
    impl ISubstateToSubstateActions for SubstateToSubstateActions {
        fn handle_go_to_ba(&mut self, state_a: &mut (), state_aa: &mut (), event: <MockSubstateToSubstateActions as ISubstateToSubstateEventParams>::GoToBaParams);
        fn handle_go_to_bb(&mut self, state_b: &mut (), state_ba: &mut (), event: <MockSubstateToSubstateActions as ISubstateToSubstateEventParams>::GoToBbParams);
    }
}

impl ISubstateToSubstateEventParams for MockSubstateToSubstateActions {
    type GoToBaParams = ();
    type GoToBbParams = ();
}

impl ISubstateToSubstateData for MockSubstateToSubstateActions {
    type Context = ();
    type StateAData = ();
    type StateAStateAaData = ();
    type StateBData = ();
    type StateBStateBaData = ();
    type StateBStateBbData = ();
}

impl AsRef<()> for MockSubstateToSubstateActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
fn should_transition_from_substate_to_substate_across_parents() {
    // let _ = stderrlog::new().verbosity(log::Level::Trace).init();
    let mut actions = MockSubstateToSubstateActions::new();
    // Starting in A::AA, transition to B::BA should trigger handle_go_to_ba
    actions
        .expect_handle_go_to_ba()
        .returning(|_, _, _| ())
        .times(1);

    let mut fsm = substate_to_substate::start_default(actions);
    fsm.go_to_ba(());
}

#[test]
fn should_transition_within_substate() {
    let mut actions = MockSubstateToSubstateActions::new();
    // First transition AA -> BA, then BA -> BB
    actions
        .expect_handle_go_to_ba()
        .returning(|_, _, _| ())
        .times(1);
    actions
        .expect_handle_go_to_bb()
        .returning(|_, _, _| ())
        .times(1);

    let mut fsm = substate_to_substate::start_default(actions);
    fsm.go_to_ba(());
    fsm.go_to_bb(());
}
