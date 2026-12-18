/// Test typed state data with a reconnecting TCP client (see `examples/state_data.rs`).
///
/// Covers the data requirements:
/// 1. Composite-scoped data: `attempts` of `Reconnecting` survives `Connecting ⇄ Backoff` and
///    starts at 0 on every new `Reconnecting`
/// 2. Substate data built from parent data, both visible in the substate's actions and guards
/// 3. Data existing only in its state: the socket lives exactly while `Connected`, no `Option`
/// 4. Handover on transition: `addr` is passed `Reconnecting → Connected → Reconnecting`
/// 5. Shared, persistent context, read from outside via `client::context(&fsm)`
///
/// And how data is created: initial data via `start`/`start_default`, `Default` data for
/// transitions without action.
use std::cell::Cell;
use std::rc::Rc;

use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/state_data/client.puml");

use client::{
    ClientState, ClientStates, IClientActions, IClientData, IClientEventParams, NoEventData,
    ReconnectingStates,
};

type Addr = &'static str;
const ADDR: Addr = "example.org:80";

/// Sets its flag when dropped, to observe the end of the `Connected` state
struct Socket {
    received: Vec<u8>,
    closed: Rc<Cell<bool>>,
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.closed.set(true);
    }
}

#[derive(Default, Debug, PartialEq)]
struct Stats {
    total_bytes: usize,
    reconnects: u32,
}

#[derive(Default, Debug, PartialEq)]
struct Disconnected {
    connects: u32,
}

#[derive(Debug, PartialEq)]
struct Reconnecting {
    addr: Addr,
    attempts: u32,
    waited_ticks: u32,
}

#[derive(Debug, PartialEq)]
struct Backoff {
    remaining_ticks: u32,
}

struct Connected {
    addr: Addr,
    socket: Socket,
}

struct ClientActions {
    max_attempts: u32,
    stats: Stats,
}

impl ClientActions {
    fn new(max_attempts: u32) -> Self {
        Self {
            max_attempts,
            stats: Stats::default(),
        }
    }
}

impl IClientEventParams for ClientActions {
    type ConnectParams = Addr;
    type EstablishedParams = Socket;
    type FailedParams = NoEventData;
    type TickParams = NoEventData;
    type RetryParams = NoEventData;
    type ReceivedParams = Vec<u8>;
    type LostParams = NoEventData;
}

impl IClientData for ClientActions {
    type Context = Stats;
    type DisconnectedData = Disconnected;
    type ReconnectingData = Reconnecting;
    type ReconnectingConnectingData = ();
    type ReconnectingBackoffData = Backoff;
    type ConnectedData = Connected;
}

impl AsRef<Stats> for ClientActions {
    fn as_ref(&self) -> &Stats {
        &self.stats
    }
}

impl IClientActions for ClientActions {
    fn start_connecting(&mut self, from: &mut Disconnected, addr: Addr) -> Reconnecting {
        from.connects += 1;
        Reconnecting {
            addr,
            attempts: 0,
            waited_ticks: 0,
        }
    }

    fn open(&mut self, from: &mut Reconnecting, socket: Socket) -> Connected {
        Connected {
            addr: from.addr,
            socket,
        }
    }

    fn can_retry(&self, reconnecting: &Reconnecting, _connecting: &(), _: &()) -> bool {
        reconnecting.attempts < self.max_attempts
    }

    fn schedule_retry(&mut self, reconnecting: &mut Reconnecting, _: &mut (), _: ()) -> Backoff {
        reconnecting.attempts += 1;
        Backoff {
            remaining_ticks: 1 << reconnecting.attempts,
        }
    }

    fn count_down(&mut self, reconnecting: &mut Reconnecting, backoff: &mut Backoff, _: ()) {
        reconnecting.waited_ticks += 1;
        backoff.remaining_ticks -= 1;
    }

    fn backoff_elapsed(&self, reconnecting: &Reconnecting, backoff: &Backoff, _: &()) -> bool {
        backoff.remaining_ticks == 0 && reconnecting.waited_ticks > 0
    }

    fn store(&mut self, connected: &mut Connected, bytes: Vec<u8>) {
        self.stats.total_bytes += bytes.len();
        connected.socket.received.extend(bytes);
    }

    fn reconnect(&mut self, from: &mut Connected, _: ()) -> Reconnecting {
        self.stats.reconnects += 1;
        Reconnecting {
            addr: from.addr,
            attempts: 0,
            waited_ticks: 0,
        }
    }
}

type Client = client::Client<ClientActions>;

fn reconnecting(fsm: &Client) -> &Reconnecting {
    match client::state_of(fsm) {
        Some(ClientStates::Reconnecting(state)) => &state.data,
        _ => panic!("not reconnecting"),
    }
}

fn backoff(fsm: &Client) -> &Backoff {
    match client::state_of(fsm) {
        Some(ClientStates::Reconnecting(client::Reconnecting {
            substate: ReconnectingStates::Backoff(backoff),
            ..
        })) => &backoff.data,
        _ => panic!("not in backoff"),
    }
}

fn connected(fsm: &Client) -> &Connected {
    match client::state_of(fsm) {
        Some(ClientStates::Connected(state)) => &state.data,
        _ => panic!("not connected"),
    }
}

fn socket(closed: &Rc<Cell<bool>>) -> Socket {
    Socket {
        received: vec![],
        closed: closed.clone(),
    }
}

/// Ticks until the backoff has elapsed and retries, i.e. returns to `Connecting`
fn wait_and_retry(fsm: &mut Client) {
    while backoff(fsm).remaining_ticks > 0 {
        fsm.tick(());
    }
    fsm.retry(());
}

#[test]
fn start_passes_the_initial_data() {
    let fsm = client::start(ClientActions::new(1), Disconnected { connects: 7 });

    assert!(matches!(
        client::state_of(&fsm),
        Some(ClientStates::Disconnected(client::Disconnected {
            data: Disconnected { connects: 7 }
        }))
    ));
}

#[test]
fn start_default_creates_the_initial_data_by_default() {
    let fsm = client::start_default(ClientActions::new(1));

    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::Disconnected)
    );
    assert!(matches!(
        client::state_of(&fsm),
        Some(ClientStates::Disconnected(client::Disconnected {
            data: Disconnected { connects: 0 }
        }))
    ));
}

#[test]
fn transition_action_receives_source_data_and_creates_target_data() {
    let mut fsm = client::start_default(ClientActions::new(1));

    fsm.connect(ADDR);

    assert_eq!(
        reconnecting(&fsm),
        &Reconnecting {
            addr: ADDR,
            attempts: 0,
            waited_ticks: 0
        }
    );
    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::ReconnectingConnecting),
        "the initial substate is entered with default data"
    );
}

#[test]
fn composite_data_survives_substate_changes() {
    let mut fsm = client::start_default(ClientActions::new(2));
    fsm.connect(ADDR);

    fsm.failed(());
    assert_eq!(reconnecting(&fsm).attempts, 1);

    wait_and_retry(&mut fsm);
    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::ReconnectingConnecting)
    );
    assert_eq!(
        reconnecting(&fsm).attempts,
        1,
        "Backoff's exit keeps Reconnecting's data"
    );

    fsm.failed(());
    assert_eq!(reconnecting(&fsm).attempts, 2);
}

#[test]
fn composite_data_starts_anew_on_reentry() {
    let mut fsm = client::start_default(ClientActions::new(2));
    fsm.connect(ADDR);
    fsm.failed(());
    wait_and_retry(&mut fsm);
    fsm.established(socket(&Rc::default()));

    fsm.lost(());

    assert_eq!(reconnecting(&fsm).attempts, 0);
    assert_eq!(reconnecting(&fsm).waited_ticks, 0);
}

#[test]
fn substate_data_is_built_from_parent_data() {
    let mut fsm = client::start_default(ClientActions::new(2));
    fsm.connect(ADDR);

    fsm.failed(());
    assert_eq!(backoff(&fsm), &Backoff { remaining_ticks: 2 });

    wait_and_retry(&mut fsm);
    fsm.failed(());
    assert_eq!(
        backoff(&fsm),
        &Backoff { remaining_ticks: 4 },
        "waits 2^attempts ticks"
    );
}

#[test]
fn substate_actions_and_guards_see_parent_and_own_data() {
    let mut fsm = client::start_default(ClientActions::new(1));
    fsm.connect(ADDR);
    fsm.failed(());

    // internal transition: mutates the parent's and the substate's data
    fsm.tick(());
    assert_eq!(reconnecting(&fsm).waited_ticks, 1);
    assert_eq!(backoff(&fsm).remaining_ticks, 1);

    // guarded by the substate's data
    fsm.retry(());
    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::ReconnectingBackoff),
        "backoff not elapsed yet"
    );

    fsm.tick(());
    fsm.retry(());
    assert_eq!(
        client::state_of(&fsm).map(|s| s.id()),
        Some(ClientState::ReconnectingConnecting)
    );
}

#[test]
fn socket_lives_exactly_while_connected() {
    let closed = Rc::new(Cell::new(false));
    let mut fsm = client::start_default(ClientActions::new(1));
    fsm.connect(ADDR);

    fsm.established(socket(&closed));
    fsm.received(b"hi".to_vec());
    assert_eq!(connected(&fsm).socket.received, b"hi");
    assert!(!closed.get());

    fsm.lost(());
    assert!(closed.get(), "the socket is dropped on exit of Connected");
}

#[test]
fn addr_is_handed_over_between_states() {
    let mut fsm = client::start_default(ClientActions::new(1));
    fsm.connect(ADDR);

    fsm.established(socket(&Rc::default()));
    assert_eq!(connected(&fsm).addr, ADDR);

    fsm.lost(());
    assert_eq!(reconnecting(&fsm).addr, ADDR);
}

#[test]
fn context_is_shared_and_readable_from_outside() {
    let mut fsm = client::start_default(ClientActions::new(1));
    fsm.connect(ADDR);
    fsm.established(socket(&Rc::default()));
    fsm.received(b"hello".to_vec());
    fsm.lost(());
    fsm.established(socket(&Rc::default()));
    fsm.received(b"!".to_vec());

    let stats: &Stats = client::context(&fsm);
    assert_eq!(
        stats,
        &Stats {
            total_bytes: 6,
            reconnects: 1
        }
    );
}

#[test]
fn transition_without_action_creates_default_data() {
    let mut fsm = client::start(ClientActions::new(0), Disconnected { connects: 3 });
    fsm.connect(ADDR);

    // Connecting --> Disconnected : Failed (no action, CanRetry is false)
    fsm.failed(());

    assert!(matches!(
        client::state_of(&fsm),
        Some(ClientStates::Disconnected(client::Disconnected {
            data: Disconnected { connects: 0 }
        }))
    ));
}
