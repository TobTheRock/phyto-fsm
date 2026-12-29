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
| Persistence | Resume a machine in saved states, serde derives with `serde = true` | [resume.rs](https://github.com/TobTheRock/phytofsm/blob/main/tests/resume.rs) [persistent_garden.rs](https://github.com/TobTheRock/phytofsm/blob/main/examples/persistent_garden.rs) |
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
- [Generated code](https://github.com/TobTheRock/phytofsm/blob/main/docs/generated-code.md): generated types and their names, module visibility (`vis`),
  custom naming templates, debugging the macro

## Example

A plant that germinates once it gets enough water. Draw the diagram:

```puml
@startuml Plant

[*] --> Seed
Seed --> Growing : Water [IsEnough] / Germinate
Growing : entry / Sprout
Growing --> Wilting : Drought
Wilting --> Growing : Water

@enduml
```

Generate the state machine and implement the actions it asks for:

```rust,ignore
use phyto_fsm::generate_fsm;

generate_fsm!(file_path = "test/readme_tmp/plant.puml");

use plant::{IPlantActions, IPlantData, IPlantEventParams, PlantEventOutcome, PlantState};

#[derive(Default)]
struct Gardener {
    sprouts: u32, // shared context, readable via plant::context
}

impl IPlantEventParams for Gardener {
    plant::event_params! { type WaterParams = u32; } // millilitres, Drought carries no data
}

impl IPlantData for Gardener {
    plant::data_types! { type Context = u32; } // no state has data
}

impl AsRef<u32> for Gardener {
    fn as_ref(&self) -> &u32 {
        &self.sprouts
    }
}

impl IPlantActions for Gardener {
    fn is_enough(&self, _seed: &(), ml: &u32) -> bool {
        *ml >= 100
    }
    fn germinate(&mut self, _seed: &mut (), ml: u32) {
        println!("germinating with {ml} ml");
    }
    fn sprout(&mut self, _growing: &mut ()) {
        self.sprouts += 1;
    }
}

fn main() {
    let mut fsm = plant::start_default(Gardener::default());

    assert_eq!(fsm.water(50), PlantEventOutcome::Discarded); // the guard says no
    assert_eq!(fsm.water(200), PlantEventOutcome::Handled); // germinates, then sprouts
    assert_eq!(plant::state_of(&fsm).id(), PlantState::Growing);

    fsm.drought(());
    fsm.water(10); // Wilting -> Growing needs no guard, sprouts again
    assert_eq!(plant::context(&fsm), &2);
}
```

More complete programs are in [examples](https://github.com/TobTheRock/phytofsm/tree/main/examples).
