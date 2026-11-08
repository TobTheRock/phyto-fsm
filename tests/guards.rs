use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/transitions/guards.puml",
    log_level = "debug"
);

use guards::{
    IGuardsActions, IGuardsEventParams, IStateAActions, IStateBActions, IStateCActions,
    IStateCStateCaActions, IStateCStateCbActions,
};
use mockall::mock;

// StateC has composite state actions (it owns `action_to_c`, `ca_guard`, `cb_guard` and the accessors to its
// substates), so it can't be folded into a single mockall trait impl alongside the other states.
// Fall back to one inherent mock with every method, then hand-write the (thin) trait impls that
// forward to it and wire up the substate accessors.
mock! {
    GuardsActions {
        // Transition actions
        fn action_to_a(&mut self, event: <MockGuardsActions as IGuardsEventParams>::ChangeStateParams);
        fn action_to_b(&mut self, event: <MockGuardsActions as IGuardsEventParams>::ChangeStateParams);
        fn action_to_c(&mut self, event: <MockGuardsActions as IGuardsEventParams>::ChangeStateParams);
        fn action_to_ca(&mut self, event: <MockGuardsActions as IGuardsEventParams>::ChangeStateParams);
        fn action_to_cb(&mut self, event: <MockGuardsActions as IGuardsEventParams>::ChangeStateParams);
        // Guards
        fn a_guard(&self, event: &<MockGuardsActions as IGuardsEventParams>::ChangeStateParams) -> bool;
        fn b_guard(&self, event: &<MockGuardsActions as IGuardsEventParams>::ChangeStateParams) -> bool;
        fn c_guard(&self, event: &<MockGuardsActions as IGuardsEventParams>::ChangeStateParams) -> bool;
        fn ca_guard(&self, event: &<MockGuardsActions as IGuardsEventParams>::ChangeStateParams) -> bool;
        fn cb_guard(&self, event: &<MockGuardsActions as IGuardsEventParams>::ChangeStateParams) -> bool;
    }
}

impl IGuardsEventParams for MockGuardsActions {
    type ChangeStateParams = ();
}

// Guards are asked by the state being left: StateA for its outgoing transitions, StateC for the
// transitions into its substates
impl IStateAActions<MockGuardsActions> for MockGuardsActions {
    fn action_to_a(&mut self, event: ()) {
        MockGuardsActions::action_to_a(self, event)
    }
    fn a_guard(&self, event: &()) -> bool {
        MockGuardsActions::a_guard(self, event)
    }
    fn b_guard(&self, event: &()) -> bool {
        MockGuardsActions::b_guard(self, event)
    }
    fn c_guard(&self, event: &()) -> bool {
        MockGuardsActions::c_guard(self, event)
    }
}

impl IStateBActions<MockGuardsActions> for MockGuardsActions {
    fn action_to_b(&mut self, event: ()) {
        MockGuardsActions::action_to_b(self, event)
    }
}

impl IStateCStateCaActions<MockGuardsActions> for MockGuardsActions {
    fn action_to_ca(&mut self, event: ()) {
        MockGuardsActions::action_to_ca(self, event)
    }
}

impl IStateCStateCbActions<MockGuardsActions> for MockGuardsActions {
    fn action_to_cb(&mut self, event: ()) {
        MockGuardsActions::action_to_cb(self, event)
    }
}

impl IStateCActions<MockGuardsActions> for MockGuardsActions {
    type StateCStateCaActions = Self;
    type StateCStateCbActions = Self;
    fn state_ca(&mut self) -> &mut Self {
        self
    }
    fn state_cb(&mut self) -> &mut Self {
        self
    }
    fn action_to_c(&mut self, event: ()) {
        MockGuardsActions::action_to_c(self, event)
    }
    fn ca_guard(&self, event: &()) -> bool {
        MockGuardsActions::ca_guard(self, event)
    }
    fn cb_guard(&self, event: &()) -> bool {
        MockGuardsActions::cb_guard(self, event)
    }
}

// The mock implements every state actions trait
impl IGuardsActions for MockGuardsActions {
    type EventParams = Self;
    type StateAActions = Self;
    type StateBActions = Self;
    type StateCActions = Self;
    fn state_a(&mut self) -> &mut Self {
        self
    }
    fn state_b(&mut self) -> &mut Self {
        self
    }
    fn state_c(&mut self) -> &mut Self {
        self
    }
}

#[test]
fn no_transition_when_all_guards_deny() {
    let mut actions = MockGuardsActions::new();
    actions.expect_a_guard().returning(|_| false);
    actions.expect_b_guard().returning(|_| false);
    actions.expect_c_guard().returning(|_| false);
    actions.expect_action_to_a().never();
    actions.expect_action_to_b().never();
    actions.expect_action_to_c().never();

    let mut fsm = guards::start(actions);
    fsm.change_state(());
}

#[test]
fn guard_allows_specific_transition() {
    let mut actions = MockGuardsActions::new();
    actions.expect_a_guard().returning(|_| false);
    actions.expect_b_guard().returning(|_| true);
    actions.expect_action_to_b().returning(|_| ()).once();

    let mut fsm = guards::start(actions);
    fsm.change_state(());
}

#[test]
fn first_matching_guard_wins() {
    let mut actions = MockGuardsActions::new();
    actions.expect_a_guard().returning(|_| true);
    actions.expect_b_guard().returning(|_| true).never();
    actions.expect_action_to_a().returning(|_| ()).once();
    actions.expect_action_to_b().never();

    let mut fsm = guards::start(actions);
    fsm.change_state(());
}

#[test]
fn guard_on_composite_substate_transition() {
    let mut actions = MockGuardsActions::new();

    actions.expect_a_guard().returning(|_| false);
    actions.expect_b_guard().returning(|_| false);
    actions.expect_c_guard().returning(|_| true);
    actions.expect_ca_guard().returning(|_| true);

    actions.expect_action_to_c().returning(|_| ()).once();
    actions.expect_action_to_ca().returning(|_| ()).once();

    let mut fsm = guards::start(actions);
    fsm.change_state(()); // StateA -> StateC
    fsm.change_state(()); // StateC -> StateCa
}
