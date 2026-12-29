# Generated Code

When you use `generate_fsm!("path/to/diagram.puml")`, the macro generates various traits, enums, and structs based on your PlantUML diagram name and elements. Here's how they are named:

## Core Generated Types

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

The module also contains the free functions `start`, `start_default`, `resume`, `state_of` and `context`, and the
macros `data_types!` and `event_params!` (see [State Data](state-data.md)).

## Events and Actions

From the elements given by the custom syntax the following is derived:

| PlantUML Element | Generated Item | Naming Pattern |
|-----------------|----------------|----------------|
| **Event** | Method name of the FSM Struct, returning the Event Outcome Enum | snake_case of event name |
| **Event** | Parameter type | `{EventName}Params` |
| **Action** (Transition/Enter/Exit) | Method name of the Actions Trait | snake_case of action name |
| **State** | Data type | `{QualifiedState}Data`, e.g. `SummerScorchingData` for `Summer::Scorching` |
| **State** | Variant of the (sub)states enum | UpperCamelCase of the state name |
| **State** | State name | Preserved as written in PlantUML |

## Module Visibility

The generated module is private to the module that calls `generate_fsm!`. The `vis` option makes it visible
further, with any Rust visibility written as a string:

```rust,ignore
generate_fsm!(file_path = "lifecycle.puml", vis = "pub(crate)");
```

The macros `data_types!` and `event_params!` stay usable only in the crate that calls `generate_fsm!`.

## Custom Naming Templates

The default naming patterns for the publicly exposed generated types can be customized by providing a naming template file via the `naming` option.
The template file uses `{name}` (UpperCamelCase) as placeholder. The `module` value is automatically converted to snake_case.
See the [default template](../src/codegen/default_naming.tmpl) for the format and [custom_naming](../tests/custom_naming.rs) for a usage example.

Note: Event, action, and state element names are not affected by the naming template — they always use the names as written in the PlantUML diagram.

## Debugging the Proc Macro

To see debug output from the proc macro at compile time on stderr (e.g. parsed diagrams, FSM builder steps), set the `PHYTO_DEBUG` environment variable:

```sh
PHYTO_DEBUG=1 cargo build
```
