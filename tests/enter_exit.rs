use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/actions/enter_exit.puml",
    log_level = "debug"
);

use enter_exit_actions::{
    IEnterExitActionsActions, IEnterExitActionsData, IEnterExitActionsEventParams,
};
use mockall::{Sequence, mock};

mock! {
    Actions {}
    impl IEnterExitActionsActions for Actions {
        fn enter_state_a(&mut self, state_a: &mut ());
        fn exit_state_a(&mut self, state_a: &mut ());
        fn enter_state_c(&mut self, state_c: &mut ());
        fn exit_state_c(&mut self, state_c: &mut ());
        fn enter_state_ca(&mut self, state_c: &mut (), state_ca: &mut ());
        fn exit_state_ca(&mut self, state_c: &mut (), state_ca: &mut ());
    }
}

impl IEnterExitActionsEventParams for MockActions {
    type GoToAFromAParams = ();
    type GoToBParams = ();
    type GoToAFromBParams = ();
    type GoToCParams = ();
    type GoToCaFromAParams = ();
    type GoToCbFromAParams = ();
    type GoToAFromCParams = ();
    type GoToCbParams = ();
    type GoToCFromCParams = ();
}

impl IEnterExitActionsData for MockActions {
    type Context = ();
    type StateAData = ();
    type StateBData = ();
    type StateCData = ();
    type StateCStateCaData = ();
    type StateCStateCbData = ();
}

impl AsRef<()> for MockActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

struct EnterExitTests {
    actions: MockActions,
    seq: Sequence,
}

impl EnterExitTests {
    fn new() -> Self {
        let mut t = Self {
            actions: MockActions::new(),
            seq: Sequence::new(),
        };
        // ignore: [*] -> A
        t.expect_enter_state_a();
        t
    }
    fn expect_enter_state_a(&mut self) {
        self.actions
            .expect_enter_state_a()
            .returning(|_| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_exit_state_a(&mut self) {
        self.actions
            .expect_exit_state_a()
            .returning(|_| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_enter_state_c(&mut self) {
        self.actions
            .expect_enter_state_c()
            .returning(|_| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_exit_state_c(&mut self) {
        self.actions
            .expect_exit_state_c()
            .returning(|_| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_enter_state_ca(&mut self) {
        self.actions
            .expect_enter_state_ca()
            .returning(|_, _| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_exit_state_ca(&mut self) {
        self.actions
            .expect_exit_state_ca()
            .returning(|_, _| ())
            .times(1)
            .in_sequence(&mut self.seq);
    }

    fn expect_a_to_c1(&mut self) {
        self.expect_exit_state_a();
        self.expect_enter_state_c();
        self.expect_enter_state_ca();
    }

    fn expect_a_to_c2(&mut self) {
        self.expect_exit_state_a();
        // C2 doesn't have its own enter, so it should call C's enter
        self.expect_enter_state_c();
    }
}

#[test]
fn enter_state_action_called_on_initial_state() {
    let mut actions = MockActions::new();
    actions.expect_enter_state_a().returning(|_| ()).times(1);

    let _fsm = enter_exit_actions::start_default(actions);
}

#[test]
fn exit_state_action_called_when_leaving_state() {
    let mut t = EnterExitTests::new();

    t.expect_exit_state_a();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_b(());
}

#[test]
fn enter_state_action_called_when_entering_state() {
    let mut t = EnterExitTests::new();

    // A -> B
    t.expect_exit_state_a();
    // B -> A
    t.expect_enter_state_a();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_b(());
    fsm.go_to_a_from_b(());
}

#[test]
fn parent_enter_before_substate_enter() {
    let mut t = EnterExitTests::new();

    t.expect_a_to_c1();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_ca_from_a(());
}

#[test]
fn substate_exit_before_parent_exit() {
    let mut t = EnterExitTests::new();

    t.expect_a_to_c1();

    // C1 -> A
    t.expect_exit_state_ca();
    t.expect_exit_state_c();
    t.expect_enter_state_a();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_ca_from_a(());
    fsm.go_to_a_from_c(());
}

#[test]
fn substate_entry_defaults_to_parent_enter() {
    let mut t = EnterExitTests::new();

    t.expect_a_to_c2();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_cb_from_a(());
}

#[test]
fn substate_exit_defaults_to_parent_exit() {
    let mut t = EnterExitTests::new();

    t.expect_a_to_c2();
    // C2 -> A
    t.expect_exit_state_c();
    t.expect_enter_state_a();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_cb_from_a(());
    fsm.go_to_a_from_c(());
}

#[test]
fn internal_substate_transition_only_calls_substate_actions() {
    let mut t = EnterExitTests::new();

    t.expect_a_to_c1();
    // C1 -> C2
    t.expect_exit_state_ca();
    t.actions.expect_enter_state_c().never();
    t.actions.expect_exit_state_c().never();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_ca_from_a(());
    fsm.go_to_cb(());
}

#[test]
fn self_transition_calls_exit_state_and_enter() {
    let mut t = EnterExitTests::new();

    t.expect_exit_state_a();
    t.expect_enter_state_a();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_a_from_a(());
}

// TODO internal transitions

#[test]
fn composite_self_transition_exits_and_reenters_the_composite() {
    let mut t = EnterExitTests::new();

    t.expect_a_to_c1();
    // C -> C: exit the active substate and C, re-enter C and its initial substate
    t.expect_exit_state_ca();
    t.expect_exit_state_c();
    t.expect_enter_state_c();
    t.expect_enter_state_ca();

    let mut fsm = enter_exit_actions::start_default(t.actions);
    fsm.go_to_ca_from_a(());
    fsm.go_to_c_from_c(());
}
