//! Resuming a machine in saved states, e.g. restored from a database.
use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/async_actions/async_actions.puml");

use door::{
    Door, DoorEventOutcome, DoorState, DoorStates, IDoorActions, IDoorData, IDoorEventParams, Open,
    OpenResting, OpenStates, OpenSwinging,
};
use mockall::mock;

mock! {
    DoorActions {}
    impl IDoorActions for DoorActions {
        fn engage_lock(&mut self, closed: &mut (), params: ());
        fn swing_open(&mut self, closed: &mut (), params: ()) -> u32;
        fn start_timer(&mut self, open: &mut u32);
        fn stop_timer(&mut self, open: &mut u32);
        fn is_unlocked(&self, closed: &(), event: &()) -> bool;
        fn has_stopped(&self, open: &u32, swinging: &()) -> bool;
    }
}

impl IDoorEventParams for MockDoorActions {
    door::event_params! {}
}

impl IDoorData for MockDoorActions {
    door::data_types! { type OpenData = u32; }
}

impl AsRef<()> for MockDoorActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

fn resumed(
    actions: MockDoorActions,
    substate: OpenStates<MockDoorActions>,
) -> Door<MockDoorActions> {
    door::resume(actions, DoorStates::Open(Open { data: 7, substate }))
}

fn id(fsm: &Door<MockDoorActions>) -> Option<DoorState> {
    door::state_of(fsm).map(DoorStates::id)
}

#[test]
fn resume_runs_no_action() {
    let mut actions = MockDoorActions::new();
    // not entered again
    actions.expect_start_timer().never();
    // `Swinging -> Resting` counts as tried
    actions.expect_has_stopped().never();

    let fsm = resumed(actions, OpenStates::Swinging(OpenSwinging { data: () }));

    assert_eq!(id(&fsm), Some(DoorState::OpenSwinging));
}

#[test]
fn resumed_machine_continues_with_the_restored_data() {
    let mut actions = MockDoorActions::new();
    actions
        .expect_stop_timer()
        .withf(|open| *open == 7)
        .times(1)
        .return_const(());

    let mut fsm = resumed(actions, OpenStates::Resting(OpenResting { data: () }));

    assert_eq!(fsm.pull(()), DoorEventOutcome::Handled);
    assert_eq!(id(&fsm), Some(DoorState::Closed));
}
