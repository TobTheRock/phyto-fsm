//! An unguarded transition is the default: guarded transitions on the same trigger are tried
//! first, regardless of declaration order.
use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/transitions/guard_order.puml");

use guard_order::{
    GuardOrderState, IGuardOrderActions, IGuardOrderData, IGuardOrderEventParams, NoEventData,
};

struct Actions {
    special: bool,
    special_direct: bool,
}

impl IGuardOrderEventParams for Actions {
    type GoParams = NoEventData;
}

impl IGuardOrderData for Actions {
    type Context = ();
    type StateAData = ();
    type StateBData = ();
    type StateCData = ();
}

impl AsRef<()> for Actions {
    fn as_ref(&self) -> &() {
        &()
    }
}

impl IGuardOrderActions for Actions {
    fn special(&self, _: &(), _: &NoEventData) -> bool {
        self.special
    }
    fn special_direct(&self, _: &()) -> bool {
        self.special_direct
    }
}

fn start(special: bool, special_direct: bool) -> guard_order::GuardOrder<Actions> {
    guard_order::start_default(Actions {
        special,
        special_direct,
    })
}

#[test]
fn guarded_event_transition_is_tried_before_the_default() {
    let mut fsm = start(true, false);
    fsm.go(());
    assert_eq!(
        guard_order::state_of(&fsm).map(|s| s.id()),
        Some(GuardOrderState::StateC)
    );
}

#[test]
fn guarded_direct_transition_is_tried_before_the_default() {
    let mut fsm = start(false, true);
    fsm.go(());
    assert_eq!(
        guard_order::state_of(&fsm).map(|s| s.id()),
        Some(GuardOrderState::StateC)
    );
}

#[test]
fn defaults_are_taken_if_guards_fail() {
    let mut fsm = start(false, false);
    fsm.go(());
    // Go leads to StateB by default, its default direct transition back to StateA
    assert_eq!(
        guard_order::state_of(&fsm).map(|s| s.id()),
        Some(GuardOrderState::StateA)
    );
}
