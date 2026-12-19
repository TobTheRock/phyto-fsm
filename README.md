# Phyto FSM

A Rust procedural macro for generating state machines from PlantUML diagrams.

[![CI](https://github.com/TobTheRock/phytofsm/actions/workflows/ci.yml/badge.svg)](https://github.com/TobTheRock/phytofsm/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/phyto-fsm)](https://crates.io/crates/phyto-fsm)
[![Documentation](https://docs.rs/phyto-fsm/badge.svg)](https://docs.rs/phyto-fsm)

## Overview

Many state machine frameworks provide the possibility to create a visualization from your FSM
defined by the source code, which then can be e.g. added to your documentation.
`phyto-fsm` does it the opposite way:

- you create a visual representation of an FSM using a [PlantUML state diagram](https://plantuml.com/state-diagram)
- `phyto-fsm`
  - parses the diagram during compile time
  - generates a type-safe FSM representation as well as a trait to handle actions such as on transitions
- using the generated trait you define the actions to take on transitions

This way the design of the FSM is easy to grasp first hand and documentation and source code are always inline.

## State Machine Features

| Feature | Description | Example |
|---------|-------------|---------|
| Events with custom data | Trigger transitions with typed event parameters | [actions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/actions.rs) [data_types.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/data_types.rs) |
| Actions on transitions | Execute custom code when transitions occur | [actions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/actions.rs) |
| Enter/exit actions | Execute custom code when entering or exiting a state | [enter_exit.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/enter_exit.rs) |
| Composite states | Nested/hierarchical states with automatic enter state resolution | [composite_states.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/composite_states.rs) |
| Submachines | Reference another FSM (its own `.puml` file) from a state, nestable to any depth | [submachine.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/submachine.rs) |
| Substate-to-substate transitions | Transitions between substates across different parent states | [substate_to_substate.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/substate_to_substate.rs) |
| Self-transitions | States that transition to themselves | [transitions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/transitions.rs) |
| Alternative transitions | Multiple transitions from the same state with different events | [transitions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/transitions.rs) |
| Event lists | One transition triggered by any of several comma-separated events | [transitions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/transitions.rs) |
| Guard conditions | Conditional transitions using `[GuardName]` syntax | [guards.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/guards.rs) |
| Internal transitions | Stay in state without triggering exit/enter actions | [internal_transitions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/internal_transitions.rs) |
| Direct transitions | Automatic transitions without events, with optional guards and actions | [direct_transitions.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/direct_transitions.rs) |
| Exit / final states | `--> [*]` ends the FSM (top level) or completes a composite region (substate), with optional guarded completion targets | [exit_states.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/exit_states.rs) [substate_exit.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/substate_exit.rs) [guarded_completion.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/guarded_completion.rs) |
| Deferred events | Events deferred in one state are re-evaluated after transitioning to another state | [deferred_events.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/deferred_events.rs) |
| Transition logging | Optional runtime logging via [log](https://docs.rs/log/latest/log/) crate | [four_seasons.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/four_seasons/main.rs) |
| Async actions | All actions and guards `async`, safe to drop an event's future at any `.await` | [async_actions](https://github.com/TobTheRock/phytofsm/blob/main/tests/async_actions/main.rs) [async_door.rs](https://github.com/TobTheRock/phytofsm/blob/main/examples/async_door.rs) |
| Custom naming templates | Override default naming patterns for generated types | [custom_naming.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/custom_naming.rs) |

### Missing Features

- Pseudo States
  - history states
  - ...
- orthogonal regions

## UML Syntax for FSM Actions & Events

In order to generate a state machine this library requires transitions and actions to be described
according to the [UML specification](https://www.omg.org/spec/UML/2.5.1/PDF).

### Transitions

A transition moves the FSM from one state to another when an event fires:

```puml
StateA --> StateB : EventName
```

- **EventName**: The event that triggers the transition

#### Event Lists

A single transition can be triggered by any of several events by listing them comma-separated:

```puml
StateA --> StateB : EventA, EventB, EventC
```

This desugars to one transition per event — equivalent to writing three separate `StateA --> StateB` lines. Because each event carries its own parameter type (and actions/guards are unique per event), an event list cannot share an action or guard across its events; use it for plain "any of these events transitions here" cases.

#### Transitions with Actions

Transitions can optionally include an action that is executed when the transition occurs:

```puml
StateA --> StateB : EventName / ActionName
```

- **ActionName** (optional): The action method called during the transition, separated by `/`

**Be aware that actions MUST be unique per event**, else a compile time error is raised.
A transition action returns the data of the state it enters (see [State Data](#state-data)), so it can only be
shared by transitions entering the same state.

#### Run-to-Completion (RTC)

Transition actions are atomic. An action cannot trigger another event on the same FSM — Rust's enforces this with its borrow sematincs, the FSM is mutably borrowed during the entire transition.
If you need actions to trigger follow-up events, use an external event loop (see [rtc example](https://github.com/TobTheRock/phytofsm/blob/main/examples/rtc.rs)).

### Guards

Transitions can include a guard condition that must evaluate to `true` for the transition to occur:

```puml
StateA --> StateB : EventName [GuardName] / ActionName
```

- **GuardName** (optional): A boolean method called before the transition. If it returns `false`, the transition is skipped.

When multiple transitions share the same event, guards are evaluated in declaration order and the first matching guard wins:

```puml
StateA --> StateB : Change [IsReady] / GoToB
StateA --> StateC : Change [IsFull] / GoToC
```

**Guards MUST be unique per event** — using the same guard name on multiple transitions for the same event will produce a compile-time error.

The generated actions trait will include guard methods with the signature:

```rust,ignore
fn guard_name(&self, source_data: &Self::SourceData, event: &Self::EventNameParams) -> bool;
```

Like all methods, guards get the [data](#state-data) of their (source) state and its superstates.

### Internal Transitions

Internal transitions execute an action without leaving the current state. Unlike self-transitions, they do **not** trigger exit or enter actions:

```puml
StateA : EventName / ActionName
```

This is equivalent to a transition with no target state. When `EventName` fires while in `StateA`, `ActionName` is called but the state remains unchanged and no exit/enter actions run.

Compare with a **self-transition**, which does trigger exit and re-entry:

```puml
StateA -> StateA : EventName / ActionName
```

Internal transitions also work inside composite states — they will not trigger the parent state's exit/enter actions.

### Direct Transitions

Direct transitions fire automatically without an event. They are evaluated on FSM start and after every event-based transition:

```puml
StateA --> StateB : / ActionName
StateA --> StateC : [GuardName] / ActionName
StateA --> StateD : [GuardName]
```

- **No event name**: The absence of an event name makes this a direct transition
- **GuardName** (optional): A boolean method called to decide if the transition should fire
- **ActionName** (optional): An action executed when the transition fires

When multiple guarded direct transitions exist on a state, they are evaluated in declaration order and the first matching guard wins. If no guard matches, the state remains unchanged.

Direct transition actions and guards have no event parameters:

```rust,ignore
fn action_name(&mut self, source_data: &mut Self::SourceData) -> Self::TargetData;
fn guard_name(&self, source_data: &Self::SourceData) -> bool;
```

### Exit / Final States

A transition to the `[*]` final pseudo-state ends the enclosing region. Its meaning depends on where the source lives:

```puml
' Top level: the whole FSM terminates. state_of(&fsm) returns None afterwards.
Active --> [*] : Shutdown / Goodbye

' Substate: the composite region completes and hands off via the parent's completion transition.
state Working {
    [*] --> Busy
    Idle --> [*] : Finish
}
Working --> Done
```

- **Top-level `--> [*]`**: the FSM reaches its final state. `state_of(&fsm)` returns `None` and further events are `Discarded`. The exit may be event-triggered (`--> [*] : Ev`) or event-less.
- **Substate `--> [*]`**: signals region completion. Instead of terminating, it fires the parent composite's **completion transition** (an unlabeled `Parent --> Target`), tearing down the region and handing off to `Target`.

A composite can offer **guarded completion** targets — the substate exit fans out over every completion branch, and the first matching guard wins. A single unguarded branch acts as the default (`else`): it is tried after all guarded branches, whatever the declaration order:

```puml
state Working {
    [*] --> Busy
    Idle --> [*] : Finish
}
Working --> Recharge : [LowBattery] / Cleanup
Working --> Done : [Ok]
Working --> Standby
```

### Submachines

A state can reference an entire FSM defined in a separate `.puml` file, using the UML submachine syntax `state Name : MachineName`:

```puml
state Active : Worker
```

Entering `Active` enters the `Worker` machine at its initial state; leaving `Active` tears it down. Submachines nest to any depth — a referenced machine may itself reference another.

The referenced files are passed to the macro via the `sub_fsms` option:

```rust,ignore
generate_fsm!(
    file_path = "submachine.puml",
    sub_fsms = ["worker.puml", "task.puml"],
);
```

Submachine events and actions flow through the same generated actions trait as the top-level machine, so you implement them all in one place. See [submachine.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/submachine.rs) for a two-level example.

### Deferred Events

Events can be deferred in a state using the `/defer` syntax. A deferred event is stored and re-evaluated whenever the FSM transitions to a new state:

```puml
StateA : EventName /defer
```

When `EventName` occurs while in `StateA`, instead of being discarded it is placed in a deferred event queue. After any subsequent state transition, all deferred events are re-evaluated in the new state:

- If the new state also defers the event, it stays in the queue (re-deferred)
- If the new state handles the event, a transition fires
- If the new state neither defers nor handles the event, it is silently discarded

```puml
StateA : GoToA /defer
StateA -> StateB : GoToB
StateB -> StateA : GoToA
```

In this example, sending `GoToA` while in `StateA` defers it. Sending `GoToB` transitions to `StateB`, where the deferred `GoToA` fires and transitions back to `StateA`.

The event method returns `Deferred` for a deferred event. Its later outcome is not reported.

**Note on event parameter lifetimes:** Deferred events are stored in an internal queue until they can be processed, which means event parameters must live long enough to outlast the deferral. If your event parameter types contain references (e.g. `&str`, `&[u8]`), the borrowed data must remain valid until the deferred event is eventually consumed or discarded. In practice, prefer owned types (e.g. `String`, `Vec<u8>`) for event parameters when deferral is involved.

### Enter/Exit Actions

States can define enter and exit actions using the UML state description syntax:

```puml
State MyState : entry / EnterActionName
State MyState : exit / ExitActionName
```

- **`entry /`** prefix denotes an **enter action** - called when entering the state
- **`exit /`** prefix denotes an **exit action** - called when leaving the state

Enter and exit actions can also be defined within composite states:

```puml
state Parent {
  Parent: entry / EnterParent
  Parent: exit / ExitParent

  state Child : entry / EnterChild
  state Child : exit / ExitChild

  [*] --> Child
}
```

**Execution order:**

Following the [UML specification](https://www.omg.org/spec/UML/2.5.1/PDF), exit actions are always executed before enter actions during a transition:

1. **Exit** the source state (and its parents, from innermost to outermost)
2. **Enter** the target state (and its parents, from outermost to innermost)

Furthermore:

- Transitions between substates of the same parent do not trigger the parent's enter/exit actions
- Internal transitions (no target) do not trigger any exit/enter actions
- Self-transitions trigger both exit and enter actions (exit first, then enter)

## Async Actions

With `async_actions = true` every method of the actions trait is an `async fn`, and so are `start`,
`start_default` and the event methods:

```rust,ignore
generate_fsm!(file_path = "door.puml", async_actions = true);

impl door::IDoorActions for Door {
    async fn swing_open(&mut self, _: &mut (), _: ()) { self.motor.open().await }
    async fn is_unlocked(&self, _: &(), _: &()) -> bool { self.lock.is_open().await }
    // ...
}

let mut fsm = door::start_default(door).await;
let outcome = fsm.push(()).await; // Handled, Deferred or Discarded
```

- No executor is required; use any. The futures are `Send` if the actions and their data are.
- Dropping an event's future, e.g. on a timeout, is safe at any `.await`. A transition commits its
  target state in one synchronous step, so the machine is left in either the source or the target
  state. Only the exit or entry actions not yet run are skipped. A direct transition left pending
  runs at the next event.
- The generated trait allows the `async_fn_in_trait` lint: generic code can't require `Send`
  futures from it.

See the [async door example](https://github.com/TobTheRock/phytofsm/blob/main/examples/async_door.rs).

## State Data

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
error:

```rust,ignore
impl IClientData for ClientActions {
    client::data_types! {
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
client::state_of(&fsm)                  // Option<&ClientStates<_>>, the active states with their data
client::state_of(&fsm).map(|s| s.id())  // Option<ClientState>, the id of the innermost active state
client::context(&fsm)       // &Stats
```

`ClientStates` lists the top level states. Each variant holds the state's struct, named like the state's id: its
`data` and, for a composite, its active `substate` (the enum of its substates, `Option` of it if it has no initial
substate), e.g.
`ClientStates::Reconnecting(Reconnecting { data, substate: ReconnectingStates::Backoff(backoff) })`.

See the [state_data example](https://github.com/TobTheRock/phytofsm/blob/main/examples/state_data.rs) for a
complete reconnecting client.

## Generated Code

When you use `generate_fsm!("path/to/diagram.puml")`, the macro generates various traits, enums, and structs based on your PlantUML diagram name and elements. Here's how they are named:

### Core Generated Types

For a PlantUML diagram whose name is given by:

```text
@startuml DiagramName
...
@enduml
```

The following is generated:

| Generated Item | Naming Pattern | Description |
|---------------|----------------|-------------|
| **FSM Struct** | `{DiagramName}` | Main state machine struct (UpperCamelCase) |
| **Event Parameters Trait** | `I{DiagramName}EventParams` | Trait defining event parameter types |
| **Data Trait** | `I{DiagramName}Data` | Shared `Context` and one data type per state |
| **Actions Trait** | `I{DiagramName}Actions` | Trait defining action methods, requires the other two traits and `AsRef<Context>` |
| **State ID Enum** | `{DiagramName}State` | Id of the innermost active state, returned by `{DiagramName}States::id()` |
| **Event Outcome Enum** | `{DiagramName}EventOutcome` | Returned by every event method: `Handled`, `Deferred` or `Discarded` |
| **States Enum** | `{DiagramName}States` | Active states with their data, returned by `state_of(&fsm)` |
| **Substates Enum** | `{QualifiedState}States` | Substates of a composite state with their data |
| **State Struct** | `{QualifiedState}` | A state's `data` and, for composites, its active `substate` |
| **Module** | `{diagram_name}` | Generated module name (snake_case) |

The module also contains the free functions `start`, `start_default`, `state_of` and `context`, and the
macros `data_types!` and `event_params!` (see [State Data](#state-data)).

### Events and Actions

From the elements given by the custom syntax the following is derived:

| PlantUML Element | Generated Item | Naming Pattern |
|-----------------|----------------|----------------|
| **Event** | Method name of the FSM Struct, returning the Event Outcome Enum | snake_case of event name |
| **Event** | Parameter type | `{EventName}Params` |
| **Action** (Transition/Enter/Exit) | Method name of the Actions Trait | snake_case of action name |
| **State** | Data type | `{QualifiedState}Data`, e.g. `SummerScorchingData` for `Summer::Scorching` |
| **State** | Variant of the (sub)states enum | UpperCamelCase of the state name |
| **State** | State name | Preserved as written in PlantUML |

### Custom Naming Templates

The default naming patterns for the publicly exposed generated types can be customized by providing a naming template file via the `naming` option.
The template file uses `{name}` (UpperCamelCase) as placeholder. The `module` value is automatically converted to snake_case.
See the [default template](src/codegen/default_naming.tmpl) for the format and [custom_naming](tests/custom_naming.rs) for a usage example.

Note: Event, action, and state element names are not affected by the naming template — they always use the names as written in the PlantUML diagram.

## Debugging the Proc Macro

To see debug output from the proc macro at compile time on stderr (e.g. parsed diagrams, FSM builder steps), set the `PHYTO_DEBUG` environment variable:

```sh
PHYTO_DEBUG=1 cargo build
```

## Example

### 1. Create a PlantUML state diagram

```puml
@startuml PlantFsm

state Winter {
  Winter: entry / WinterIsComing

  state Freezing
  state Mild

  [*] --> Freezing
  Freezing -> Mild: TemperatureRises
  Mild -> Freezing: TemperatureDrops
}

state Spring {
  state Chilly
  state Warm
  [*] --> Chilly
  Chilly -> Warm: TemperatureRises
  Warm -> Chilly: TemperatureDrops
}

state Summer {
  state Balmy
  state Scorching: entry / StartHeatWave
  state Scorching: exit / EndHeatWave
  state Scorching: TemperatureRises / SpontaneousCombustion

  [*] --> Balmy
  Balmy -> Scorching: TemperatureRises
  Scorching -> Balmy: TemperatureDrops
}

[*] --> Winter
Winter --> Spring : TimeAdvances [EnoughTimePassed]
Spring --> Summer : TimeAdvances [EnoughTimePassed] / StartBlooming
Summer --> Autumn : TimeAdvances [EnoughTimePassed] / RipenFruit
Autumn --> Winter : TimeAdvances [EnoughTimePassed] / DropPetals

@enduml
```

### 2. Generate the state machine

```rust,ignore
use phyto_fsm::generate_fsm;

// Generate FSM from PlantUML file
generate_fsm!(
    file_path = "path/to/your/diagram.puml",
    log_level = "debug"  // Optional: enables transition logging
);
```

### 3. Implement your actions

```rust,ignore
use plant_fsm::{IPlantFsmActions, IPlantFsmData, IPlantFsmEventParams, NoEventData};

type Time = std::time::SystemTime;

#[derive(Default)]
struct PlantActions {
    heat_waves: u32, // shared context
}

impl IPlantFsmEventParams for PlantActions {
    // the other events carry `NoEventData`
    plant_fsm::event_params! { type TimeAdvancesParams = Time; }
}

impl IPlantFsmData for PlantActions {
    // the other states have no data: `()`
    plant_fsm::data_types! {
        type Context = u32;
        type SummerData = Time; // when the summer started
        type SummerScorchingData = u32; // combustions during this heat wave
    }
}

impl AsRef<u32> for PlantActions {
    fn as_ref(&self) -> &u32 {
        &self.heat_waves
    }
}

impl IPlantFsmActions for PlantActions {
    // Transition actions get the source state's data and return the target state's data
    fn start_blooming(&mut self, _spring: &mut (), time: Time) -> Time {
        println!("Started blooming at {:?}", time);
        time
    }

    fn ripen_fruit(&mut self, summer_start: &mut Time, _: Time) {
        println!("Fruit is ripening, summer started at {:?}", summer_start);
    }

    fn drop_petals(&mut self, _autumn: &mut (), _: Time) {
        println!("Dropping petals");
    }

    // Internal transition action (no exit/enter triggered)
    fn spontaneous_combustion(&mut self, _summer: &mut Time, combustions: &mut u32, _: NoEventData) {
        *combustions += 1;
        println!("Too hot! Spontaneous combustion #{combustions}!");
    }

    // Enter actions
    fn winter_is_coming(&mut self, _winter: &mut ()) {
        println!("Brace yourselves, winter is coming!");
    }

    fn start_heat_wave(&mut self, _summer: &mut Time, _combustions: &mut u32) {
        self.heat_waves += 1;
        println!("Heat wave starting!");
    }

    // Exit actions
    fn end_heat_wave(&mut self, _summer: &mut Time, combustions: &mut u32) {
        println!("Heat wave ending after {combustions} combustions, cooling down...");
    }

    // Guards: shared by all seasons, so they get no state data
    fn enough_time_passed(&self, _: &Time) -> bool {
        true // your logic here
    }
}
```

### 4. Use your state machine

```rust,ignore
fn main() {
    let actions = PlantActions::default();
    // Creating the FSM triggers winter_is_coming() enter action, Winter's data is `()`
    let mut fsm = plant_fsm::start_default(actions);

    // Transition within Winter: Freezing -> Mild
    fsm.temperature_rises(());

    // Transition to next season: Winter -> Spring (enters Spring::Chilly)
    fsm.time_advances(std::time::SystemTime::now());

    // Transition to Summer, then enter Scorching (triggers start_heat_wave)
    fsm.time_advances(std::time::SystemTime::now());
    fsm.temperature_rises(());

    // Leave Scorching (triggers end_heat_wave), go to Balmy
    fsm.temperature_drops(());

    // Read state and shared context from outside
    assert_eq!(plant_fsm::state_of(&fsm).map(|s| s.id()), Some(plant_fsm::PlantFsmState::SummerBalmy));
    assert_eq!(plant_fsm::context(&fsm), &1);
}
```
