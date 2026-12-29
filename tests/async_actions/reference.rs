//! Reference for the code generated from `async_actions.puml` with `async_actions = true`.
//!
//! Shows only what differs from the sync reference (`tests/four_seasons/reference.rs`):
//! - every method of the actions trait is `async`, and so are `start` and the event methods
//! - transitions work on the state in place, with one synchronous commit point, so dropping an event
//!   future at any `.await` leaves the machine in a valid state
//! - event methods return a `DoorEventOutcome`
use log::debug;

/// Associates each FSM event with a user-supplied parameter type
pub trait IDoorEventParams {
    /// Parameter type carried by the `Lock` event
    type LockParams;
    /// Parameter type carried by the `Push` event
    type PushParams;
    /// Parameter type carried by the `Pull` event
    type PullParams;
}

/// Data types of `Door`, without any behaviour. See the sync reference for the full documentation.
pub trait IDoorData {
    /// Shared by all states, readable from outside via [`context`]
    type Context;
    /// Data of `Closed`
    type ClosedData: Default;
    /// Data of `Open`
    type OpenData;
    /// Data of `Open::Swinging`
    type OpenSwingingData: Default;
    /// Data of `Open::Resting`
    type OpenRestingData: Default;
}

/// Implement this trait to provide the behavior for `Door`. Every method is `async`; see the sync
/// reference for the kinds of methods and the data they get.
#[allow(async_fn_in_trait)]
pub trait IDoorActions: IDoorEventParams + IDoorData + AsRef<<Self as IDoorData>::Context> {
    /// Internal transition triggered by the `Lock` event in `Closed`
    async fn engage_lock(&mut self, closed_data: &mut Self::ClosedData, params: Self::LockParams);
    /// Action triggered by the `Push` event, entering `Open`
    async fn swing_open(
        &mut self,
        closed_data: &mut Self::ClosedData,
        params: Self::PushParams,
    ) -> Self::OpenData;
    /// Enter action of `Open`
    async fn start_timer(&mut self, open_data: &mut Self::OpenData);
    /// Exit action of `Open`
    async fn stop_timer(&mut self, open_data: &mut Self::OpenData);
    /// Guard of the `Push` transition from `Closed`
    async fn is_unlocked(&self, closed_data: &Self::ClosedData, event: &Self::PushParams) -> bool;
    /// Guard of the direct transition from `Open::Swinging`
    async fn has_stopped(
        &self,
        open_data: &Self::OpenData,
        open_swinging_data: &Self::OpenSwingingData,
    ) -> bool;

    /// Hook called after each transition, once its actions ran. `from` and `to` are the innermost
    /// active states, equal for an internal transition. `event` is `None` for a direct transition.
    /// Does nothing by default.
    ///
    /// Synchronous, unlike the actions. If an event's future is dropped before the actions
    /// finished, the call is skipped.
    #[allow(unused_variables)]
    fn on_transition(&mut self, from: DoorState, to: DoorState, event: Option<DoorEvent>) {}
    /// Hook called for each discarded event: no transition for it in the active state, or every
    /// guard was false. `state` is the innermost active state. Does nothing by default.
    #[allow(unused_variables)]
    fn on_discarded(&mut self, state: DoorState, event: DoorEvent) {}
}

/// What happened to an event
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorEventOutcome {
    /// A transition (external or internal) ran for it
    Handled,
    /// It was queued, and is processed after the next state change
    Deferred,
    /// Nothing handled it: no transition for it in the active state, every guard was false, or the
    /// machine has ended
    Discarded,
}

pub type NoEventData = ();

/// Id of the innermost active state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DoorState {
    Closed,
    OpenSwinging,
    OpenResting,
}

impl std::fmt::Display for DoorState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            DoorState::Closed => "Closed",
            DoorState::OpenSwinging => "Open::Swinging",
            DoorState::OpenResting => "Open::Resting",
        };
        write!(f, "{}", name)
    }
}

/// Id of an event, without its parameters
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DoorEvent {
    Lock,
    Push,
    Pull,
}

impl std::fmt::Display for DoorEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            DoorEvent::Lock => "Lock",
            DoorEvent::Push => "Push",
            DoorEvent::Pull => "Pull",
        };
        write!(f, "{}", name)
    }
}

// ======================= States =======================

/// The active top level state, with its data
pub enum DoorStates<D: IDoorData> {
    Closed(Closed<D>),
    Open(Open<D>),
}

pub struct Closed<D: IDoorData> {
    pub data: D::ClosedData,
}

pub struct Open<D: IDoorData> {
    pub data: D::OpenData,
    pub substate: OpenStates<D>,
}

/// The active substate of `Open`, with its data
pub enum OpenStates<D: IDoorData> {
    Swinging(OpenSwinging<D>),
    Resting(OpenResting<D>),
}

pub struct OpenSwinging<D: IDoorData> {
    pub data: D::OpenSwingingData,
}

pub struct OpenResting<D: IDoorData> {
    pub data: D::OpenRestingData,
}

impl<D: IDoorData> DoorStates<D> {
    /// Id of the innermost active state
    pub fn id(&self) -> DoorState {
        match self {
            Self::Closed(_) => DoorState::Closed,
            Self::Open(Open {
                substate: OpenStates::Swinging(_),
                ..
            }) => DoorState::OpenSwinging,
            Self::Open(Open {
                substate: OpenStates::Resting(_),
                ..
            }) => DoorState::OpenResting,
        }
    }
}

// Every state builds, enters and exits itself, in place:
// - `new` builds the state with its data and its initial substates (with `Default` data). It is
//   synchronous, so a transition can switch to the target in one step: the commit.
// - `enter` runs the entry action, then enters the active substate (outermost first)
// - `exit` exits the active substate, then runs the exit action (innermost first)
// `enter` and `exit` only borrow the state, so a dropped future leaves it where it is. The states
// enums dispatch to the active state.
#[allow(unused_variables, dead_code)]
impl<A: IDoorActions> DoorStates<A> {
    async fn enter(&mut self, actions: &mut A) {
        match self {
            Self::Closed(state) => state.enter(actions).await,
            Self::Open(state) => state.enter(actions).await,
        }
    }

    async fn exit(&mut self, actions: &mut A) {
        match self {
            Self::Closed(state) => state.exit(actions).await,
            Self::Open(state) => state.exit(actions).await,
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IDoorActions> Closed<A> {
    fn new(data: A::ClosedData) -> Self {
        Self { data }
    }

    async fn enter(&mut self, actions: &mut A) {}

    async fn exit(&mut self, actions: &mut A) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IDoorActions> Open<A> {
    fn new(data: A::OpenData) -> Self {
        Self {
            data,
            substate: OpenStates::Swinging(OpenSwinging::new(Default::default())),
        }
    }

    async fn enter(&mut self, actions: &mut A) {
        actions.start_timer(&mut self.data).await;
        self.substate.enter(actions, &mut self.data).await;
    }

    async fn exit(&mut self, actions: &mut A) {
        self.substate.exit(actions, &mut self.data).await;
        actions.stop_timer(&mut self.data).await;
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IDoorActions> OpenStates<A> {
    async fn enter(&mut self, actions: &mut A, open_data: &mut A::OpenData) {
        match self {
            Self::Swinging(state) => state.enter(actions, open_data).await,
            Self::Resting(state) => state.enter(actions, open_data).await,
        }
    }

    async fn exit(&mut self, actions: &mut A, open_data: &mut A::OpenData) {
        match self {
            Self::Swinging(state) => state.exit(actions, open_data).await,
            Self::Resting(state) => state.exit(actions, open_data).await,
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IDoorActions> OpenSwinging<A> {
    fn new(data: A::OpenSwingingData) -> Self {
        Self { data }
    }

    async fn enter(&mut self, actions: &mut A, open_data: &mut A::OpenData) {}

    async fn exit(&mut self, actions: &mut A, open_data: &mut A::OpenData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IDoorActions> OpenResting<A> {
    fn new(data: A::OpenRestingData) -> Self {
        Self { data }
    }

    async fn enter(&mut self, actions: &mut A, open_data: &mut A::OpenData) {}

    async fn exit(&mut self, actions: &mut A, open_data: &mut A::OpenData) {}
}

// ======================= The machine =======================

pub struct Door<A: IDoorActions>(DoorInner<A>);

/// Starts the machine in `Closed` with the given data. This may already trigger actions.
pub async fn start<A: IDoorActions>(actions: A, closed_data: A::ClosedData) -> Door<A> {
    Door(DoorInner::start(actions, closed_data).await)
}

/// Starts the machine in `Closed` with default data. This may already trigger actions.
pub async fn start_default<A: IDoorActions>(actions: A) -> Door<A> {
    start(actions, Default::default()).await
}

/// Returns the active states with their data. The diagram has no final state, so the machine
/// never ends.
pub fn state_of<A: IDoorActions>(fsm: &Door<A>) -> &DoorStates<A> {
    match &fsm.0.state {
        DoorRegion::Active(state) => state,
        DoorRegion::Final(never) => match *never {},
    }
}

/// Returns the shared context, without access to the actions
pub fn context<A: IDoorActions>(fsm: &Door<A>) -> &A::Context {
    fsm.0.actions.as_ref()
}

impl<A: IDoorActions> Door<A> {
    /// Triggers a `Lock` event
    pub async fn lock(&mut self, params: <A as IDoorEventParams>::LockParams) -> DoorEventOutcome {
        self.0.run_event_loop(DoorTrigger::Lock(params)).await
    }

    /// Triggers a `Push` event
    pub async fn push(&mut self, params: <A as IDoorEventParams>::PushParams) -> DoorEventOutcome {
        self.0.run_event_loop(DoorTrigger::Push(params)).await
    }

    /// Triggers a `Pull` event
    pub async fn pull(&mut self, params: <A as IDoorEventParams>::PullParams) -> DoorEventOutcome {
        self.0.run_event_loop(DoorTrigger::Pull(params)).await
    }
}

// ======================= Internals =======================

// An event with its parameters. Named apart from the public `DoorEvent`, its id.
enum DoorTrigger<T: IDoorActions> {
    Lock(T::LockParams),
    Push(T::PushParams),
    Pull(T::PullParams),
}

impl<A: IDoorActions> DoorTrigger<A> {
    fn id(&self) -> DoorEvent {
        match self {
            DoorTrigger::Lock(_) => DoorEvent::Lock,
            DoorTrigger::Push(_) => DoorEvent::Push,
            DoorTrigger::Pull(_) => DoorEvent::Pull,
        }
    }
}

// An entry of the event queue. The completion is kept apart from the diagram's events, so it
// can't clash with an event called `Completion`.
enum DoorQueued<A: IDoorActions> {
    // The active state has been entered, its direct transitions are due
    Completion,
    // A deferred event
    Event(DoorTrigger<A>),
}

// A region is either in one of its states or has reached its final state. With the state changed
// in place, `Final` only ever means "ended", never "a transition is in progress".
enum DoorRegion<S> {
    Active(S),
    // The region has ended (`--> [*]`). The diagram has none, so the variant holds an
    // uninhabited type: it can't be built, and matches on it need no value for it.
    #[allow(dead_code)]
    Final(std::convert::Infallible),
}

// What one transition step did. The state itself stays in the machine.
#[derive(PartialEq)]
enum DoorTransitionOutcome {
    // no transition for the event, or every guard was false
    Unhandled,
    // an internal transition ran, the state is unchanged
    Internal,
    // an external transition, may enable direct transitions
    Changed,
    // the machine reached its final state (none in this diagram)
    #[allow(dead_code)]
    Ended,
}

struct DoorInner<A: IDoorActions> {
    actions: A,
    state: DoorRegion<DoorStates<A>>,
    // Events waiting to be processed: a `Completion` at the front, owed since the last commit,
    // then the deferred events.
    events: std::collections::VecDeque<DoorQueued<A>>,
}

// Called at every commit, in the same synchronous step: the entered state's direct transitions
// are due. Idempotent, so a chain of direct transitions keeps a single completion.
fn owe_completion<A: IDoorActions>(events: &mut std::collections::VecDeque<DoorQueued<A>>) {
    if !matches!(events.front(), Some(DoorQueued::Completion)) {
        events.push_front(DoorQueued::Completion);
    }
}

impl<A: IDoorActions> DoorInner<A> {
    async fn start(actions: A, closed_data: A::ClosedData) -> Self {
        let mut fsm = Self {
            actions,
            state: DoorRegion::Active(DoorStates::Closed(Closed::new(closed_data))),
            events: std::collections::VecDeque::from([DoorQueued::Completion]),
        };
        if let DoorRegion::Active(state) = &mut fsm.state {
            state.enter(&mut fsm.actions).await;
        }
        fsm.complete().await;
        fsm
    }

    // --- Events ---

    // Completes a commit whose future was dropped, processes the event, then the events deferred
    // before it, taken one at a time so a dropped future only loses the event being processed.
    // Returns the outcome of `event` itself.
    async fn run_event_loop(&mut self, event: DoorTrigger<A>) -> DoorEventOutcome {
        self.complete().await;
        let deferred = self.events.len();
        let outcome = self.process_event(event).await;
        for _ in 0..deferred {
            // A completion is always handled right after its commit, so only events are left
            let Some(DoorQueued::Event(event)) = self.events.pop_front() else {
                break;
            };
            self.process_event(event).await;
        }
        outcome
    }

    async fn process_event(&mut self, event: DoorTrigger<A>) -> DoorEventOutcome {
        let Some(event) = self.try_defer_event(event) else {
            return DoorEventOutcome::Deferred;
        };
        let (from, id) = (self.active(), event.id());
        match self.transition(event).await {
            DoorTransitionOutcome::Unhandled => {
                self.actions.on_discarded(from, id);
                DoorEventOutcome::Discarded
            }
            DoorTransitionOutcome::Internal => {
                debug!("Door: {} -[{}]-> {}", from, id, from);
                self.actions.on_transition(from, from, Some(id));
                DoorEventOutcome::Handled
            }
            DoorTransitionOutcome::Changed | DoorTransitionOutcome::Ended => {
                let to = self.active();
                debug!("Door: {} -[{}]-> {}", from, id, to);
                self.actions.on_transition(from, to, Some(id));
                self.complete().await;
                DoorEventOutcome::Handled
            }
        }
    }

    fn try_defer_event(&mut self, event: DoorTrigger<A>) -> Option<DoorTrigger<A>> {
        let DoorRegion::Active(state) = &self.state else {
            return Some(event);
        };
        if Self::defer_event(state, &event) {
            debug!("Door: deferring event {}", event.id());
            self.events.push_back(DoorQueued::Event(event));
            None
        } else {
            Some(event)
        }
    }

    fn defer_event(state: &DoorStates<A>, event: &DoorTrigger<A>) -> bool {
        matches!((state, event), (DoorStates::Open(_), DoorTrigger::Lock(_)))
    }

    // Transitions based on an event, on the state in place. Arm order as in the sync reference.
    // Steps of an external transition, the commit being the only change of the active state:
    // 1. guard (in the match guard), 2. action (creating the target's data), 3. exit actions,
    // 4. commit: replace the exited part with the target built by `new` and owe its completion,
    // 5. entry actions.
    // A future dropped before the commit leaves the source state, after it the target state with
    // its completion still queued.
    #[allow(unused_variables)]
    async fn transition(&mut self, event: DoorTrigger<A>) -> DoorTransitionOutcome {
        use DoorStates as S;
        use DoorTransitionOutcome as O;
        use DoorTrigger as E;
        let DoorRegion::Active(state) = &mut self.state else {
            return O::Unhandled;
        };
        let (actions, events) = (&mut self.actions, &mut self.events);
        match (&mut *state, event) {
            // Closed: internal transition, doesn't leave the state
            (S::Closed(closed), E::Lock(params)) => {
                actions.engage_lock(&mut closed.data, params).await;
                O::Internal
            }
            // Closed: the action creates Open's data
            (S::Closed(closed), E::Push(params))
                if actions.is_unlocked(&closed.data, &params).await =>
            {
                let open_new = actions.swing_open(&mut closed.data, params).await;
                closed.exit(actions).await;
                *state = S::Open(Open::new(open_new));
                owe_completion(events);
                state.enter(actions).await;
                O::Changed
            }
            // Open: no action into Closed -> Default data
            (S::Open(open), E::Pull(params)) => {
                open.exit(actions).await;
                *state = S::Closed(Closed::new(Default::default()));
                owe_completion(events);
                state.enter(actions).await;
                O::Changed
            }
            _ => O::Unhandled,
        }
    }

    // --- Direct transitions ---

    // Handles the completion at the front of the queue: takes the direct transitions of the active
    // state, one after another. The completion is removed only once none is taken, so a future
    // dropped before that leaves it for the next event.
    async fn complete(&mut self) {
        while matches!(self.events.front(), Some(DoorQueued::Completion)) {
            let from = self.active();
            if self.direct_transition().await {
                let to = self.active();
                debug!("Door: {} -[direct]-> {}", from, to);
                self.actions.on_transition(from, to, None);
            } else {
                self.events.pop_front();
            }
        }
    }

    // Direct transitions of the innermost active state, not based on an event. Returns whether one
    // was taken. Same steps as `transition`.
    async fn direct_transition(&mut self) -> bool {
        let DoorRegion::Active(state) = &mut self.state else {
            return false;
        };
        let (actions, events) = (&mut self.actions, &mut self.events);
        match state {
            DoorStates::Open(Open {
                data: open_data,
                substate,
            }) => match substate {
                OpenStates::Swinging(swinging)
                    if actions.has_stopped(open_data, &swinging.data).await =>
                {
                    swinging.exit(actions, open_data).await;
                    *substate = OpenStates::Resting(OpenResting::new(Default::default()));
                    owe_completion(events);
                    substate.enter(actions, open_data).await;
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    // Id of the innermost active state, for the hooks and logging. The diagram has no final
    // state, so there always is one.
    fn active(&self) -> DoorState {
        match &self.state {
            DoorRegion::Active(state) => state.id(),
            DoorRegion::Final(never) => match *never {},
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::future::Future;
    use std::task::{Context, Poll, Waker};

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

    // Records the actions it runs; guards return the configured values
    #[derive(Default)]
    struct Recorder {
        calls: Vec<&'static str>,
        hooks: Vec<String>,
        unlocked: bool,
        stopped: bool,
    }

    impl IDoorEventParams for Recorder {
        type LockParams = NoEventData;
        type PushParams = NoEventData;
        type PullParams = NoEventData;
    }

    impl IDoorData for Recorder {
        type Context = ();
        type ClosedData = ();
        type OpenData = u32; // number of timer starts
        type OpenSwingingData = ();
        type OpenRestingData = ();
    }

    impl AsRef<()> for Recorder {
        fn as_ref(&self) -> &() {
            &()
        }
    }

    impl IDoorActions for Recorder {
        async fn engage_lock(&mut self, _: &mut (), _: ()) {
            yield_now().await;
            self.calls.push("engage_lock");
        }
        async fn swing_open(&mut self, _: &mut (), _: ()) -> u32 {
            yield_now().await;
            self.calls.push("swing_open");
            0
        }
        async fn start_timer(&mut self, started: &mut u32) {
            yield_now().await;
            *started += 1;
            self.calls.push("start_timer");
        }
        async fn stop_timer(&mut self, _: &mut u32) {
            yield_now().await;
            self.calls.push("stop_timer");
        }
        async fn is_unlocked(&self, _: &(), _: &()) -> bool {
            yield_now().await;
            self.unlocked
        }
        async fn has_stopped(&self, _: &u32, _: &()) -> bool {
            yield_now().await;
            self.stopped
        }
        fn on_transition(&mut self, from: DoorState, to: DoorState, event: Option<DoorEvent>) {
            let event = event.map_or("direct".to_string(), |event| event.to_string());
            self.hooks.push(format!("{from} -[{event}]-> {to}"));
        }
        fn on_discarded(&mut self, state: DoorState, event: DoorEvent) {
            self.hooks.push(format!("{state}: {event} discarded"));
        }
    }

    fn started(unlocked: bool, stopped: bool) -> Door<Recorder> {
        let recorder = Recorder {
            unlocked,
            stopped,
            ..Default::default()
        };
        block_on(start_default(recorder))
    }

    fn id(fsm: &Door<Recorder>) -> DoorState {
        state_of(fsm).id()
    }

    #[test]
    fn push_opens_when_unlocked() {
        let mut fsm = started(true, false);

        assert_eq!(block_on(fsm.push(())), DoorEventOutcome::Handled);

        assert_eq!(id(&fsm), DoorState::OpenSwinging);
        assert_eq!(fsm.0.actions.calls, ["swing_open", "start_timer"]);
    }

    #[test]
    fn push_is_discarded_when_locked() {
        let mut fsm = started(false, false);

        assert_eq!(block_on(fsm.push(())), DoorEventOutcome::Discarded);

        assert_eq!(id(&fsm), DoorState::Closed);
    }

    #[test]
    fn event_without_transition_is_discarded() {
        let mut fsm = started(true, false);

        assert_eq!(block_on(fsm.pull(())), DoorEventOutcome::Discarded);
    }

    #[test]
    fn internal_transition_is_handled() {
        let mut fsm = started(true, false);

        assert_eq!(block_on(fsm.lock(())), DoorEventOutcome::Handled);

        assert_eq!(id(&fsm), DoorState::Closed);
        assert_eq!(fsm.0.actions.calls, ["engage_lock"]);
    }

    #[test]
    fn deferred_event_is_handled_after_leaving_the_deferring_state() {
        let mut fsm = started(true, false);
        block_on(fsm.push(()));

        assert_eq!(block_on(fsm.lock(())), DoorEventOutcome::Deferred);
        assert_eq!(block_on(fsm.pull(())), DoorEventOutcome::Handled);

        assert_eq!(id(&fsm), DoorState::Closed);
        assert_eq!(
            fsm.0.actions.calls,
            ["swing_open", "start_timer", "stop_timer", "engage_lock"]
        );
    }

    #[test]
    fn direct_transition_follows_the_event() {
        let mut fsm = started(true, true);

        block_on(fsm.push(()));

        let DoorStates::Open(Open {
            data: timer_starts,
            substate: OpenStates::Resting(OpenResting { data: () }),
        }) = state_of(&fsm)
        else {
            panic!("expected Open::Resting");
        };
        assert_eq!(*timer_starts, 1);
        assert_eq!(context(&fsm), &());
    }

    // Polls `push` `polls` times, then drops it
    fn push_dropped_after(polls: usize) -> Door<Recorder> {
        let mut fsm = started(true, false);
        {
            let mut future = std::pin::pin!(fsm.push(()));
            let mut cx = Context::from_waker(Waker::noop());
            for _ in 0..polls {
                if future.as_mut().poll(&mut cx).is_ready() {
                    break;
                }
            }
        }
        fsm
    }

    #[test]
    fn dropped_event_future_leaves_source_or_target_state() {
        // guard, swing_open, start_timer: each suspends once
        for polls in 0..=4 {
            let fsm = push_dropped_after(polls);
            let calls = &fsm.0.actions.calls;
            let expected = if calls.contains(&"swing_open") {
                DoorState::OpenSwinging
            } else {
                DoorState::Closed
            };
            assert_eq!(id(&fsm), expected, "dropped after {polls} polls: {calls:?}");
        }
    }

    #[test]
    fn machine_is_usable_after_a_dropped_event_future() {
        // dropped after the commit, before `start_timer` finished
        let mut fsm = push_dropped_after(3);
        assert_eq!(id(&fsm), DoorState::OpenSwinging);

        assert_eq!(block_on(fsm.pull(())), DoorEventOutcome::Handled);
        assert_eq!(id(&fsm), DoorState::Closed);
    }

    #[test]
    fn completion_is_owed_only_after_the_commit() {
        // dropped in `swing_open`, before the commit
        assert!(push_dropped_after(2).0.events.is_empty());
        // dropped in `start_timer`, after the commit
        let fsm = push_dropped_after(3);
        assert!(matches!(fsm.0.events.front(), Some(DoorQueued::Completion)));
    }

    #[test]
    fn direct_transition_runs_on_the_next_event_after_a_dropped_future() {
        let mut fsm = push_dropped_after(3);
        fsm.0.actions.stopped = true;

        // Discarded in Open::Swinging, but the pending direct transition is taken first
        block_on(fsm.push(()));

        assert_eq!(id(&fsm), DoorState::OpenResting);
    }

    #[test]
    fn hooks_are_called_from_the_async_event_loop() {
        let mut fsm = started(false, true);
        block_on(fsm.lock(()));
        block_on(fsm.push(()));
        fsm.0.actions.unlocked = true;
        block_on(fsm.push(()));

        assert_eq!(
            fsm.0.actions.hooks,
            [
                "Closed -[Lock]-> Closed",
                "Closed: Push discarded",
                "Closed -[Push]-> Open::Swinging",
                "Open::Swinging -[direct]-> Open::Resting",
            ]
        );
    }

    #[test]
    fn transition_hook_is_skipped_when_the_future_is_dropped_after_the_commit() {
        // dropped in `start_timer`, after the commit
        let fsm = push_dropped_after(3);

        assert_eq!(id(&fsm), DoorState::OpenSwinging);
        assert!(fsm.0.actions.hooks.is_empty());
    }

    #[test]
    fn future_is_send_for_send_actions() {
        fn assert_send<T: Send>(_: &T) {}
        let mut fsm = started(true, false);
        let future = fsm.push(());
        assert_send(&future);
    }
}
