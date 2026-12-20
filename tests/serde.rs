//! With `serde = true` the states can be saved, e.g. to a database, and resumed after a restart.
use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/async_actions/async_actions.puml",
    serde = true
);

use door::{DoorState, DoorStates, IDoorActions, IDoorData, IDoorEventParams, Open};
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

#[test]
fn saved_states_resume_where_they_left_off() {
    let mut actions = MockDoorActions::new();
    actions.expect_is_unlocked().return_const(true);
    actions.expect_swing_open().return_const(7u32);
    actions.expect_start_timer().return_const(());
    actions.expect_has_stopped().return_const(false);
    let mut fsm = door::start_default(actions);
    fsm.push(());

    let saved = serde_json::to_string(door::state_of(&fsm).unwrap()).unwrap();
    drop(fsm);

    let mut actions = MockDoorActions::new();
    actions
        .expect_stop_timer()
        .withf(|open| *open == 7)
        .times(1)
        .return_const(());
    let restored: DoorStates<MockDoorActions> = serde_json::from_str(&saved).unwrap();
    let mut fsm = door::resume(actions, restored);
    assert!(matches!(
        door::state_of(&fsm),
        Some(DoorStates::Open(Open { data: 7, .. }))
    ));

    fsm.pull(());
    assert_eq!(
        door::state_of(&fsm).map(DoorStates::id),
        Some(DoorState::Closed)
    );
}
