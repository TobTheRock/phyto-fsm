use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "../src/test/composite_states/substate_to_substate.puml",
    log_level = "debug"
);

use mockall::mock;
use substate_to_substate::{
    IStateBActions, IStateBStateBaActions, IStateBStateBbActions, ISubstateToSubstateActions,
    ISubstateToSubstateEventParams,
};

mock! {
    SubstateToSubstateActions {}
    impl IStateBStateBaActions<MockSubstateToSubstateActions> for SubstateToSubstateActions {
        fn handle_go_to_ba(&mut self, event: <MockSubstateToSubstateActions as ISubstateToSubstateEventParams>::GoToBaParams);
    }
    impl IStateBStateBbActions<MockSubstateToSubstateActions> for SubstateToSubstateActions {
        fn handle_go_to_bb(&mut self, event: <MockSubstateToSubstateActions as ISubstateToSubstateEventParams>::GoToBbParams);
    }
}

impl ISubstateToSubstateEventParams for MockSubstateToSubstateActions {
    type GoToBaParams = ();
    type GoToBbParams = ();
}

impl IStateBActions<MockSubstateToSubstateActions> for MockSubstateToSubstateActions {
    type StateBStateBaActions = Self;
    type StateBStateBbActions = Self;
    fn state_ba(&mut self) -> &mut Self {
        self
    }
    fn state_bb(&mut self) -> &mut Self {
        self
    }
}

// The mock implements every state actions trait
impl ISubstateToSubstateActions for MockSubstateToSubstateActions {
    type EventParams = Self;
    type StateBActions = Self;
    fn state_b(&mut self) -> &mut Self {
        self
    }
}

#[test]
fn should_transition_from_substate_to_substate_across_parents() {
    // let _ = stderrlog::new().verbosity(log::Level::Trace).init();
    let mut actions = MockSubstateToSubstateActions::new();
    // Starting in A::AA, transition to B::BA should trigger handle_go_to_ba
    actions.expect_handle_go_to_ba().returning(|_| ()).times(1);

    let mut fsm = substate_to_substate::start(actions);
    fsm.go_to_ba(());
}

#[test]
fn should_transition_within_substate() {
    let mut actions = MockSubstateToSubstateActions::new();
    // First transition AA -> BA, then BA -> BB
    actions.expect_handle_go_to_ba().returning(|_| ()).times(1);
    actions.expect_handle_go_to_bb().returning(|_| ()).times(1);

    let mut fsm = substate_to_substate::start(actions);
    fsm.go_to_ba(());
    fsm.go_to_bb(());
}
