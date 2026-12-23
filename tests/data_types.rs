use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "../src/test/actions/actions.puml",
    log_level = "debug"
);

use test_fsm::{ITestFsmActions, ITestFsmData, ITestFsmEventParams};

struct ActionsWithClonableData;
impl ITestFsmEventParams for ActionsWithClonableData {
    type GoToBParams = String;
    type GoToAParams = Vec<i32>;
}
impl ITestFsmData for ActionsWithClonableData {
    type Context = ();
    type StateAData = ();
    type StateBData = ();
}
impl AsRef<()> for ActionsWithClonableData {
    fn as_ref(&self) -> &() {
        &()
    }
}
impl ITestFsmActions for ActionsWithClonableData {
    fn handle_go_to_b(&mut self, _state_a: &mut (), event: String) {
        println!("Action1 called with event data: {}", event);
    }
    fn handle_go_to_a(&mut self, _state_b: &mut (), event: Vec<i32>) {
        println!("Action2 called with event data: {:?}", event);
    }
}
#[test]
fn actions_with_clonable_data() {
    let actions = ActionsWithClonableData;
    let mut fsm = test_fsm::start_default(actions);
    fsm.go_to_b("Hello FSM".to_string());
    fsm.go_to_a(vec![10, 20, 30]);
}

struct ActionsWithPointers<'a> {
    phantom: std::marker::PhantomData<&'a ()>,
}
impl<'a> ITestFsmEventParams for ActionsWithPointers<'a> {
    type GoToAParams = *const i32;
    type GoToBParams = &'a str;
}
impl<'a> ITestFsmData for ActionsWithPointers<'a> {
    type Context = ();
    type StateAData = ();
    type StateBData = ();
}
impl<'a> AsRef<()> for ActionsWithPointers<'a> {
    fn as_ref(&self) -> &() {
        &()
    }
}
impl<'a> ITestFsmActions for ActionsWithPointers<'a> {
    fn handle_go_to_b(&mut self, _state_a: &mut (), event: &'a str) {
        println!("Action1 called with event data: {}", event);
    }
    fn handle_go_to_a(&mut self, _state_b: &mut (), event: *const i32) {
        unsafe {
            if !event.is_null() {
                println!("Action2 called with event data: {}", *event);
            } else {
                println!("Action2 called with null pointer");
            }
        }
    }
}

#[test]
fn actions_with_pointers() {
    let actions = ActionsWithPointers {
        phantom: std::marker::PhantomData,
    };
    let mut fsm = test_fsm::start_default(actions);
    fsm.go_to_b("Pointer Event");
    let number: i32 = 100;
    let number_ptr: *const i32 = &number as *const i32;
    fsm.go_to_a(number_ptr);
}

struct ActionsWithTypeMacros;
impl ITestFsmEventParams for ActionsWithTypeMacros {
    test_fsm::event_params! { type GoToAParams = u8; }
}
impl ITestFsmData for ActionsWithTypeMacros {
    test_fsm::data_types! { type StateBData = u32; }
}
impl AsRef<()> for ActionsWithTypeMacros {
    fn as_ref(&self) -> &() {
        &()
    }
}
impl ITestFsmActions for ActionsWithTypeMacros {
    fn handle_go_to_b(&mut self, _state_a: &mut (), _event: ()) -> u32 {
        42
    }
    fn handle_go_to_a(&mut self, _state_b: &mut u32, _event: u8) {}
}

#[test]
fn type_macros_default_omitted_types() {
    let mut fsm = test_fsm::start_default(ActionsWithTypeMacros);
    fsm.go_to_b(());
    fsm.go_to_a(7);
}

struct ActionsWithAttributedTypes;
impl ITestFsmEventParams for ActionsWithAttributedTypes {
    test_fsm::event_params! {
        /// The number `go_to_a` carries
        #[allow(clippy::disallowed_types)]
        type GoToAParams = u8;
    }
}
impl ITestFsmData for ActionsWithAttributedTypes {
    test_fsm::data_types! {
        /// What `StateB` counts
        #[allow(clippy::disallowed_types)]
        type StateBData = u32;
    }
}
impl AsRef<()> for ActionsWithAttributedTypes {
    fn as_ref(&self) -> &() {
        &()
    }
}
impl ITestFsmActions for ActionsWithAttributedTypes {
    fn handle_go_to_b(&mut self, _state_a: &mut (), _event: ()) -> u32 {
        42
    }
    fn handle_go_to_a(&mut self, _state_b: &mut u32, _event: u8) {}
}

#[test]
fn type_macros_take_attributes() {
    let mut fsm = test_fsm::start_default(ActionsWithAttributedTypes);
    fsm.go_to_b(());
    fsm.go_to_a(7);
}
