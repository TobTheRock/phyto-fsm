// The `vis` option sets the visibility of the generated module, which is private by default.
mod machine {
    use phyto_fsm::generate_fsm;
    generate_fsm!(
        file_path = "../src/test/actions/actions.puml",
        vis = "pub(crate)"
    );
}

use machine::test_fsm::{self, ITestFsmActions, ITestFsmData, ITestFsmEventParams};

struct Actions;
impl ITestFsmEventParams for Actions {
    test_fsm::event_params! {}
}
impl ITestFsmData for Actions {
    test_fsm::data_types! {}
}
impl AsRef<()> for Actions {
    fn as_ref(&self) -> &() {
        &()
    }
}
impl ITestFsmActions for Actions {
    fn handle_go_to_b(&mut self, _state_a: &mut (), _event: ()) {}
    fn handle_go_to_a(&mut self, _state_b: &mut (), _event: ()) {}
}

#[test]
fn module_is_usable_outside_its_parent() {
    let mut fsm = test_fsm::start_default(Actions);
    fsm.go_to_b(());
    assert_eq!(
        test_fsm::state_of(&fsm).map(|state| state.id()),
        Some(test_fsm::TestFsmState::StateB)
    );
}
