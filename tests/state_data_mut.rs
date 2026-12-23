/// Changing the data of a state from outside with `client::{state}_data_mut(&mut fsm)`.
use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/state_data/client.puml");

use client::{ClientState, IClientActions, IClientData, IClientEventParams};

const MAX_ATTEMPTS: u32 = 3;

/// `Reconnecting` counts its attempts, `Backoff` its remaining ticks
struct Actions;

impl IClientEventParams for Actions {
    client::event_params! {}
}

impl IClientData for Actions {
    client::data_types! {
        type ReconnectingData = u32;
        type ReconnectingBackoffData = u32;
    }
}

impl AsRef<()> for Actions {
    fn as_ref(&self) -> &() {
        &()
    }
}

impl IClientActions for Actions {
    fn start_connecting(&mut self, _: &mut (), _: ()) -> u32 {
        0
    }
    fn open(&mut self, _: &mut u32, _: ()) {}
    fn can_retry(&self, attempts: &u32, _: &(), _: &()) -> bool {
        *attempts < MAX_ATTEMPTS
    }
    fn schedule_retry(&mut self, attempts: &mut u32, _: &mut (), _: ()) -> u32 {
        *attempts += 1;
        1
    }
    fn count_down(&mut self, _: &mut u32, remaining_ticks: &mut u32, _: ()) {
        *remaining_ticks -= 1;
    }
    fn backoff_elapsed(&self, _: &u32, remaining_ticks: &u32, _: &()) -> bool {
        *remaining_ticks == 0
    }
    fn store(&mut self, _: &mut (), _: ()) {}
    fn reconnect(&mut self, _: &mut (), _: ()) -> u32 {
        0
    }
}

#[test]
fn changed_data_is_seen_by_the_next_guard() {
    let mut fsm = client::start_default(Actions);
    fsm.connect(());

    *client::reconnecting_data_mut(&mut fsm).unwrap() = MAX_ATTEMPTS;
    fsm.failed(());

    // `CanRetry` saw no attempts left, so `Failed` gave up
    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::Disconnected)
    );
}

#[test]
fn data_of_an_inactive_state_is_none() {
    let mut fsm = client::start_default(Actions);

    assert!(client::disconnected_data_mut(&mut fsm).is_some());
    assert!(client::reconnecting_data_mut(&mut fsm).is_none());
    assert!(client::reconnecting_connecting_data_mut(&mut fsm).is_none());
    assert!(client::connected_data_mut(&mut fsm).is_none());
}

#[test]
fn data_of_a_composite_is_reachable_while_a_substate_is_active() {
    let mut fsm = client::start_default(Actions);
    fsm.connect(());
    fsm.failed(());

    assert_eq!(client::reconnecting_data_mut(&mut fsm), Some(&mut 1));
    assert_eq!(
        client::reconnecting_backoff_data_mut(&mut fsm),
        Some(&mut 1)
    );
    assert!(client::reconnecting_connecting_data_mut(&mut fsm).is_none());

    // a change to the substate's data is seen by its next guard
    *client::reconnecting_backoff_data_mut(&mut fsm).unwrap() = 0;
    fsm.retry(());
    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::ReconnectingConnecting)
    );
}
