//! # State data: a reconnecting TCP client
//!
//! Shows how a state machine keeps data per state. The diagram is
//! [`src/test/state_data/client.puml`](../src/test/state_data/client.puml): a client that
//! connects, retries with a growing backoff (`Reconnecting` with the substates `Connecting` and
//! `Backoff`) and stores what it receives while `Connected`.
//!
//! How to use it:
//!
//! 1. Pick a data type for every state in `IClientData` (`()` if the state needs none), plus a
//!    `Context` shared by all states. The actions own the context and hand it out via `AsRef`.
//! 2. Create a state's data in the action of the transition into it, e.g. `open` returns the
//!    `Connected` data holding the socket. States entered without an action get `Default` data.
//! 3. Use the data in actions and guards: each gets the data of its state and of all enclosing
//!    states, e.g. `count_down` gets `Reconnecting`'s and `Backoff`'s. The data is dropped when
//!    its state is left, so the retry counter starts fresh on every reconnect.
//! 4. Read the active states with their data via `client::state_of(&fsm)`, and the context via
//!    `client::context(&fsm)`.

use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/state_data/client.puml");

use client::{
    ClientStates, IClientActions, IClientData, IClientEventParams, NoEventData, ReconnectingStates,
};

pub type Addr = &'static str;

pub struct Socket {
    pub received: Vec<u8>,
}

#[derive(Default)]
pub struct Stats {
    total_bytes: usize,
    reconnects: u32,
}

#[derive(Default)]
pub struct Disconnected {
    connects: u32,
}

pub struct Reconnecting {
    addr: Addr,
    attempts: u32,
}

pub struct Backoff {
    remaining_ticks: u32,
}

pub struct Connected {
    addr: Addr,
    socket: Socket, // no Option: exists exactly while Connected
}

/// Behaviour plus the shared context it works on
pub struct ClientActions {
    max_attempts: u32,
    stats: Stats,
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
        Reconnecting { addr, attempts: 0 }
    }
    // Defined on Reconnecting, so it sees Reconnecting's data, not that of the active substate
    fn open(&mut self, from: &mut Reconnecting, socket: Socket) -> Connected {
        Connected {
            addr: from.addr,
            socket,
        }
    }
    fn can_retry(&self, r: &Reconnecting, _connecting: &(), _: &NoEventData) -> bool {
        r.attempts < self.max_attempts
    }
    fn schedule_retry(
        &mut self,
        r: &mut Reconnecting,
        _connecting: &mut (),
        _: NoEventData,
    ) -> Backoff {
        r.attempts += 1;
        // r.socket  -> compile error: no field `socket` on `Reconnecting`
        Backoff {
            remaining_ticks: 1 << r.attempts,
        }
    }
    fn count_down(&mut self, _r: &mut Reconnecting, b: &mut Backoff, _: NoEventData) {
        b.remaining_ticks -= 1;
    }
    fn backoff_elapsed(&self, _r: &Reconnecting, b: &Backoff, _: &NoEventData) -> bool {
        b.remaining_ticks == 0
    }
    fn store(&mut self, c: &mut Connected, bytes: Vec<u8>) {
        self.stats.total_bytes += bytes.len();
        c.socket.received.extend(bytes);
    }
    fn reconnect(&mut self, from: &mut Connected, _: NoEventData) -> Reconnecting {
        self.stats.reconnects += 1;
        // attempts reset by construction, the old socket is dropped on exit of Connected
        Reconnecting {
            addr: from.addr,
            attempts: 0,
        }
    }
}

type Client = client::Client<ClientActions>;

fn attempts(c: &Client) -> u32 {
    match client::state_of(c).expect("running") {
        ClientStates::Reconnecting(state) => state.data.attempts,
        _ => panic!("not reconnecting"),
    }
}

fn backoff_ticks(c: &Client) -> Option<u32> {
    match client::state_of(c).expect("running") {
        ClientStates::Reconnecting(client::Reconnecting {
            substate: ReconnectingStates::Backoff(backoff),
            ..
        }) => Some(backoff.data.remaining_ticks),
        _ => None,
    }
}

fn main() {
    let mut c = client::start(
        ClientActions {
            max_attempts: 2,
            stats: Stats::default(),
        },
        Disconnected { connects: 0 },
    );

    c.connect("example.org:80");
    c.failed(());
    assert_eq!(attempts(&c), 1);
    assert_eq!(backoff_ticks(&c), Some(2));

    // retry is guarded by the substate's data
    c.tick(());
    c.retry(());
    assert_eq!(backoff_ticks(&c), Some(1));
    c.tick(());
    c.retry(());
    assert_eq!(backoff_ticks(&c), None, "back in Connecting");
    assert_eq!(attempts(&c), 1, "parent data survives the substate change");

    c.established(Socket { received: vec![] });
    c.received(b"hi".to_vec());
    let Some(ClientStates::Connected(con)) = client::state_of(&c) else {
        panic!("not connected")
    };
    assert_eq!(con.data.addr, "example.org:80");
    assert_eq!(con.data.socket.received, b"hi");

    c.lost(());
    assert_eq!(attempts(&c), 0);
    // `context` returns a `&Stats`, the actions stay hidden
    let stats: &Stats = client::context(&c);
    assert_eq!(stats.reconnects, 1);
    assert_eq!(stats.total_bytes, 2);

    // give up after max_attempts: Disconnected is entered without action -> Default data
    for _ in 0..2 {
        c.failed(());
        while backoff_ticks(&c).is_some() {
            c.tick(());
            c.retry(());
        }
    }
    c.failed(());
    assert!(matches!(
        client::state_of(&c),
        Some(ClientStates::Disconnected(client::Disconnected {
            data: Disconnected { connects: 0 }
        }))
    ));

    // initial data via Default
    let c = client::start_default(ClientActions {
        max_attempts: 0,
        stats: Stats::default(),
    });
    assert_eq!(
        client::state_of(&c).map(|s| s.id()),
        Some(client::ClientState::Disconnected)
    );
    println!("ok");
}
