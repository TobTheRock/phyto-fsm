//! Event methods report what happened to the event.
use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/deferred_events/deferred.puml");

use deferred_events::{
    DeferredEventsEventOutcome, IDeferredEventsActions, IDeferredEventsData,
    IDeferredEventsEventParams,
};

struct Actions;

impl IDeferredEventsEventParams for Actions {
    deferred_events::event_params! {}
}

impl IDeferredEventsData for Actions {
    deferred_events::data_types! {}
}

impl AsRef<()> for Actions {
    fn as_ref(&self) -> &() {
        &()
    }
}

impl IDeferredEventsActions for Actions {
    fn enter_state_a(&mut self, _: &mut ()) {}
    fn enter_state_b(&mut self, _: &mut ()) {}
    fn enter_state_c(&mut self, _: &mut ()) {}
    fn enter_state_d(&mut self, _: &mut ()) {}
    fn enter_state_f(&mut self, _: &mut (), _: &mut ()) {}
}

#[test]
fn transition_is_handled() {
    let mut fsm = deferred_events::start_default(Actions);
    assert_eq!(fsm.go_to_b(()), DeferredEventsEventOutcome::Handled);
}

#[test]
fn deferring_state_defers() {
    let mut fsm = deferred_events::start_default(Actions);
    assert_eq!(fsm.go_to_a(()), DeferredEventsEventOutcome::Deferred);
}

#[test]
fn event_without_transition_is_discarded() {
    let mut fsm = deferred_events::start_default(Actions);
    assert_eq!(
        fsm.go_to_b_from_c(()),
        DeferredEventsEventOutcome::Discarded
    );
}
