//! Resuming a machine in saved states, e.g. restored from a database.
use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/async_actions/async_actions.puml");

use door::{
    Door, DoorEventOutcome, DoorState, DoorStates, IDoorActions, IDoorData, Open, OpenResting,
    OpenStates, OpenSwinging,
};

// Records the actions it runs, readable via `door::context`
#[derive(Default)]
struct Recorder {
    calls: Vec<String>,
}

impl door::IDoorEventParams for Recorder {
    door::event_params! {}
}

impl IDoorData for Recorder {
    door::data_types! {
        type Context = Vec<String>;
        type OpenData = u32;
    }
}

impl AsRef<Vec<String>> for Recorder {
    fn as_ref(&self) -> &Vec<String> {
        &self.calls
    }
}

impl IDoorActions for Recorder {
    fn engage_lock(&mut self, _: &mut (), _: ()) {
        self.calls.push("engage_lock".into());
    }
    fn swing_open(&mut self, _: &mut (), _: ()) -> u32 {
        self.calls.push("swing_open".into());
        0
    }
    fn start_timer(&mut self, _: &mut u32) {
        self.calls.push("start_timer".into());
    }
    fn stop_timer(&mut self, open: &mut u32) {
        self.calls.push(format!("stop_timer {open}"));
    }
    fn is_unlocked(&self, _: &(), _: &()) -> bool {
        true
    }
    fn has_stopped(&self, _: &u32, _: &()) -> bool {
        true
    }
}

fn resumed(substate: OpenStates<Recorder>) -> Door<Recorder> {
    let state = DoorStates::Open(Open { data: 7, substate });
    door::resume(Recorder::default(), state)
}

#[test]
fn resume_runs_no_action() {
    // `has_stopped` would take Swinging -> Resting, but the direct transition counts as tried
    let fsm = resumed(OpenStates::Swinging(OpenSwinging { data: () }));

    assert_eq!(
        door::state_of(&fsm).map(DoorStates::id),
        Some(DoorState::OpenSwinging)
    );
    assert!(door::context(&fsm).is_empty());
}

#[test]
fn resumed_machine_continues_with_the_restored_data() {
    let mut fsm = resumed(OpenStates::Resting(OpenResting { data: () }));

    assert_eq!(fsm.pull(()), DoorEventOutcome::Handled);

    assert_eq!(
        door::state_of(&fsm).map(DoorStates::id),
        Some(DoorState::Closed)
    );
    assert_eq!(door::context(&fsm), &["stop_timer 7"]);
}
