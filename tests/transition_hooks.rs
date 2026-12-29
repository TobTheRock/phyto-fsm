/// Test the hooks of the actions trait: `on_transition`, `on_discarded` and `on_end`.
///
/// Covers:
/// - Direct transitions are reported without an event, after the entry actions
/// - Discarded events are reported with the innermost active state
/// - In a diagram that can end, the step into `[*]` is reported by `on_end`, and events after
///   the end by no hook
use std::cell::RefCell;
use std::rc::Rc;

use phyto_fsm::generate_fsm;

/// The calls a recorder made, shared with the test, as the machine owns the recorder
type Log<C> = Rc<RefCell<Vec<C>>>;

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
