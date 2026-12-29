//! Async actions: `generate_fsm!(..., async_actions = true)`, checked against its reference.
mod reference;

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};

use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/async_actions/async_actions.puml",
    log_level = "debug",
    async_actions = true
);

use door::{
    Door, DoorEvent, DoorEventOutcome, DoorState, DoorStates, IDoorActions, IDoorData, Open,
};

// Drives a future on the current thread. Busy polls, which is fine for tests.
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}

// Suspends once, so every action is a point where a future can be dropped
async fn yield_now() {
    let mut yielded = false;
    std::future::poll_fn(|_| {
        if yielded {
            Poll::Ready(())
        } else {
            yielded = true;
            Poll::Pending
        }
    })
    .await
}

// What a recorder recorded, readable via `door::context`
#[derive(Default)]
struct Log {
    calls: Vec<&'static str>,
    hooks: Vec<String>,
}

// Records the actions it runs and the hook calls; guards return the configured values
#[derive(Default)]
struct Recorder {
    log: Log,
    unlocked: bool,
    stopped: Arc<AtomicBool>,
}

impl door::IDoorEventParams for Recorder {
    door::event_params! {}
}

impl IDoorData for Recorder {
    door::data_types! {
        type Context = Log;
        type OpenData = u32; // number of timer starts
    }
}

impl AsRef<Log> for Recorder {
    fn as_ref(&self) -> &Log {
        &self.log
    }
}

impl IDoorActions for Recorder {
    async fn engage_lock(&mut self, _: &mut (), _: ()) {
        yield_now().await;
        self.log.calls.push("engage_lock");
    }
    async fn swing_open(&mut self, _: &mut (), _: ()) -> u32 {
        yield_now().await;
        self.log.calls.push("swing_open");
        0
    }
    async fn start_timer(&mut self, started: &mut u32) {
        yield_now().await;
        *started += 1;
        self.log.calls.push("start_timer");
    }
    async fn stop_timer(&mut self, _: &mut u32) {
        yield_now().await;
        self.log.calls.push("stop_timer");
    }
    async fn is_unlocked(&self, _: &(), _: &()) -> bool {
        yield_now().await;
        self.unlocked
    }
    async fn has_stopped(&self, _: &u32, _: &()) -> bool {
        yield_now().await;
        self.stopped.load(Ordering::Relaxed)
    }
    fn on_transition(&mut self, from: DoorState, to: DoorState, event: Option<DoorEvent>) {
        let event = event.map_or("direct".to_string(), |event| event.to_string());
        self.log.hooks.push(format!("{from} -[{event}]-> {to}"));
    }
    fn on_discarded(&mut self, state: DoorState, event: DoorEvent) {
        self.log.hooks.push(format!("{state}: {event} discarded"));
    }
}

fn started(unlocked: bool, stopped: bool) -> Door<Recorder> {
    started_with(unlocked, Arc::new(AtomicBool::new(stopped)))
}

// `stopped` stays changeable from outside
fn started_with(unlocked: bool, stopped: Arc<AtomicBool>) -> Door<Recorder> {
    let recorder = Recorder {
        unlocked,
        stopped,
        ..Default::default()
    };
    block_on(door::start_default(recorder))
}

fn id(fsm: &Door<Recorder>) -> DoorState {
    door::state_of(fsm).id()
}

fn calls(fsm: &Door<Recorder>) -> &[&'static str] {
    &door::context(fsm).calls
}

fn hooks(fsm: &Door<Recorder>) -> &[String] {
    &door::context(fsm).hooks
}

#[test]
fn push_opens_when_unlocked() {
    let mut fsm = started(true, false);

    assert_eq!(block_on(fsm.push(())), DoorEventOutcome::Handled);

    assert_eq!(id(&fsm), DoorState::OpenSwinging);
    assert_eq!(calls(&fsm), ["swing_open", "start_timer"]);
}

#[test]
fn push_is_discarded_when_locked() {
    let mut fsm = started(false, false);

    assert_eq!(block_on(fsm.push(())), DoorEventOutcome::Discarded);

    assert_eq!(id(&fsm), DoorState::Closed);
}

#[test]
fn internal_transition_is_handled() {
    let mut fsm = started(true, false);

    assert_eq!(block_on(fsm.lock(())), DoorEventOutcome::Handled);

    assert_eq!(id(&fsm), DoorState::Closed);
    assert_eq!(calls(&fsm), ["engage_lock"]);
}

#[test]
fn deferred_event_is_handled_after_leaving_the_deferring_state() {
    let mut fsm = started(true, false);
    block_on(fsm.push(()));

    assert_eq!(block_on(fsm.lock(())), DoorEventOutcome::Deferred);
    assert_eq!(block_on(fsm.pull(())), DoorEventOutcome::Handled);

    assert_eq!(id(&fsm), DoorState::Closed);
    assert_eq!(
        calls(&fsm),
        ["swing_open", "start_timer", "stop_timer", "engage_lock"]
    );
}

#[test]
fn direct_transition_follows_the_event() {
    let mut fsm = started(true, true);

    block_on(fsm.push(()));

    assert!(matches!(
        door::state_of(&fsm),
        DoorStates::Open(Open { data: 1, .. })
    ));
    assert_eq!(id(&fsm), DoorState::OpenResting);
}

// Polls `push` `polls` times, then drops it
fn push_dropped_after(fsm: &mut Door<Recorder>, polls: usize) {
    let mut future = std::pin::pin!(fsm.push(()));
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..polls {
        if future.as_mut().poll(&mut cx).is_ready() {
            break;
        }
    }
}

#[test]
fn dropped_event_future_leaves_source_or_target_state() {
    // guard, swing_open, start_timer: each suspends once
    for polls in 0..=4 {
        let mut fsm = started(true, false);
        push_dropped_after(&mut fsm, polls);
        let expected = if calls(&fsm).contains(&"swing_open") {
            DoorState::OpenSwinging
        } else {
            DoorState::Closed
        };
        assert_eq!(id(&fsm), expected, "dropped after {polls} polls");
    }
}

#[test]
fn machine_is_usable_after_a_dropped_event_future() {
    let mut fsm = started(true, false);
    // dropped after the commit, before `start_timer` finished
    push_dropped_after(&mut fsm, 3);
    assert_eq!(id(&fsm), DoorState::OpenSwinging);

    assert_eq!(block_on(fsm.pull(())), DoorEventOutcome::Handled);
    assert_eq!(id(&fsm), DoorState::Closed);
}

#[test]
fn direct_transition_runs_on_the_next_event_after_a_dropped_future() {
    let stopped = Arc::new(AtomicBool::new(false));
    let mut fsm = started_with(true, stopped.clone());
    // dropped after the commit, the completion of Open::Swinging is still owed
    push_dropped_after(&mut fsm, 3);
    stopped.store(true, Ordering::Relaxed);

    // Discarded in Open::Swinging, but the owed direct transition is taken first
    block_on(fsm.push(()));

    assert_eq!(id(&fsm), DoorState::OpenResting);
}

#[test]
fn hooks_are_called_from_the_async_event_loop() {
    let stopped = Arc::new(AtomicBool::new(false));
    let mut fsm = started_with(false, stopped.clone());
    block_on(fsm.lock(()));
    block_on(fsm.push(()));
    block_on(fsm.pull(()));
    // Locked, so the push is discarded, and a closed door has no pull
    assert_eq!(
        hooks(&fsm),
        [
            "Closed -[Lock]-> Closed",
            "Closed: Push discarded",
            "Closed: Pull discarded"
        ]
    );

    stopped.store(true, Ordering::Relaxed);
    let mut fsm = started_with(true, stopped);
    block_on(fsm.push(()));

    assert_eq!(
        hooks(&fsm),
        [
            "Closed -[Push]-> Open::Swinging",
            "Open::Swinging -[direct]-> Open::Resting",
        ]
    );
}

#[test]
fn transition_hook_is_skipped_when_the_future_is_dropped_after_the_commit() {
    let mut fsm = started(true, false);
    // dropped in `start_timer`, after the commit
    push_dropped_after(&mut fsm, 3);

    assert_eq!(id(&fsm), DoorState::OpenSwinging);
    assert!(hooks(&fsm).is_empty());
}

#[test]
fn future_is_send_for_send_actions() {
    fn assert_send<T: Send>(_: &T) {}
    let mut fsm = started(true, false);
    let future = fsm.push(());
    assert_send(&future);
}
