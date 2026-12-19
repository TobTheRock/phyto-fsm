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

## Documentation

- [Diagram syntax](https://github.com/TobTheRock/phytofsm/blob/main/docs/syntax.md): transitions, guards, internal and direct transitions, final states,
  submachines, deferred events, enter/exit actions
- [State data](https://github.com/TobTheRock/phytofsm/blob/main/docs/state-data.md): typed data per state and the shared context
- [Async actions](https://github.com/TobTheRock/phytofsm/blob/main/docs/async.md): `async_actions = true`
- [Generated code](https://github.com/TobTheRock/phytofsm/blob/main/docs/generated-code.md): generated types and their names, custom naming templates,
  debugging the macro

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
