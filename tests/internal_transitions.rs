use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "../src/test/transitions/internal_transitions.puml",
    log_level = "debug"
);

use internal_transitions::{
    IInternalTransitionsActions, IInternalTransitionsEventParams, IStateAActions, IStateBActions,
    IStateBStateBaActions,
};
use mockall::{Sequence, mock};

// `handle_internal_event`/`handle_self_transition_event` are each owned by two state actions traits
// (StateA and StateB::StateBA), and StateB has composite state actions (accessor to StateBA plus its
// own enter/exit actions). Both are reasons mockall's single trait-impl form would clash, so fall
// back to one inherent mock with every method and hand-written trait impls that forward to it.
mock! {
    Actions {
        fn handle_internal_event(&mut self, params: <MockActions as IInternalTransitionsEventParams>::InternalEventParams);
        fn handle_self_transition_event(&mut self, params: <MockActions as IInternalTransitionsEventParams>::SelfTransitionEventParams);
        fn enter_state_a(&mut self);
        fn enter_state_b(&mut self);
        fn exit_state_a(&mut self);
        fn exit_state_b(&mut self);
    }
}

impl IInternalTransitionsEventParams for MockActions {
    type InternalEventParams = ();
    type SelfTransitionEventParams = ();
    type GoToBParams = ();
}

impl IStateAActions<MockActions> for MockActions {
    fn handle_internal_event(
        &mut self,
        params: <MockActions as IInternalTransitionsEventParams>::InternalEventParams,
    ) {
        MockActions::handle_internal_event(self, params)
    }
    fn handle_self_transition_event(
        &mut self,
        params: <MockActions as IInternalTransitionsEventParams>::SelfTransitionEventParams,
    ) {
        MockActions::handle_self_transition_event(self, params)
    }
    fn enter_state_a(&mut self) {
        MockActions::enter_state_a(self)
    }
    fn exit_state_a(&mut self) {
        MockActions::exit_state_a(self)
    }
}

impl IStateBStateBaActions<MockActions> for MockActions {
    fn handle_internal_event(
        &mut self,
        params: <MockActions as IInternalTransitionsEventParams>::InternalEventParams,
    ) {
        MockActions::handle_internal_event(self, params)
    }
    fn handle_self_transition_event(
        &mut self,
        params: <MockActions as IInternalTransitionsEventParams>::SelfTransitionEventParams,
    ) {
        MockActions::handle_self_transition_event(self, params)
    }
}

impl IStateBActions<MockActions> for MockActions {
    type StateBStateBaActions = Self;
    fn state_ba(&mut self) -> &mut Self {
        self
    }
    fn enter_state_b(&mut self) {
        MockActions::enter_state_b(self)
    }
    fn exit_state_b(&mut self) {
        MockActions::exit_state_b(self)
    }
}

// The mock implements every state actions trait
impl IInternalTransitionsActions for MockActions {
    type EventParams = Self;
    type StateAActions = Self;
    type StateBActions = Self;
    fn state_a(&mut self) -> &mut Self {
        self
    }
    fn state_b(&mut self) -> &mut Self {
        self
    }
}

struct Fixture {
    actions: MockActions,
    seq: Sequence,
}

impl Fixture {
    fn new() -> Self {
        let mut f = Self {
            actions: MockActions::new(),
            seq: Sequence::new(),
        };
        f.expect_enter_state_a();
        f
    }

    fn start(self) -> internal_transitions::InternalTransitions<MockActions> {
        internal_transitions::start(self.actions)
    }

    fn navigate_to_state_b(&mut self) {
        self.expect_exit_state_a();
        self.expect_enter_state_b();
    }

    fn expect_enter_state_a(&mut self) {
        self.actions
            .expect_enter_state_a()
            .returning(|| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_exit_state_a(&mut self) {
        self.actions
            .expect_exit_state_a()
            .returning(|| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_enter_state_b(&mut self) {
        self.actions
            .expect_enter_state_b()
            .returning(|| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_handle_internal_event(&mut self) {
        self.actions
            .expect_handle_internal_event()
            .returning(|_| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_handle_self_transition_event(&mut self) {
        self.actions
            .expect_handle_self_transition_event()
            .returning(|_| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }
}

// --- StateA (simple state) ---

#[test]
fn internal_transition_calls_action_but_not_exit_enter() {
    let mut f = Fixture::new();
    f.expect_handle_internal_event();
    f.actions.expect_exit_state_a().never();

    let mut fsm = f.start();
    fsm.internal_event(());
}

#[test]
fn self_transition_calls_action_and_exit_enter() {
    let mut f = Fixture::new();
    f.expect_handle_self_transition_event();
    f.expect_exit_state_a();
    f.expect_enter_state_a();

    let mut fsm = f.start();
    fsm.self_transition_event(());
}

// --- StateBa (substate inside composite StateB) ---

#[test]
fn composite_internal_transition_does_not_trigger_exit_enter() {
    let mut f = Fixture::new();
    f.navigate_to_state_b();
    f.expect_handle_internal_event();
    f.actions.expect_exit_state_b().never();

    let mut fsm = f.start();
    fsm.go_to_b(());
    fsm.internal_event(());
}

#[test]
fn composite_self_transition_does_not_trigger_parent_exit_enter() {
    let mut f = Fixture::new();
    f.navigate_to_state_b();
    f.expect_handle_self_transition_event();
    f.actions.expect_exit_state_b().never();

    let mut fsm = f.start();
    fsm.go_to_b(());
    fsm.self_transition_event(());
}
