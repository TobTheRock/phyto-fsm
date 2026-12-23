# Diagram Syntax

In order to generate a state machine this library requires transitions and actions to be described
according to the [UML specification](https://www.omg.org/spec/UML/2.5.1/PDF).

## Transitions

A transition moves the FSM from one state to another when an event fires:

```puml
StateA --> StateB : EventName
```

- **EventName**: The event that triggers the transition

### Event Lists

A single transition can be triggered by any of several events by listing them comma-separated:

```puml
StateA --> StateB : EventA, EventB, EventC
```

This desugars to one transition per event — equivalent to writing three separate `StateA --> StateB` lines. Because each event carries its own parameter type (and actions/guards are unique per event), an event list cannot share an action or guard across its events; use it for plain "any of these events transitions here" cases.

### Transitions with Actions

Transitions can optionally include an action that is executed when the transition occurs:

```puml
StateA --> StateB : EventName / ActionName
```

- **ActionName** (optional): The action method called during the transition, separated by `/`

**Be aware that actions MUST be unique per event**, else a compile time error is raised.
A transition action returns the data of the state it enters (see [State Data](state-data.md)), so it can only be
shared by transitions entering the same state.

### Run-to-Completion (RTC)

Transition actions are atomic. An action cannot trigger another event on the same FSM — Rust's enforces this with its borrow sematincs, the FSM is mutably borrowed during the entire transition.
If you need actions to trigger follow-up events, use an external event loop (see [rtc example](https://github.com/TobTheRock/phytofsm/blob/main/examples/rtc.rs)).

## Guards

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

Like all methods, guards get the [data](state-data.md) of their (source) state and its superstates.

## Internal Transitions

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

## Direct Transitions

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

## Exit / Final States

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

- **Top-level `--> [*]`**: the FSM reaches its final state. `state_of(&fsm)` returns `None` and further events are `Discarded`. Only such a diagram has `state_of` return an `Option`, the others return the active states directly. The exit may be event-triggered (`--> [*] : Ev`) or event-less.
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

## Submachines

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

## Deferred Events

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

## Enter/Exit Actions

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
