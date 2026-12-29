# Async Actions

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
- The hooks (`on_transition`, `on_discarded`, `on_end`) stay synchronous. If an event's future is
  dropped after the commit, before the entry actions finished, its `on_transition` call is skipped.
- The generated trait allows the `async_fn_in_trait` lint: generic code can't require `Send`
  futures from it.

See the [async door example](https://github.com/TobTheRock/phytofsm/blob/main/examples/async_door.rs).
