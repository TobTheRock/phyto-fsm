use log::debug;

/// Associates each FSM event with a user-supplied parameter type
pub trait IPlantFsmEventParams {
    /// Parameter type carried by the `TemperatureRises` event
    type TemperatureRisesParams;
    /// Parameter type carried by the `TemperatureDrops` event
    type TemperatureDropsParams;
    /// Parameter type carried by the `TimeAdvances` event
    type TimeAdvancesParams;
}

/// Data types of `PlantFsm`, without any behaviour.
///
/// Every state has a data type, which lives exactly as long as its state is active (use `()`
/// for states without data). It is created on entering the state:
///
/// - by the action of the transition into it, which returns the data
/// - for the initial state by the caller of [`start`] (or [`start_default`])
/// - by `Default` otherwise: transitions without an action, initial substates and states
///   entered on the way to a deeper target. Such states require `Default`.
///
/// The data is dropped when its state is exited.
pub trait IPlantFsmData {
    /// Shared by all states, readable from outside via [`context`]
    type Context;
    /// Data of `Winter`
    type WinterData;
    /// Data of `Winter::Freezing`
    type WinterFreezingData: Default;
    /// Data of `Winter::Mild`
    type WinterMildData: Default;
    /// Data of `Winter::ArcticBlast`
    type WinterArcticBlastData;
    /// Data of `Spring`
    type SpringData: Default;
    /// Data of `Spring::Brisk`
    type SpringBriskData: Default;
    /// Data of `Spring::Temperate`
    type SpringTemperateData: Default;
    /// Data of `Summer`
    type SummerData;
    /// Data of `Summer::Balmy`
    type SummerBalmyData: Default;
    /// Data of `Summer::Scorching`
    type SummerScorchingData: Default;
    /// Data of `Autumn`
    type AutumnData;
    /// Data of `Autumn::Crisp`
    type AutumnCrispData: Default;
    /// Data of `Autumn::Pleasant`
    type AutumnPleasantData: Default;
}

/// Implements [`IPlantFsmEventParams`] with only the types you name, in any order; every other
/// one is [`NoEventData`]:
///
/// ```ignore
/// impl plant_fsm::IPlantFsmEventParams for MyActions {
///     plant_fsm::event_params! { type TimeAdvancesParams = std::time::SystemTime; }
/// }
/// ```
macro_rules! event_params {
    ($($types:tt)*) => {
        ::phyto_fsm::__default_types! {
            [TemperatureRisesParams, TemperatureDropsParams, TimeAdvancesParams]
            $($types)*
        }
    };
}
#[allow(unused_imports)]
pub(crate) use event_params;

/// Implements [`IPlantFsmData`] with only the types you name, in any order; every other one is
/// `()`:
///
/// ```ignore
/// impl plant_fsm::IPlantFsmData for MyActions {
///     plant_fsm::data_types! { type WinterData = u32; }
/// }
/// ```
macro_rules! data_types {
    ($($types:tt)*) => {
        ::phyto_fsm::__default_types! {
            [
                Context, WinterData, WinterFreezingData, WinterMildData, WinterArcticBlastData,
                SpringData, SpringBriskData, SpringTemperateData, SummerData, SummerBalmyData,
                SummerScorchingData, AutumnData, AutumnCrispData, AutumnPleasantData
            ]
            $($types)*
        }
    };
}
#[allow(unused_imports)]
pub(crate) use data_types;

/// Implement this trait to provide the behavior for `PlantFsm`.
///
/// The state machine calls into your implementation at every meaningful transition boundary.
/// There are four kinds of methods, distinguished by their signature:
///
/// - **Transition actions** (`fn foo(&mut self, ..., event: Self::XxxParams) -> Self::YData`) —
///   called during an event-triggered transition; the event payload is forwarded to you. They
///   return the data of the state they enter.
/// - **Direct transition actions** (`fn foo(&mut self, ...) -> Self::YData`) — called during a
///   guard-driven autonomous transition (no event payload).
/// - **Enter / exit actions** (`fn foo(&mut self, ...)`) — called when the machine enters or leaves
///   a particular state.
/// - **Guards** (`fn foo(&self, ...) -> bool`) — return `true` to allow a transition, `false`
///   to block it.
///
/// Each method gets `&mut` (guards `&`) to the data of the state it belongs to and of all its
/// superstates, outermost first. For a transition that is its source state. A method used in
/// several places gets the data common to all of them, e.g. `enough_time_passed` none.
///
/// The implementation owns the shared [`IPlantFsmData::Context`] and hands it out via `AsRef`, so
/// it can be read from outside without exposing the actions. Using the std trait keeps the names
/// of this trait free for actions (e.g. one called `Context`).
///
/// Pass your implementation to [`start`] to start the machine.
pub trait IPlantFsmActions:
    IPlantFsmEventParams + IPlantFsmData + AsRef<<Self as IPlantFsmData>::Context>
{
    /// Action triggered by the `TimeAdvances` event, entering `Summer`
    fn start_blooming(
        &mut self,
        spring_data: &mut Self::SpringData,
        params: Self::TimeAdvancesParams,
    ) -> Self::SummerData;
    /// Action triggered by the `TimeAdvances` event, entering `Autumn`
    fn ripen_fruit(
        &mut self,
        summer_data: &mut Self::SummerData,
        params: Self::TimeAdvancesParams,
    ) -> Self::AutumnData;
    /// Action triggered by the `TimeAdvances` event, entering `Winter`
    fn drop_petals(
        &mut self,
        autumn_data: &mut Self::AutumnData,
        params: Self::TimeAdvancesParams,
    ) -> Self::WinterData;
    /// Action triggered by the `TemperatureRises` event
    fn spontaneous_combustion(
        &mut self,
        summer_data: &mut Self::SummerData,
        summer_scorching_data: &mut Self::SummerScorchingData,
        params: Self::TemperatureRisesParams,
    );
    /// Action on a direct transition, entering `Winter::ArcticBlast`
    fn start_blizzard(
        &mut self,
        winter_data: &mut Self::WinterData,
        winter_freezing_data: &mut Self::WinterFreezingData,
    ) -> Self::WinterArcticBlastData;
    /// Action run when entering `Summer::Scorching`
    fn start_heat_wave(
        &mut self,
        summer_data: &mut Self::SummerData,
        summer_scorching_data: &mut Self::SummerScorchingData,
    );
    /// Action run when entering `Winter`
    fn winter_is_coming(&mut self, winter_data: &mut Self::WinterData);
    /// Action run when exiting `Summer::Scorching`
    fn end_heat_wave(
        &mut self,
        summer_data: &mut Self::SummerData,
        summer_scorching_data: &mut Self::SummerScorchingData,
    );
    /// Guard for transitions triggered by the `TimeAdvances` event
    fn enough_time_passed(&self, event: &Self::TimeAdvancesParams) -> bool;
    /// Guard for direct transitions
    fn has_very_cold_weather(
        &self,
        winter_data: &Self::WinterData,
        winter_freezing_data: &Self::WinterFreezingData,
    ) -> bool;
}

type NoEventData = ();

/// What happened to an event
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantFsmEventOutcome {
    /// A transition (external or internal) ran for it
    Handled,
    /// It was queued, and is processed after the next state change
    Deferred,
    /// Nothing handled it: no transition for it in the active state, every guard was false, or the
    /// machine has ended
    Discarded,
}
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PlantFsmState {
    Winter,
    WinterMild,
    WinterFreezing,
    WinterArcticBlast,
    Spring,
    SpringBrisk,
    SpringTemperate,
    Summer,
    SummerBalmy,
    SummerScorching,
    Autumn,
    AutumnCrisp,
    AutumnPleasant,
}

impl From<PlantFsmState> for &'static str {
    fn from(name: PlantFsmState) -> Self {
        match name {
            PlantFsmState::Winter => "Winter",
            PlantFsmState::WinterArcticBlast => "Winter::ArcticBlast",
            PlantFsmState::WinterMild => "Winter::Mild",
            PlantFsmState::WinterFreezing => "Winter::Freezing",
            PlantFsmState::Spring => "Spring",
            PlantFsmState::SpringBrisk => "Spring::Brisk",
            PlantFsmState::SpringTemperate => "Spring::Temperate",
            PlantFsmState::Summer => "Summer",
            PlantFsmState::SummerBalmy => "Summer::Balmy",
            PlantFsmState::SummerScorching => "Summer::Scorching",
            PlantFsmState::Autumn => "Autumn",
            PlantFsmState::AutumnCrisp => "Autumn::Crisp",
            PlantFsmState::AutumnPleasant => "Autumn::Pleasant",
        }
    }
}

impl std::fmt::Display for PlantFsmState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name: &'static str = (*self).into();
        write!(f, "{}", name)
    }
}

// ======================= Active states =======================

/// The active states with their data. Composite states hold the enum of their substates.
pub enum PlantFsmStates<D: IPlantFsmData> {
    Winter(Winter<D>),
    Spring(Spring<D>),
    Summer(Summer<D>),
    Autumn(Autumn<D>),
}

/// Substates of `Winter`
pub enum WinterStates<D: IPlantFsmData> {
    Freezing(WinterFreezing<D>),
    Mild(WinterMild<D>),
    ArcticBlast(WinterArcticBlast<D>),
}

/// Substates of `Spring`
pub enum SpringStates<D: IPlantFsmData> {
    Brisk(SpringBrisk<D>),
    Temperate(SpringTemperate<D>),
}

/// Substates of `Summer`
pub enum SummerStates<D: IPlantFsmData> {
    Balmy(SummerBalmy<D>),
    Scorching(SummerScorching<D>),
}

/// Substates of `Autumn`
pub enum AutumnStates<D: IPlantFsmData> {
    Crisp(AutumnCrisp<D>),
    Pleasant(AutumnPleasant<D>),
}

/// `Winter` with its data and its active substate
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct Winter<D: IPlantFsmData> {
    pub data: D::WinterData,
    pub substate: WinterStates<D>,
}

/// `Winter::Freezing` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct WinterFreezing<D: IPlantFsmData> {
    pub data: D::WinterFreezingData,
}

/// `Winter::Mild` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct WinterMild<D: IPlantFsmData> {
    pub data: D::WinterMildData,
}

/// `Winter::ArcticBlast` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct WinterArcticBlast<D: IPlantFsmData> {
    pub data: D::WinterArcticBlastData,
}

/// `Spring` with its data and its active substate
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct Spring<D: IPlantFsmData> {
    pub data: D::SpringData,
    pub substate: SpringStates<D>,
}

/// `Spring::Brisk` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct SpringBrisk<D: IPlantFsmData> {
    pub data: D::SpringBriskData,
}

/// `Spring::Temperate` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct SpringTemperate<D: IPlantFsmData> {
    pub data: D::SpringTemperateData,
}

/// `Summer` with its data and its active substate
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct Summer<D: IPlantFsmData> {
    pub data: D::SummerData,
    pub substate: SummerStates<D>,
}

/// `Summer::Balmy` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct SummerBalmy<D: IPlantFsmData> {
    pub data: D::SummerBalmyData,
}

/// `Summer::Scorching` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct SummerScorching<D: IPlantFsmData> {
    pub data: D::SummerScorchingData,
}

/// `Autumn` with its data and its active substate
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct Autumn<D: IPlantFsmData> {
    pub data: D::AutumnData,
    pub substate: AutumnStates<D>,
}

/// `Autumn::Crisp` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct AutumnCrisp<D: IPlantFsmData> {
    pub data: D::AutumnCrispData,
}

/// `Autumn::Pleasant` with its data
#[allow(dead_code)] // the data may never be read, e.g. without exit action
pub struct AutumnPleasant<D: IPlantFsmData> {
    pub data: D::AutumnPleasantData,
}

impl<D: IPlantFsmData> PlantFsmStates<D> {
    /// Id of the innermost active state
    pub fn id(&self) -> PlantFsmState {
        match self {
            Self::Winter(Winter {
                substate: WinterStates::Freezing(_),
                ..
            }) => PlantFsmState::WinterFreezing,
            Self::Winter(Winter {
                substate: WinterStates::Mild(_),
                ..
            }) => PlantFsmState::WinterMild,
            Self::Winter(Winter {
                substate: WinterStates::ArcticBlast(_),
                ..
            }) => PlantFsmState::WinterArcticBlast,
            Self::Spring(Spring {
                substate: SpringStates::Brisk(_),
                ..
            }) => PlantFsmState::SpringBrisk,
            Self::Spring(Spring {
                substate: SpringStates::Temperate(_),
                ..
            }) => PlantFsmState::SpringTemperate,
            Self::Summer(Summer {
                substate: SummerStates::Balmy(_),
                ..
            }) => PlantFsmState::SummerBalmy,
            Self::Summer(Summer {
                substate: SummerStates::Scorching(_),
                ..
            }) => PlantFsmState::SummerScorching,
            Self::Autumn(Autumn {
                substate: AutumnStates::Crisp(_),
                ..
            }) => PlantFsmState::AutumnCrisp,
            Self::Autumn(Autumn {
                substate: AutumnStates::Pleasant(_),
                ..
            }) => PlantFsmState::AutumnPleasant,
        }
    }
}

// Every state builds, enters and exits itself, in place, getting the data of its enclosing states,
// outermost first:
// - `new` builds the state with its data and its initial substates (with `Default` data). It is
//   synchronous, so a transition switches to the target in one step: the commit.
// - `enter` runs the entry action, then enters the active substate (outermost first)
// - `exit` exits the active substate, then runs the exit action (innermost first)
// `enter` and `exit` only borrow the state. The states enums dispatch to the active state.
#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> PlantFsmStates<A> {
    fn enter(&mut self, actions: &mut A) {
        match self {
            Self::Winter(state) => state.enter(actions),
            Self::Spring(state) => state.enter(actions),
            Self::Summer(state) => state.enter(actions),
            Self::Autumn(state) => state.enter(actions),
        }
    }

    fn exit(&mut self, actions: &mut A) {
        match self {
            Self::Winter(state) => state.exit(actions),
            Self::Spring(state) => state.exit(actions),
            Self::Summer(state) => state.exit(actions),
            Self::Autumn(state) => state.exit(actions),
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> Winter<A> {
    fn new(data: A::WinterData) -> Self {
        Self {
            data,
            substate: WinterStates::Freezing(WinterFreezing::new(Default::default())),
        }
    }

    fn enter(&mut self, actions: &mut A) {
        actions.winter_is_coming(&mut self.data);
        self.substate.enter(actions, &mut self.data);
    }

    fn exit(&mut self, actions: &mut A) {
        self.substate.exit(actions, &mut self.data);
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> WinterStates<A> {
    fn enter(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {
        match self {
            Self::Freezing(state) => state.enter(actions, winter_data),
            Self::Mild(state) => state.enter(actions, winter_data),
            Self::ArcticBlast(state) => state.enter(actions, winter_data),
        }
    }

    fn exit(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {
        match self {
            Self::Freezing(state) => state.exit(actions, winter_data),
            Self::Mild(state) => state.exit(actions, winter_data),
            Self::ArcticBlast(state) => state.exit(actions, winter_data),
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> WinterFreezing<A> {
    fn new(data: A::WinterFreezingData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {}

    fn exit(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> WinterMild<A> {
    fn new(data: A::WinterMildData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {}

    fn exit(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> WinterArcticBlast<A> {
    fn new(data: A::WinterArcticBlastData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {}

    fn exit(&mut self, actions: &mut A, winter_data: &mut A::WinterData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> Spring<A> {
    fn new(data: A::SpringData) -> Self {
        Self {
            data,
            substate: SpringStates::Brisk(SpringBrisk::new(Default::default())),
        }
    }

    fn enter(&mut self, actions: &mut A) {
        self.substate.enter(actions, &mut self.data);
    }

    fn exit(&mut self, actions: &mut A) {
        self.substate.exit(actions, &mut self.data);
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> SpringStates<A> {
    fn enter(&mut self, actions: &mut A, spring_data: &mut A::SpringData) {
        match self {
            Self::Brisk(state) => state.enter(actions, spring_data),
            Self::Temperate(state) => state.enter(actions, spring_data),
        }
    }

    fn exit(&mut self, actions: &mut A, spring_data: &mut A::SpringData) {
        match self {
            Self::Brisk(state) => state.exit(actions, spring_data),
            Self::Temperate(state) => state.exit(actions, spring_data),
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> SpringBrisk<A> {
    fn new(data: A::SpringBriskData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, spring_data: &mut A::SpringData) {}

    fn exit(&mut self, actions: &mut A, spring_data: &mut A::SpringData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> SpringTemperate<A> {
    fn new(data: A::SpringTemperateData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, spring_data: &mut A::SpringData) {}

    fn exit(&mut self, actions: &mut A, spring_data: &mut A::SpringData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> Summer<A> {
    fn new(data: A::SummerData) -> Self {
        Self {
            data,
            substate: SummerStates::Balmy(SummerBalmy::new(Default::default())),
        }
    }

    fn enter(&mut self, actions: &mut A) {
        self.substate.enter(actions, &mut self.data);
    }

    fn exit(&mut self, actions: &mut A) {
        self.substate.exit(actions, &mut self.data);
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> SummerStates<A> {
    fn enter(&mut self, actions: &mut A, summer_data: &mut A::SummerData) {
        match self {
            Self::Balmy(state) => state.enter(actions, summer_data),
            Self::Scorching(state) => state.enter(actions, summer_data),
        }
    }

    fn exit(&mut self, actions: &mut A, summer_data: &mut A::SummerData) {
        match self {
            Self::Balmy(state) => state.exit(actions, summer_data),
            Self::Scorching(state) => state.exit(actions, summer_data),
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> SummerBalmy<A> {
    fn new(data: A::SummerBalmyData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, summer_data: &mut A::SummerData) {}

    fn exit(&mut self, actions: &mut A, summer_data: &mut A::SummerData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> SummerScorching<A> {
    fn new(data: A::SummerScorchingData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, summer_data: &mut A::SummerData) {
        actions.start_heat_wave(summer_data, &mut self.data);
    }

    fn exit(&mut self, actions: &mut A, summer_data: &mut A::SummerData) {
        actions.end_heat_wave(summer_data, &mut self.data);
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> Autumn<A> {
    fn new(data: A::AutumnData) -> Self {
        Self {
            data,
            substate: AutumnStates::Crisp(AutumnCrisp::new(Default::default())),
        }
    }

    fn enter(&mut self, actions: &mut A) {
        self.substate.enter(actions, &mut self.data);
    }

    fn exit(&mut self, actions: &mut A) {
        self.substate.exit(actions, &mut self.data);
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> AutumnStates<A> {
    fn enter(&mut self, actions: &mut A, autumn_data: &mut A::AutumnData) {
        match self {
            Self::Crisp(state) => state.enter(actions, autumn_data),
            Self::Pleasant(state) => state.enter(actions, autumn_data),
        }
    }

    fn exit(&mut self, actions: &mut A, autumn_data: &mut A::AutumnData) {
        match self {
            Self::Crisp(state) => state.exit(actions, autumn_data),
            Self::Pleasant(state) => state.exit(actions, autumn_data),
        }
    }
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> AutumnCrisp<A> {
    fn new(data: A::AutumnCrispData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, autumn_data: &mut A::AutumnData) {}

    fn exit(&mut self, actions: &mut A, autumn_data: &mut A::AutumnData) {}
}

#[allow(unused_variables, dead_code)]
impl<A: IPlantFsmActions> AutumnPleasant<A> {
    fn new(data: A::AutumnPleasantData) -> Self {
        Self { data }
    }

    fn enter(&mut self, actions: &mut A, autumn_data: &mut A::AutumnData) {}

    fn exit(&mut self, actions: &mut A, autumn_data: &mut A::AutumnData) {}
}

// ======================= The machine =======================

pub struct PlantFsm<A: IPlantFsmActions>(PlantFsmInner<A>);

/// Starts the machine in `Winter` with the given data. This may already trigger actions.
pub fn start<A: IPlantFsmActions>(actions: A, winter_data: A::WinterData) -> PlantFsm<A> {
    PlantFsm(PlantFsmInner::start(actions, winter_data))
}

/// Starts the machine in `Winter` with default data. This may already trigger actions.
pub fn start_default<A: IPlantFsmActions>(actions: A) -> PlantFsm<A>
where
    A::WinterData: Default,
{
    start(actions, Default::default())
}

// Accessors are free functions rather than methods, so they can't clash with the event methods
// of `PlantFsm` (e.g. an event called `State`).

/// Returns the active states with their data. If the FSM has ended None is returned.
pub fn state_of<A: IPlantFsmActions>(fsm: &PlantFsm<A>) -> Option<&PlantFsmStates<A>> {
    match &fsm.0.state {
        PlantFsmRegion::Active(state) => Some(state),
        PlantFsmRegion::Final => None,
    }
}

/// The data of `Winter`, if it is active (also while one of its substates is).
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn winter_data_mut<A: IPlantFsmActions>(fsm: &mut PlantFsm<A>) -> Option<&mut A::WinterData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Winter(Winter { data, .. })) => Some(data),
        _ => None,
    }
}

/// The data of `Winter::Freezing`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn winter_freezing_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::WinterFreezingData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Winter(Winter {
            substate: WinterStates::Freezing(WinterFreezing { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Winter::Mild`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn winter_mild_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::WinterMildData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Winter(Winter {
            substate: WinterStates::Mild(WinterMild { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Winter::ArcticBlast`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn winter_arctic_blast_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::WinterArcticBlastData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Winter(Winter {
            substate: WinterStates::ArcticBlast(WinterArcticBlast { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Spring`, if it is active (also while one of its substates is).
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn spring_data_mut<A: IPlantFsmActions>(fsm: &mut PlantFsm<A>) -> Option<&mut A::SpringData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Spring(Spring { data, .. })) => Some(data),
        _ => None,
    }
}

/// The data of `Spring::Brisk`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn spring_brisk_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::SpringBriskData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Spring(Spring {
            substate: SpringStates::Brisk(SpringBrisk { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Spring::Temperate`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn spring_temperate_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::SpringTemperateData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Spring(Spring {
            substate: SpringStates::Temperate(SpringTemperate { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Summer`, if it is active (also while one of its substates is).
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn summer_data_mut<A: IPlantFsmActions>(fsm: &mut PlantFsm<A>) -> Option<&mut A::SummerData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Summer(Summer { data, .. })) => Some(data),
        _ => None,
    }
}

/// The data of `Summer::Balmy`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn summer_balmy_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::SummerBalmyData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Summer(Summer {
            substate: SummerStates::Balmy(SummerBalmy { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Summer::Scorching`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn summer_scorching_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::SummerScorchingData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Summer(Summer {
            substate: SummerStates::Scorching(SummerScorching { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Autumn`, if it is active (also while one of its substates is).
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn autumn_data_mut<A: IPlantFsmActions>(fsm: &mut PlantFsm<A>) -> Option<&mut A::AutumnData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Autumn(Autumn { data, .. })) => Some(data),
        _ => None,
    }
}

/// The data of `Autumn::Crisp`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn autumn_crisp_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::AutumnCrispData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Autumn(Autumn {
            substate: AutumnStates::Crisp(AutumnCrisp { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// The data of `Autumn::Pleasant`, if it is active.
/// Changes the data only, never which state is active.
#[allow(dead_code)] // a caller changes the data of some states only
pub fn autumn_pleasant_data_mut<A: IPlantFsmActions>(
    fsm: &mut PlantFsm<A>,
) -> Option<&mut A::AutumnPleasantData> {
    match &mut fsm.0.state {
        PlantFsmRegion::Active(PlantFsmStates::Autumn(Autumn {
            substate: AutumnStates::Pleasant(AutumnPleasant { data }),
            ..
        })) => Some(data),
        _ => None,
    }
}

/// Returns the shared context, without access to the actions
pub fn context<A: IPlantFsmActions>(fsm: &PlantFsm<A>) -> &A::Context {
    fsm.0.actions.as_ref()
}

impl<A> PlantFsm<A>
where
    A: IPlantFsmActions,
{
    /// Triggers a `TemperatureRises` event
    pub fn temperature_rises(
        &mut self,
        params: <A as IPlantFsmEventParams>::TemperatureRisesParams,
    ) -> PlantFsmEventOutcome {
        self.0
            .run_event_loop(PlantFsmEvent::TemperatureRises(params))
    }

    /// Triggers a `TemperatureDrops` event
    pub fn temperature_drops(
        &mut self,
        params: <A as IPlantFsmEventParams>::TemperatureDropsParams,
    ) -> PlantFsmEventOutcome {
        self.0
            .run_event_loop(PlantFsmEvent::TemperatureDrops(params))
    }

    /// Triggers a `TimeAdvances` event
    pub fn time_advances(
        &mut self,
        params: <A as IPlantFsmEventParams>::TimeAdvancesParams,
    ) -> PlantFsmEventOutcome {
        self.0.run_event_loop(PlantFsmEvent::TimeAdvances(params))
    }
}

// ======================= Internals =======================

enum PlantFsmEvent<T: IPlantFsmActions> {
    TemperatureRises(T::TemperatureRisesParams),
    TemperatureDrops(T::TemperatureDropsParams),
    TimeAdvances(T::TimeAdvancesParams),
}

impl<A> std::fmt::Display for PlantFsmEvent<A>
where
    A: IPlantFsmActions,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            PlantFsmEvent::TemperatureRises(_) => "TemperatureRises",
            PlantFsmEvent::TemperatureDrops(_) => "TemperatureDrops",
            PlantFsmEvent::TimeAdvances(_) => "TimeAdvances",
        };

        write!(f, "{}", name)
    }
}

// An entry of the event queue. The completion is kept apart from the diagram's events, so it
// can't clash with an event called `Completion`.
enum PlantFsmQueued<A: IPlantFsmActions> {
    // The active state has been entered, its direct transitions are due
    Completion,
    // A deferred event
    Event(PlantFsmEvent<A>),
}

// A region is either in one of its states or has reached its final state. The machine is the
// top-level region; composite states with orthogonal regions would hold one per region. Kept
// apart from the diagram's states, so `Final` can't clash with a state name. With the state
// changed in place, `Final` only ever means "ended", never "a transition is in progress".
enum PlantFsmRegion<S> {
    Active(S),
    // The region has ended (`--> [*]`), none in this diagram
    #[allow(dead_code)]
    Final,
}

// What one transition step did. The state itself stays in the machine.
#[derive(PartialEq)]
enum PlantFsmTransitionOutcome {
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

struct PlantFsmInner<A: IPlantFsmActions> {
    actions: A,
    state: PlantFsmRegion<PlantFsmStates<A>>,
    // Events waiting to be processed: a `Completion` at the front, owed since the last commit,
    // then the deferred events.
    events: std::collections::VecDeque<PlantFsmQueued<A>>,
}

// Called at every commit, in the same step: the entered state's direct transitions are due.
// Idempotent, so a chain of direct transitions keeps a single completion.
fn owe_completion<A: IPlantFsmActions>(events: &mut std::collections::VecDeque<PlantFsmQueued<A>>) {
    if !matches!(events.front(), Some(PlantFsmQueued::Completion)) {
        events.push_front(PlantFsmQueued::Completion);
    }
}

impl<A> PlantFsmInner<A>
where
    A: IPlantFsmActions,
{
    fn start(actions: A, winter_data: A::WinterData) -> Self {
        let mut fsm = Self {
            actions,
            state: PlantFsmRegion::Active(PlantFsmStates::Winter(Winter::new(winter_data))),
            events: std::collections::VecDeque::from([PlantFsmQueued::Completion]),
        };
        if let PlantFsmRegion::Active(state) = &mut fsm.state {
            state.enter(&mut fsm.actions);
        }
        fsm.complete();
        fsm
    }

    // --- Events ---

    // Processes the event, then the events deferred before it, taken one at a time. Returns the
    // outcome of `event` itself.
    fn run_event_loop(&mut self, event: PlantFsmEvent<A>) -> PlantFsmEventOutcome {
        self.complete();
        let deferred = self.events.len();
        let outcome = self.process_event(event);
        for _ in 0..deferred {
            // A completion is always handled right after its commit, so only events are left
            let Some(PlantFsmQueued::Event(event)) = self.events.pop_front() else {
                break;
            };
            self.process_event(event);
        }
        outcome
    }

    fn process_event(&mut self, event: PlantFsmEvent<A>) -> PlantFsmEventOutcome {
        let Some(event) = self.try_defer_event(event) else {
            return PlantFsmEventOutcome::Deferred;
        };
        let (from, event_name) = (self.current(), event.to_string());
        let outcome = self.transition(event);
        if outcome == PlantFsmTransitionOutcome::Changed {
            debug!("PlantFsm: {} -[{}]-> {}", from, event_name, self.current());
            self.complete();
        }
        match outcome {
            PlantFsmTransitionOutcome::Unhandled => PlantFsmEventOutcome::Discarded,
            _ => PlantFsmEventOutcome::Handled,
        }
    }

    fn try_defer_event(&mut self, event: PlantFsmEvent<A>) -> Option<PlantFsmEvent<A>> {
        let PlantFsmRegion::Active(state) = &self.state else {
            return Some(event);
        };
        if Self::defer_event(state, &event) {
            debug!("PlantFsm: deferring event {}", event);
            self.events.push_back(PlantFsmQueued::Event(event));
            None
        } else {
            Some(event)
        }
    }

    fn defer_event(state: &PlantFsmStates<A>, event: &PlantFsmEvent<A>) -> bool {
        matches!(
            (state, event),
            (
                PlantFsmStates::Winter(Winter {
                    substate: WinterStates::ArcticBlast(_),
                    ..
                }),
                PlantFsmEvent::TemperatureRises(_)
            )
        )
    }

    // Transitions based on an event, on the state in place. Arms of substates come before those of
    // their composite state, so an event not handled by (or guarded out in) a substate falls
    // through to its parent. Within a state guarded transitions come first, an unguarded one is the
    // default.
    // Steps of an external transition, the commit being the only change of the active state:
    // 1. guard (in the match guard), 2. action (creating the target's data), 3. exit actions,
    // 4. commit: replace the exited part with the target built by `new` and owe its completion,
    // 5. entry actions.
    #[allow(unused_variables)]
    fn transition(&mut self, event: PlantFsmEvent<A>) -> PlantFsmTransitionOutcome {
        use PlantFsmEvent as E;
        use PlantFsmStates as S;
        use PlantFsmTransitionOutcome as O;
        let PlantFsmRegion::Active(state) = &mut self.state else {
            return O::Unhandled;
        };
        let (actions, events) = (&mut self.actions, &mut self.events);
        match (&mut *state, event) {
            // Winter::Freezing -> Winter::Mild: no action -> Default data
            (
                S::Winter(Winter {
                    data: winter_data,
                    substate: substate @ WinterStates::Freezing(_),
                }),
                E::TemperatureRises(params),
            ) => {
                substate.exit(actions, winter_data);
                *substate = WinterStates::Mild(WinterMild::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, winter_data);
                O::Changed
            }
            // Winter::Mild -> Winter::Freezing: no action -> Default data
            (
                S::Winter(Winter {
                    data: winter_data,
                    substate: substate @ WinterStates::Mild(_),
                }),
                E::TemperatureDrops(params),
            ) => {
                substate.exit(actions, winter_data);
                *substate = WinterStates::Freezing(WinterFreezing::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, winter_data);
                O::Changed
            }
            // Winter -> Spring: no action -> Default data
            (S::Winter(winter), E::TimeAdvances(params)) if actions.enough_time_passed(&params) => {
                winter.exit(actions);
                *state = S::Spring(Spring::new(Default::default()));
                owe_completion(events);
                state.enter(actions);
                O::Changed
            }

            // Spring::Brisk -> Spring::Temperate: no action -> Default data
            (
                S::Spring(Spring {
                    data: spring_data,
                    substate: substate @ SpringStates::Brisk(_),
                }),
                E::TemperatureRises(params),
            ) => {
                substate.exit(actions, spring_data);
                *substate = SpringStates::Temperate(SpringTemperate::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, spring_data);
                O::Changed
            }
            // Spring::Temperate -> Spring::Brisk: no action -> Default data
            (
                S::Spring(Spring {
                    data: spring_data,
                    substate: substate @ SpringStates::Temperate(_),
                }),
                E::TemperatureDrops(params),
            ) => {
                substate.exit(actions, spring_data);
                *substate = SpringStates::Brisk(SpringBrisk::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, spring_data);
                O::Changed
            }
            // Spring -> Summer: the action creates Summer's data
            (S::Spring(spring), E::TimeAdvances(params)) if actions.enough_time_passed(&params) => {
                let summer_new = actions.start_blooming(&mut spring.data, params);
                spring.exit(actions);
                *state = S::Summer(Summer::new(summer_new));
                owe_completion(events);
                state.enter(actions);
                O::Changed
            }

            // Summer::Balmy -> Summer::Scorching: no action -> Default data
            (
                S::Summer(Summer {
                    data: summer_data,
                    substate: substate @ SummerStates::Balmy(_),
                }),
                E::TemperatureRises(params),
            ) => {
                substate.exit(actions, summer_data);
                *substate = SummerStates::Scorching(SummerScorching::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, summer_data);
                O::Changed
            }
            // Summer::Scorching: internal transition, doesn't leave the state
            (
                S::Summer(Summer {
                    data: summer_data,
                    substate: SummerStates::Scorching(scorching),
                }),
                E::TemperatureRises(params),
            ) => {
                actions.spontaneous_combustion(summer_data, &mut scorching.data, params);
                O::Internal
            }
            // Summer::Scorching -> Summer::Balmy: no action -> Default data
            (
                S::Summer(Summer {
                    data: summer_data,
                    substate: substate @ SummerStates::Scorching(_),
                }),
                E::TemperatureDrops(params),
            ) => {
                substate.exit(actions, summer_data);
                *substate = SummerStates::Balmy(SummerBalmy::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, summer_data);
                O::Changed
            }
            // Summer -> Autumn: the action creates Autumn's data
            (S::Summer(summer), E::TimeAdvances(params)) if actions.enough_time_passed(&params) => {
                let autumn_new = actions.ripen_fruit(&mut summer.data, params);
                summer.exit(actions);
                *state = S::Autumn(Autumn::new(autumn_new));
                owe_completion(events);
                state.enter(actions);
                O::Changed
            }

            // Autumn::Crisp -> Autumn::Pleasant: no action -> Default data
            (
                S::Autumn(Autumn {
                    data: autumn_data,
                    substate: substate @ AutumnStates::Crisp(_),
                }),
                E::TemperatureRises(params),
            ) => {
                substate.exit(actions, autumn_data);
                *substate = AutumnStates::Pleasant(AutumnPleasant::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, autumn_data);
                O::Changed
            }
            // Autumn::Pleasant -> Autumn::Crisp: no action -> Default data
            (
                S::Autumn(Autumn {
                    data: autumn_data,
                    substate: substate @ AutumnStates::Pleasant(_),
                }),
                E::TemperatureDrops(params),
            ) => {
                substate.exit(actions, autumn_data);
                *substate = AutumnStates::Crisp(AutumnCrisp::new(Default::default()));
                owe_completion(events);
                substate.enter(actions, autumn_data);
                O::Changed
            }
            // Autumn -> Winter: the action creates Winter's data
            (S::Autumn(autumn), E::TimeAdvances(params)) if actions.enough_time_passed(&params) => {
                let winter_new = actions.drop_petals(&mut autumn.data, params);
                autumn.exit(actions);
                *state = S::Winter(Winter::new(winter_new));
                owe_completion(events);
                state.enter(actions);
                O::Changed
            }

            _ => O::Unhandled,
        }
    }

    // --- Direct transitions ---

    // Handles the completion at the front of the queue: takes the direct transitions of the active
    // state, one after another. The completion is removed once none is taken.
    fn complete(&mut self) {
        while matches!(self.events.front(), Some(PlantFsmQueued::Completion)) {
            let from = self.current();
            if self.direct_transition() {
                debug!("PlantFsm: {} -[direct]-> {}", from, self.current());
            } else {
                self.events.pop_front();
            }
        }
    }

    // Direct transitions of the innermost active state, not based on an event. Returns whether one
    // was taken. Same steps as `transition`.
    fn direct_transition(&mut self) -> bool {
        let PlantFsmRegion::Active(state) = &mut self.state else {
            return false;
        };
        let (actions, events) = (&mut self.actions, &mut self.events);
        match state {
            PlantFsmStates::Winter(Winter {
                data: winter_data,
                substate,
            }) => match substate {
                WinterStates::Freezing(freezing)
                    if actions.has_very_cold_weather(winter_data, &freezing.data) =>
                {
                    let winter_arctic_blast_new =
                        actions.start_blizzard(winter_data, &mut freezing.data);
                    freezing.exit(actions, winter_data);
                    *substate =
                        WinterStates::ArcticBlast(WinterArcticBlast::new(winter_arctic_blast_new));
                    owe_completion(events);
                    substate.enter(actions, winter_data);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    // Name of the active state for logging
    fn current(&self) -> String {
        match &self.state {
            PlantFsmRegion::Active(state) => state.id().to_string(),
            PlantFsmRegion::Final => "[*]".to_string(),
        }
    }
}

#[cfg(test)]
mod test {
    use mockall::{Sequence, mock, predicate};

    use super::{
        Autumn, AutumnCrisp, AutumnStates, IPlantFsmActions, IPlantFsmData, IPlantFsmEventParams,
        NoEventData, PlantFsmState, PlantFsmStates, Spring, SpringBrisk, SpringStates, Summer,
        SummerBalmy, SummerScorching, SummerStates, Winter, WinterFreezing, WinterStates,
    };

    mock! {
        PlantFsmActions {}
        impl IPlantFsmData for PlantFsmActions {
            type Context = u32;
            type WinterData = u32;
            type WinterFreezingData = u32;
            type WinterMildData = u32;
            type WinterArcticBlastData = u32;
            type SpringData = u32;
            type SpringBriskData = u32;
            type SpringTemperateData = u32;
            type SummerData = u32;
            type SummerBalmyData = u32;
            type SummerScorchingData = u32;
            type AutumnData = u32;
            type AutumnCrispData = u32;
            type AutumnPleasantData = u32;
        }
        impl AsRef<u32> for PlantFsmActions {
            fn as_ref(&self) -> &u32;
        }
        impl IPlantFsmActions for PlantFsmActions {
            fn start_blooming(&mut self, spring: &mut u32, params: u32) -> u32;
            fn ripen_fruit(&mut self, summer: &mut u32, params: u32) -> u32;
            fn drop_petals(&mut self, autumn: &mut u32, params: u32) -> u32;
            fn spontaneous_combustion(&mut self, summer: &mut u32, scorching: &mut u32, params: NoEventData);
            fn start_blizzard(&mut self, winter: &mut u32, freezing: &mut u32) -> u32;
            fn start_heat_wave(&mut self, summer: &mut u32, scorching: &mut u32);
            fn winter_is_coming(&mut self, winter: &mut u32);
            fn end_heat_wave(&mut self, summer: &mut u32, scorching: &mut u32);
            fn enough_time_passed(&self, event: &u32) -> bool;
            fn has_very_cold_weather(&self, winter: &u32, freezing: &u32) -> bool;
        }
    }

    impl IPlantFsmEventParams for MockPlantFsmActions {
        type TemperatureRisesParams = NoEventData;
        type TemperatureDropsParams = NoEventData;
        type TimeAdvancesParams = u32;
    }

    #[test]
    fn type_macros_default_omitted_types() {
        struct Actions;
        impl IPlantFsmEventParams for Actions {
            super::event_params! { type TimeAdvancesParams = u8; }
        }
        impl IPlantFsmData for Actions {
            super::data_types! {
                type WinterData = u32;
                type Context = i64;
            }
        }

        let _: <Actions as IPlantFsmEventParams>::TimeAdvancesParams = 0u8;
        let _: <Actions as IPlantFsmEventParams>::TemperatureRisesParams = ();
        let _: <Actions as IPlantFsmData>::Context = 0i64;
        let _: <Actions as IPlantFsmData>::WinterData = 0u32;
        let _: <Actions as IPlantFsmData>::SpringData = ();
    }

    fn setup() -> MockPlantFsmActions {
        let _ = stderrlog::new().verbosity(log::Level::Debug).init();
        MockPlantFsmActions::new()
    }

    #[test]
    fn test_transitions() {
        let time = 42;
        let mut actions = setup();

        actions
            .expect_enough_time_passed()
            .returning(|_| true)
            .times(4);

        actions
            .expect_start_blooming()
            .returning(|_, _| 0)
            .with(predicate::always(), predicate::eq(time))
            .times(1);
        actions.expect_ripen_fruit().returning(|_, _| 0).times(1);
        actions.expect_drop_petals().returning(|_, _| 0).times(1);
        // Called twice: once on init (entering Winter::Freezing), once when returning from Autumn
        actions.expect_winter_is_coming().returning(|_| ()).times(2);
        actions
            .expect_has_very_cold_weather()
            .returning(|_, _| false);

        let mut fsm = super::start_default(actions);
        fsm.temperature_rises(());
        fsm.time_advances(time);
        fsm.time_advances(time);
        fsm.temperature_drops(());
        fsm.time_advances(time);
        fsm.time_advances(time);
        assert_eq!(
            super::state_of(&fsm).map(PlantFsmStates::id),
            Some(PlantFsmState::WinterFreezing)
        );
    }

    #[test]
    fn test_deferred_event_fires_after_state_change() {
        let mut actions = setup();

        // Enter ArcticBlast: cold weather guard triggers direct transition
        actions
            .expect_has_very_cold_weather()
            .returning(|_, _| true)
            .times(1);
        actions.expect_start_blizzard().returning(|_, _| 0).times(1);
        actions.expect_winter_is_coming().returning(|_| ()).times(1);

        // TimeAdvances will trigger Winter→Spring (guard passes)
        actions
            .expect_enough_time_passed()
            .returning(|_| true)
            .times(1);

        // No other actions expected
        actions.expect_start_blooming().never();
        actions.expect_ripen_fruit().never();
        actions.expect_drop_petals().never();
        actions.expect_spontaneous_combustion().never();
        actions.expect_start_heat_wave().never();
        actions.expect_end_heat_wave().never();

        let mut fsm = super::start_default(actions);
        assert_eq!(
            super::state_of(&fsm).map(PlantFsmStates::id),
            Some(PlantFsmState::WinterArcticBlast)
        );

        // Defer TemperatureRises while in ArcticBlast
        fsm.temperature_rises(());
        assert_eq!(
            super::state_of(&fsm).map(PlantFsmStates::id),
            Some(PlantFsmState::WinterArcticBlast)
        );
        assert_eq!(fsm.0.events.len(), 1, "Event should be deferred, not lost");

        // TimeAdvances transitions Winter→Spring::Brisk
        // Then deferred TemperatureRises fires: Brisk→Temperate
        fsm.time_advances(42);
        assert_eq!(
            super::state_of(&fsm).map(PlantFsmStates::id),
            Some(PlantFsmState::SpringTemperate),
            "Deferred TemperatureRises should have fired in Spring::Brisk"
        );
        assert_eq!(fsm.0.events.len(), 0, "Deferred event should be consumed");
    }

    #[test]
    fn test_substate_enter_exit_actions() {
        let time = 42;
        let mut actions = setup();
        actions
            .expect_enough_time_passed()
            .returning(|_| true)
            .times(2);

        // Called once on init (entering Winter::Freezing)
        actions.expect_winter_is_coming().returning(|_| ()).times(1);
        actions
            .expect_has_very_cold_weather()
            .returning(|_, _| false);
        actions.expect_start_blooming().returning(|_, _| 0).times(1);
        actions
            .expect_start_heat_wave()
            .returning(|_, _| ())
            .times(1);
        actions.expect_end_heat_wave().returning(|_, _| ()).times(1);

        let mut fsm = super::start_default(actions);
        // To Summer
        fsm.time_advances(time);
        fsm.time_advances(time);
        // To/Out Scorching
        fsm.temperature_rises(());
        fsm.temperature_drops(());
    }

    #[test]
    fn test_state_data_mut() {
        let mut actions = setup();
        actions.expect_as_ref().return_const(42u32);
        actions
            .expect_winter_is_coming()
            .returning(|winter| *winter += 1);
        // The guard of `Freezing` runs on each entry: first with the data from `start`, then
        // with the data changed from outside
        let mut entries = Sequence::new();
        actions
            .expect_has_very_cold_weather()
            .withf(|winter, _| *winter == 6)
            .times(1)
            .in_sequence(&mut entries)
            .returning(|_, _| false);
        actions
            .expect_has_very_cold_weather()
            .withf(|winter, _| *winter == 20)
            .times(1)
            .in_sequence(&mut entries)
            .returning(|_, _| false);

        let mut fsm = super::start(actions, 5);

        // A composite's data is reachable while one of its substates is active
        *super::winter_data_mut(&mut fsm).unwrap() = 20;
        *super::winter_freezing_data_mut(&mut fsm).unwrap() = 3;
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Winter(Winter {
                data: 20,
                substate: WinterStates::Freezing(WinterFreezing { data: 3 })
            }))
        ));
        // Inactive states have no data
        assert!(super::winter_mild_data_mut(&mut fsm).is_none());
        assert!(super::spring_data_mut(&mut fsm).is_none());

        // Freezing -> Mild -> Freezing: the guard sees the changed data
        fsm.temperature_rises(());
        fsm.temperature_drops(());
    }

    #[test]
    fn test_state_data() {
        let mut actions = setup();
        actions.expect_enough_time_passed().returning(|_| true);
        actions.expect_as_ref().return_const(42u32);

        // Initial state data is passed to start, entry actions get it
        actions
            .expect_winter_is_coming()
            .returning(|winter| *winter += 1);
        // Guards get the data of their state and its superstates
        actions
            .expect_has_very_cold_weather()
            .withf(|winter, freezing| (*winter == 6 || *winter == 8) && *freezing == 0)
            .returning(|_, _| false);
        // Transition actions get the source's data and create the target's
        actions
            .expect_start_blooming()
            .withf(|spring, _| *spring == 0)
            .returning(|_, _| 0);
        // Substate actions get their parent's and their own data
        actions
            .expect_start_heat_wave()
            .returning(|_, scorching| *scorching += 1);
        actions
            .expect_spontaneous_combustion()
            .returning(|_, scorching, _| *scorching += 10);
        actions
            .expect_end_heat_wave()
            .returning(|summer, scorching| *summer += *scorching);
        actions
            .expect_ripen_fruit()
            .withf(|summer, _| *summer == 11)
            .returning(|_, _| 3);
        actions
            .expect_drop_petals()
            .withf(|autumn, _| *autumn == 3)
            .returning(|_, _| 7);

        let mut fsm = super::start(actions, 5);
        assert_eq!(super::context(&fsm), &42);
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Winter(Winter {
                data: 6,
                substate: WinterStates::Freezing(WinterFreezing { data: 0 })
            }))
        ));

        // Winter -> Spring: no action, so Spring's data is Default
        fsm.time_advances(1);
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Spring(Spring {
                data: 0,
                substate: SpringStates::Brisk(SpringBrisk { data: 0 })
            }))
        ));

        // Spring -> Summer, Balmy -> Scorching (Default data), combustion
        fsm.time_advances(1);
        fsm.temperature_rises(());
        fsm.temperature_rises(());
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Summer(Summer {
                data: 0,
                substate: SummerStates::Scorching(SummerScorching { data: 11 })
            }))
        ));

        // Scorching -> Balmy: the substate's data is dropped, the parent's survives
        fsm.temperature_drops(());
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Summer(Summer {
                data: 11,
                substate: SummerStates::Balmy(SummerBalmy { data: 0 })
            }))
        ));

        // Summer -> Autumn: data created by ripen_fruit
        fsm.time_advances(1);
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Autumn(Autumn {
                data: 3,
                substate: AutumnStates::Crisp(AutumnCrisp { data: 0 })
            }))
        ));

        // Autumn -> Winter: new Winter data from drop_petals
        fsm.time_advances(1);
        assert!(matches!(
            super::state_of(&fsm),
            Some(PlantFsmStates::Winter(Winter {
                data: 8,
                substate: WinterStates::Freezing(WinterFreezing { data: 0 })
            }))
        ));
    }
}
