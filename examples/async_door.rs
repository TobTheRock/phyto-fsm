//! # Async actions: a door with a lock and a timer
//!
//! With `async_actions = true` every method of the actions trait is `async`, and so are `start`
//! and the event methods. The diagram is
//! [`src/test/async_actions/async_actions.puml`](../src/test/async_actions/async_actions.puml).
//!
//! - Await the event methods in any executor. Their futures are `Send` if your actions and data
//!   are.
//! - Dropping an event's future (e.g. on a timeout) is safe: the machine stays in the source or the
//!   target state, whatever `.await` it stopped at. A direct transition left pending runs at the
//!   next event.
//! - Each event method returns whether the event was `Handled`, `Deferred` or `Discarded`.

use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/async_actions/async_actions.puml",
    async_actions = true
);

use door::{DoorEventOutcome, IDoorActions, IDoorData, IDoorEventParams};

struct Door {
    locked: bool,
}

impl IDoorEventParams for Door {
    door::event_params! {}
}

impl IDoorData for Door {
    door::data_types! {}
}

impl AsRef<()> for Door {
    fn as_ref(&self) -> &() {
        &()
    }
}

// An async I/O call would go where the prints are, e.g. driving a motor
impl IDoorActions for Door {
    async fn engage_lock(&mut self, _: &mut (), _: ()) {
        println!("locking");
        self.locked = true;
    }
    async fn swing_open(&mut self, _: &mut (), _: ()) {
        println!("swinging open");
    }
    async fn start_timer(&mut self, _: &mut ()) {
        println!("timer started");
    }
    async fn stop_timer(&mut self, _: &mut ()) {
        println!("timer stopped");
    }
    async fn is_unlocked(&self, _: &(), _: &()) -> bool {
        !self.locked
    }
    async fn has_stopped(&self, _: &(), _: &()) -> bool {
        true
    }
}

async fn run() {
    let mut fsm = door::start_default(Door { locked: false }).await;

    assert_eq!(fsm.push(()).await, DoorEventOutcome::Handled);
    // Locking an open door waits until it is closed
    assert_eq!(fsm.lock(()).await, DoorEventOutcome::Deferred);
    assert_eq!(fsm.pull(()).await, DoorEventOutcome::Handled);
    // Locked by the deferred event
    assert_eq!(fsm.push(()).await, DoorEventOutcome::Discarded);
}

fn main() {
    block_on(run());
}

// Use the executor of your choice (tokio, smol, ...); this one keeps the example dependency free.
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}
