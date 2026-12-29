/// Test the hooks of the actions trait: `on_transition`, `on_discarded` and `on_end`.
///
/// Covers:
/// - Direct transitions are reported without an event, after the entry actions
/// - Discarded events are reported with the innermost active state
/// - In a diagram that can end, the step into `[*]` is reported by `on_end`, also by a direct
///   transition, and events after the end by no hook
/// - Internal transitions are reported with `from` equal to `to`, deferred events once processed
use std::cell::RefCell;
use std::rc::Rc;

use phyto_fsm::generate_fsm;

/// The calls a recorder made, shared with the test, as the machine owns the recorder
type Log<C> = Rc<RefCell<Vec<C>>>;

/// A hook call as text, for the machines whose tests only read the order of the calls
mod text {
    use std::fmt::Display;

    pub fn transition(from: impl Display, to: impl Display, event: Option<impl Display>) -> String {
        let event = event.map_or("direct".to_string(), |event| event.to_string());
        format!("{from} -[{event}]-> {to}")
    }

    pub fn discarded(state: impl Display, event: impl Display) -> String {
        format!("{state}: {event} discarded")
    }
}

mod direct {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::{Log, generate_fsm};
    generate_fsm!(file_path = "test/transitions/direct_transitions.puml");

    use direct_transitions::{
        DirectTransitionsEvent as Event, DirectTransitionsState as State,
        IDirectTransitionsActions, IDirectTransitionsData, IDirectTransitionsEventParams,
    };

    #[derive(Debug, PartialEq)]
    enum Call {
        Transition(State, State, Option<Event>),
        Discarded(State, Event),
        EnterStateD,
    }

    struct Recorder {
        log: Log<Call>,
        can_go_to_d: Rc<Cell<bool>>,
    }

    impl IDirectTransitionsEventParams for Recorder {
        direct_transitions::event_params! {}
    }
    impl IDirectTransitionsData for Recorder {
        direct_transitions::data_types! {}
    }
    impl AsRef<()> for Recorder {
        fn as_ref(&self) -> &() {
            &()
        }
    }
    impl IDirectTransitionsActions for Recorder {
        fn action_to_b(&mut self, _: &mut ()) {}
        fn action_to_c(&mut self, _: &mut ()) {}
        fn can_go_to_c(&self, _: &()) -> bool {
            false
        }
        fn can_go_to_d(&self, _: &()) -> bool {
            self.can_go_to_d.get()
        }
        fn enter_state_d(&mut self, _: &mut ()) {
            self.log.borrow_mut().push(Call::EnterStateD);
        }
        fn on_transition(&mut self, from: State, to: State, event: Option<Event>) {
            self.log
                .borrow_mut()
                .push(Call::Transition(from, to, event));
        }
        fn on_discarded(&mut self, state: State, event: Event) {
            self.log.borrow_mut().push(Call::Discarded(state, event));
        }
    }

    /// A metric per state and per event, as the hooks would count them
    #[test]
    fn ids_are_map_keys() {
        use std::collections::HashMap;
        let mut entered = HashMap::<State, u32>::new();
        let mut handled = HashMap::<Event, u32>::new();

        *entered.entry(State::StateB).or_default() += 1;
        *entered.entry(State::StateB).or_default() += 1;
        *handled.entry(Event::GoToA).or_default() += 1;

        assert_eq!(entered[&State::StateB], 2);
        assert_eq!(handled[&Event::GoToA], 1);
    }

    #[test]
    fn hooks_report_direct_transitions_and_discarded_events() {
        use Call::{Discarded, EnterStateD, Transition};
        use Event::GoToA;
        use State::{StateA, StateB, StateD};
        let log = Log::default();
        let can_go_to_d = Rc::default();
        let mut fsm = direct_transitions::start_default(Recorder {
            log: log.clone(),
            can_go_to_d: Rc::clone(&can_go_to_d),
        });
        assert_eq!(log.take(), [Transition(StateA, StateB, None)]);

        can_go_to_d.set(true);
        // StateB -> StateA, then directly StateA -> StateB -> StateD
        fsm.go_to_a(());
        // No transition for GoToA in StateD
        fsm.go_to_a(());

        assert_eq!(
            log.take(),
            [
                Transition(StateB, StateA, Some(GoToA)),
                Transition(StateA, StateB, None),
                // after the entry action of the target
                EnterStateD,
                Transition(StateB, StateD, None),
                Discarded(StateD, GoToA),
            ]
        );
    }
}

mod ending {
    use super::{Log, generate_fsm};
    generate_fsm!(file_path = "test/exit_states/composite_exit.puml");

    use composite_exit::{
        CompositeExitEvent as Event, CompositeExitState as State, ICompositeExitActions,
        ICompositeExitData, ICompositeExitEventParams,
    };

    #[derive(Debug, PartialEq)]
    enum Call {
        Transition(State, State, Option<Event>),
        Discarded(State, Event),
        End(State, Option<Event>),
    }

    struct Recorder(Log<Call>);

    impl ICompositeExitEventParams for Recorder {
        composite_exit::event_params! {}
    }
    impl ICompositeExitData for Recorder {
        composite_exit::data_types! {}
    }
    impl AsRef<()> for Recorder {
        fn as_ref(&self) -> &() {
            &()
        }
    }
    impl ICompositeExitActions for Recorder {
        fn cleanup(&mut self, _: &mut ()) {}
        fn goodbye(&mut self, _: &mut (), _: ()) {}
        fn on_transition(&mut self, from: State, to: State, event: Option<Event>) {
            self.0.borrow_mut().push(Call::Transition(from, to, event));
        }
        fn on_discarded(&mut self, state: State, event: Event) {
            self.0.borrow_mut().push(Call::Discarded(state, event));
        }
        fn on_end(&mut self, from: State, event: Option<Event>) {
            self.0.borrow_mut().push(Call::End(from, event));
        }
    }

    #[test]
    fn end_is_reported_by_on_end_and_later_events_by_no_hook() {
        use Call::{Discarded, End, Transition};
        use Event::{Pause, Shutdown};
        use State::{WorkingBusy, WorkingIdle};
        let log = Log::default();
        let mut fsm = composite_exit::start_default(Recorder(log.clone()));

        fsm.pause(());
        fsm.pause(());
        fsm.shutdown(());

        assert_eq!(
            log.take(),
            [
                Transition(WorkingBusy, WorkingIdle, Some(Pause)),
                Discarded(WorkingIdle, Pause),
                End(WorkingIdle, Some(Shutdown)),
            ]
        );
        // After the end
        assert_eq!(
            fsm.resume(()),
            composite_exit::CompositeExitEventOutcome::Discarded
        );
        assert_eq!(log.take(), []);
    }
}

mod internal {
    use super::{Log, generate_fsm, text};
    generate_fsm!(file_path = "test/transitions/internal_transitions.puml");

    use internal_transitions::{
        IInternalTransitionsActions, IInternalTransitionsData, IInternalTransitionsEventParams,
        InternalTransitionsEvent as Event, InternalTransitionsState as State,
    };

    struct Recorder(Log<String>);

    impl IInternalTransitionsEventParams for Recorder {
        internal_transitions::event_params! {}
    }
    impl IInternalTransitionsData for Recorder {
        internal_transitions::data_types! {}
    }
    impl AsRef<()> for Recorder {
        fn as_ref(&self) -> &() {
            &()
        }
    }
    impl IInternalTransitionsActions for Recorder {
        fn handle_internal_event(&mut self, _: ()) {}
        fn handle_self_transition_event_a(&mut self, _: &mut (), _: ()) {}
        fn handle_self_transition_event_ba(&mut self, _: &mut (), _: &mut (), _: ()) {}
        fn enter_state_a(&mut self, _: &mut ()) {}
        fn enter_state_b(&mut self, _: &mut ()) {}
        fn exit_state_a(&mut self, _: &mut ()) {}
        fn exit_state_b(&mut self, _: &mut ()) {}
        fn on_transition(&mut self, from: State, to: State, event: Option<Event>) {
            self.0.borrow_mut().push(text::transition(from, to, event));
        }
        fn on_discarded(&mut self, state: State, event: Event) {
            self.0.borrow_mut().push(text::discarded(state, event));
        }
    }

    #[test]
    fn internal_transitions_report_the_state_they_stay_in() {
        let log = Log::default();
        let mut fsm = internal_transitions::start_default(Recorder(log.clone()));

        fsm.internal_event(());
        fsm.self_transition_event(());
        fsm.go_to_b(());
        fsm.internal_event(());
        fsm.go_to_b(());

        assert_eq!(
            log.take(),
            [
                "StateA -[InternalEvent]-> StateA",
                "StateA -[SelfTransitionEvent]-> StateA",
                "StateA -[GoToB]-> StateB::StateBA",
                "StateB::StateBA -[InternalEvent]-> StateB::StateBA",
                "StateB::StateBA: GoToB discarded",
            ]
        );
    }
}

mod deferred {
    use super::{Log, generate_fsm, text};
    generate_fsm!(file_path = "test/deferred_events/deferred.puml");

    use deferred_events::{
        DeferredEventsEvent as Event, DeferredEventsState as State, IDeferredEventsActions,
        IDeferredEventsData, IDeferredEventsEventParams,
    };

    struct Recorder(Log<String>);

    impl IDeferredEventsEventParams for Recorder {
        deferred_events::event_params! {}
    }
    impl IDeferredEventsData for Recorder {
        deferred_events::data_types! {}
    }
    impl AsRef<()> for Recorder {
        fn as_ref(&self) -> &() {
            &()
        }
    }
    impl IDeferredEventsActions for Recorder {
        fn enter_state_a(&mut self, _: &mut ()) {}
        fn enter_state_b(&mut self, _: &mut ()) {}
        fn enter_state_c(&mut self, _: &mut ()) {}
        fn enter_state_d(&mut self, _: &mut ()) {}
        fn enter_state_f(&mut self, _: &mut (), _: &mut ()) {}
        fn on_transition(&mut self, from: State, to: State, event: Option<Event>) {
            self.0.borrow_mut().push(text::transition(from, to, event));
        }
        fn on_discarded(&mut self, state: State, event: Event) {
            self.0.borrow_mut().push(text::discarded(state, event));
        }
    }

    #[test]
    fn deferred_event_calls_a_hook_once_processed() {
        let log = Log::default();
        let mut fsm = deferred_events::start_default(Recorder(log.clone()));

        fsm.go_to_a(());
        fsm.go_to_c(());
        assert_eq!(log.take(), ["StateA -[GoToC]-> StateC"]);

        fsm.go_to_b_from_c(());
        assert_eq!(
            log.take(),
            ["StateC -[GoToBFromC]-> StateB", "StateB -[GoToA]-> StateA",]
        );
    }
}

mod direct_end {
    use super::{Log, generate_fsm, text};
    generate_fsm!(file_path = "test/exit_states/completion_exit.puml");

    use completion_exit::{
        CompletionExitEvent as Event, CompletionExitState as State, ICompletionExitActions,
        ICompletionExitData, ICompletionExitEventParams,
    };

    struct Recorder(Log<String>);

    impl ICompletionExitEventParams for Recorder {
        completion_exit::event_params! {}
    }
    impl ICompletionExitData for Recorder {
        completion_exit::data_types! {}
    }
    impl AsRef<()> for Recorder {
        fn as_ref(&self) -> &() {
            &()
        }
    }
    impl ICompletionExitActions for Recorder {
        fn cleanup(&mut self, _: &mut ()) {}
        fn on_transition(&mut self, from: State, to: State, event: Option<Event>) {
            self.0.borrow_mut().push(text::transition(from, to, event));
        }
        fn on_discarded(&mut self, state: State, event: Event) {
            self.0.borrow_mut().push(text::discarded(state, event));
        }
        fn on_end(&mut self, from: State, event: Option<Event>) {
            self.0
                .borrow_mut()
                .push(text::transition(from, "[*]", event));
        }
    }

    #[test]
    fn direct_transition_into_the_end_calls_on_end() {
        let log = Log::default();
        let mut fsm = completion_exit::start_default(Recorder(log.clone()));

        fsm.finish(());
        fsm.finish(());

        assert_eq!(
            log.take(),
            ["Active -[Finish]-> Done", "Done -[direct]-> [*]"]
        );
    }
}
