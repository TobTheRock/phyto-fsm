# State Data

Every state has a data type that lives exactly as long as the state is active, plus there is a context shared by
all states. Both are declared in the generated data trait `I{DiagramName}Data`; use `()` for states without data:

```rust,ignore
impl IClientData for ClientActions {
    type Context = Stats;               // shared, read from outside via client::context(&fsm)
    type DisconnectedData = Disconnected;
    type ReconnectingData = Reconnecting;
    type ReconnectingConnectingData = ();
    type ReconnectingBackoffData = Backoff;
    type ConnectedData = Connected;
}

// the actions own the context and hand it out via std's AsRef
impl AsRef<Stats> for ClientActions {
    fn as_ref(&self) -> &Stats { &self.stats }
}
```

To skip the `()` entries, the generated module has a macro per trait that implements every type you don't name
as `()` (`NoEventData` for event parameters). Names can come in any order, and a misspelled name is a compile
error. Outer attributes such as doc comments go on the generated item:

```rust,ignore
impl IClientData for ClientActions {
    client::data_types! {
        /// Counts over the whole connection
        type Context = Stats;
        type ConnectedData = Connected;
    }
}

impl IClientEventParams for ClientActions {
    client::event_params! { type EstablishedParams = Socket; }
}
```

The macros can only be used in the crate that calls `generate_fsm!`.

**Creation:** a state's data is created on entering it

- by the action of the transition into it, which returns the data:
  `fn open(&mut self, reconnecting: &mut Reconnecting, ..., params: Socket) -> Connected`
- for the initial state by the caller: `client::start(actions, data)`, or `client::start_default(actions)` if the
  data implements `Default`
- by `Default` otherwise (transitions without action, initial substates, states entered on the way to a deeper
  target). The generated trait then requires `Default` for that data type.

The data is dropped when its state is exited, so it never goes stale.

**Access:** every action and guard gets `&mut` (guards `&`) to the data of the state it belongs to and of all its
superstates, outermost first — for a transition that is its source state. So an action can only touch the data of
the states it runs in, checked at compile time. A method name used in several places gets only the data common to
all of them (e.g. a guard shared by several top level states gets none).

**Reading from outside:** accessors are free functions of the generated module (so they can't clash with event
methods):

```rust,ignore
client::state_of(&fsm)        // &ClientStates<_>, the active states with their data
client::state_of(&fsm).id()   // ClientState, the id of the innermost active state
client::context(&fsm)         // &Stats
```

`state_of` returns an `Option` only if the diagram has a top-level final state (`--> [*]`): `None` once the
machine has ended.

`ClientStates` lists the top level states. Each variant holds the state's struct, named like the state's id: its
`data` and, for a composite, its active `substate` (the enum of its substates, `Option` of it if it has no initial
substate), e.g.
`ClientStates::Reconnecting(Reconnecting { data, substate: ReconnectingStates::Backoff(backoff) })`.

**Resuming:** `client::resume(actions, states)` continues a machine in states you built yourself, e.g. restored
from a database after a restart. No action runs: the states count as entered and their direct transitions as
already tried. Deferred events are not part of the states, so save the states when none are pending.

**Saving:** with `serde = true` the states enum, the substates enums and the state structs derive `Serialize` and
`Deserialize` (add `serde` with the `derive` feature to your dependencies). Only the data types need to be
serializable, not the actions. The [persistent_garden example](https://github.com/TobTheRock/phytofsm/blob/main/examples/persistent_garden.rs)
keeps plants in a table and handles every event with load, `resume`, handle and save, e.g. for a service that
restarts or state shared between services.

See the [state_data example](https://github.com/TobTheRock/phytofsm/blob/main/examples/state_data.rs) for a
complete reconnecting client.
