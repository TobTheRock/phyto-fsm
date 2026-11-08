/// Test that the FSM generated from deferred.puml handles deferred events correctly.
///
/// Covers:
/// - Events deferred in one state fire after transitioning to a state that handles them
/// - Events re-deferred when transitioning to another deferring state
/// - Events re-evaluated after direct transitions
use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/deferred_events/deferred.puml",
    log_level = "debug"
);

use deferred_events::{
    IDeferredEventsActions, IDeferredEventsEventParams, IStateAActions, IStateCActions,
    IStateDActions, IStateEActions, IStateEStateBActions, IStateEStateFActions, NoEventData,
};
use mockall::mock;

// Note: the generated module nests `StateB` under `StateE` (`StateE::StateB`), because `StateF
// -> StateB` is declared inside the `state StateE { ... }` block in the puml. The transition
// graph and action wiring are unaffected (every edge still targets the same state actions), so the
// state actions are exercised through `IStateEStateBActions` below instead of a top-level
// `IStateBActions`.
mock! {
    DeferredEventsActions {}
    impl IStateEStateFActions<MockDeferredEventsActions> for DeferredEventsActions {
        fn enter_state_f(&mut self);
    }
    impl IStateEStateBActions<MockDeferredEventsActions> for DeferredEventsActions {
        fn enter_state_b(&mut self);
    }
    impl IStateAActions<MockDeferredEventsActions> for DeferredEventsActions {
        fn enter_state_a(&mut self);
    }
    impl IStateCActions<MockDeferredEventsActions> for DeferredEventsActions {
        fn enter_state_c(&mut self);
    }
    impl IStateDActions<MockDeferredEventsActions> for DeferredEventsActions {
        fn enter_state_d(&mut self);
    }
}

impl IDeferredEventsEventParams for MockDeferredEventsActions {
    type GoToAParams = NoEventData;
    type GoToBParams = NoEventData;
    type GoToCParams = NoEventData;
    type GoToDParams = NoEventData;
    type GoToFParams = NoEventData;
    type GoToBFromCParams = NoEventData;
    type GoToBFromFParams = NoEventData;
}

// The mock implements every state actions trait
impl IDeferredEventsActions for MockDeferredEventsActions {
    type EventParams = Self;
    type StateEActions = Self;
    type StateAActions = Self;
    type StateCActions = Self;
    type StateDActions = Self;
    fn state_e(&mut self) -> &mut Self {
        self
    }
    fn state_a(&mut self) -> &mut Self {
        self
    }
    fn state_c(&mut self) -> &mut Self {
        self
    }
    fn state_d(&mut self) -> &mut Self {
        self
    }
}

impl IStateEActions<MockDeferredEventsActions> for MockDeferredEventsActions {
    type StateEStateFActions = Self;
    type StateEStateBActions = Self;
    fn state_f(&mut self) -> &mut Self {
        self
    }
    fn state_b(&mut self) -> &mut Self {
        self
    }
}

#[test]
fn deferred_event_fires_after_leaving_deferring_state() {
    let mut actions = MockDeferredEventsActions::new();

    actions.expect_enter_state_a().returning(|| ()).times(2); // once on start, once when deferred GoToA fires
    actions.expect_enter_state_b().returning(|| ()).times(1); // GoToB transitions to StateB
    actions.expect_enter_state_c().never();
    actions.expect_enter_state_d().never();

    let mut fsm = deferred_events::start(actions);

    // In StateA: GoToA is deferred
    fsm.go_to_a(());

    // GoToB transitions StateA -> StateB
    // Deferred GoToA fires in StateB: StateB -> StateA (enter_state_a called again)
    fsm.go_to_b(());
}

#[test]
fn event_is_redeferred() {
    let mut actions = MockDeferredEventsActions::new();

    actions.expect_enter_state_a().returning(|| ()).times(2); // once on start, once when deferred GoToA finally fires
    actions.expect_enter_state_b().returning(|| ()).times(1); // GoToBFromC transitions StateC -> StateB
    actions.expect_enter_state_c().returning(|| ()).times(1); // GoToC transitions StateA -> StateC
    actions.expect_enter_state_d().never();

    let mut fsm = deferred_events::start(actions);

    // GoToA is deferred in StateA
    fsm.go_to_a(());

    // GoToC: StateA -> StateC. Deferred GoToA is re-evaluated: also deferred in StateC (re-deferred)
    fsm.go_to_c(());

    // GoToBFromC: StateC -> StateB. Deferred GoToA fires: StateB -> StateA
    fsm.go_to_b_from_c(());
}

#[test]
fn deferred_event_fires_after_direct_transition() {
    let mut actions = MockDeferredEventsActions::new();

    actions.expect_enter_state_a().returning(|| ()).times(2); // once on start, once when deferred GoToA fires
    actions.expect_enter_state_b().returning(|| ()).times(1); // direct transition StateD -> StateB
    actions.expect_enter_state_c().never();
    actions.expect_enter_state_d().returning(|| ()).times(1); // GoToD transitions StateA -> StateD

    let mut fsm = deferred_events::start(actions);

    // GoToA is deferred in StateA
    fsm.go_to_a(());

    // GoToD: StateA -> StateD, direct transition StateD -> StateB
    // Deferred GoToA fires in StateB: StateB -> StateA
    fsm.go_to_d(());
}

#[test]
fn substate_inherits_defer() {
    let mut actions = MockDeferredEventsActions::new();

    actions.expect_enter_state_a().returning(|| ()).times(2); // once on start, once when deferred GoToA fires
    actions.expect_enter_state_b().returning(|| ()).times(1); //  transition//  StateF -> StateB
    actions.expect_enter_state_c().never();
    actions.expect_enter_state_d().never();
    actions.expect_enter_state_f().returning(|| ()).times(1); // transitions StateA -> StateF

    let mut fsm = deferred_events::start(actions);

    fsm.go_to_f(());
    // GoToA is deferred in StateF
    fsm.go_to_a(());

    // Deferred GoTo fires
    fsm.go_to_b_from_f(());
}
