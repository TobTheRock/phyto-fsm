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

// Every state enters and exits itself, getting the data of its enclosing states, outermost first:
// - `enter` takes the state's data, runs its entry action and enters its initial substate (with
//   `Default` data)
// - `exit` exits the active substate first, runs the exit action and drops the data
// The states enums only dispatch `exit` to the active state.
#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> PlantFsmStates<A> {
    fn exit(self, actions: &mut A) {
        match self {
            Self::Winter(state) => state.exit(actions),
            Self::Spring(state) => state.exit(actions),
            Self::Summer(state) => state.exit(actions),
            Self::Autumn(state) => state.exit(actions),
        }
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> Winter<A> {
    fn enter(actions: &mut A, mut data: A::WinterData) -> Self {
        actions.winter_is_coming(&mut data);
        let substate = WinterStates::Freezing(WinterFreezing::enter(
            actions,
            &mut data,
            Default::default(),
        ));
        Self { data, substate }
    }

    fn exit(self, actions: &mut A) {
        let Self { mut data, substate } = self;
        substate.exit(actions, &mut data);
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> WinterStates<A> {
    fn exit(self, actions: &mut A, winter_data: &mut A::WinterData) {
        match self {
            Self::Freezing(state) => state.exit(actions, winter_data),
            Self::Mild(state) => state.exit(actions, winter_data),
            Self::ArcticBlast(state) => state.exit(actions, winter_data),
        }
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> WinterFreezing<A> {
    fn enter(
        actions: &mut A,
        winter_data: &mut A::WinterData,
        mut data: A::WinterFreezingData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, winter_data: &mut A::WinterData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> WinterMild<A> {
    fn enter(
        actions: &mut A,
        winter_data: &mut A::WinterData,
        mut data: A::WinterMildData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, winter_data: &mut A::WinterData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> WinterArcticBlast<A> {
    fn enter(
        actions: &mut A,
        winter_data: &mut A::WinterData,
        mut data: A::WinterArcticBlastData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, winter_data: &mut A::WinterData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> Spring<A> {
    fn enter(actions: &mut A, mut data: A::SpringData) -> Self {
        let substate =
            SpringStates::Brisk(SpringBrisk::enter(actions, &mut data, Default::default()));
        Self { data, substate }
    }

    fn exit(self, actions: &mut A) {
        let Self { mut data, substate } = self;
        substate.exit(actions, &mut data);
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> SpringStates<A> {
    fn exit(self, actions: &mut A, spring_data: &mut A::SpringData) {
        match self {
            Self::Brisk(state) => state.exit(actions, spring_data),
            Self::Temperate(state) => state.exit(actions, spring_data),
        }
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> SpringBrisk<A> {
    fn enter(
        actions: &mut A,
        spring_data: &mut A::SpringData,
        mut data: A::SpringBriskData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, spring_data: &mut A::SpringData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> SpringTemperate<A> {
    fn enter(
        actions: &mut A,
        spring_data: &mut A::SpringData,
        mut data: A::SpringTemperateData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, spring_data: &mut A::SpringData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> Summer<A> {
    fn enter(actions: &mut A, mut data: A::SummerData) -> Self {
        let substate =
            SummerStates::Balmy(SummerBalmy::enter(actions, &mut data, Default::default()));
        Self { data, substate }
    }

    fn exit(self, actions: &mut A) {
        let Self { mut data, substate } = self;
        substate.exit(actions, &mut data);
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> SummerStates<A> {
    fn exit(self, actions: &mut A, summer_data: &mut A::SummerData) {
        match self {
            Self::Balmy(state) => state.exit(actions, summer_data),
            Self::Scorching(state) => state.exit(actions, summer_data),
        }
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> SummerBalmy<A> {
    fn enter(
        actions: &mut A,
        summer_data: &mut A::SummerData,
        mut data: A::SummerBalmyData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, summer_data: &mut A::SummerData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> SummerScorching<A> {
    fn enter(
        actions: &mut A,
        summer_data: &mut A::SummerData,
        mut data: A::SummerScorchingData,
    ) -> Self {
        actions.start_heat_wave(summer_data, &mut data);
        Self { data }
    }

    fn exit(self, actions: &mut A, summer_data: &mut A::SummerData) {
        let Self { mut data } = self;
        actions.end_heat_wave(summer_data, &mut data);
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> Autumn<A> {
    fn enter(actions: &mut A, mut data: A::AutumnData) -> Self {
        let substate =
            AutumnStates::Crisp(AutumnCrisp::enter(actions, &mut data, Default::default()));
        Self { data, substate }
    }

    fn exit(self, actions: &mut A) {
        let Self { mut data, substate } = self;
        substate.exit(actions, &mut data);
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> AutumnStates<A> {
    fn exit(self, actions: &mut A, autumn_data: &mut A::AutumnData) {
        match self {
            Self::Crisp(state) => state.exit(actions, autumn_data),
            Self::Pleasant(state) => state.exit(actions, autumn_data),
        }
    }
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> AutumnCrisp<A> {
    fn enter(
        actions: &mut A,
        autumn_data: &mut A::AutumnData,
        mut data: A::AutumnCrispData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, autumn_data: &mut A::AutumnData) {}
}

#[allow(unused_variables, unused_mut, dead_code)]
impl<A: IPlantFsmActions> AutumnPleasant<A> {
    fn enter(
        actions: &mut A,
        autumn_data: &mut A::AutumnData,
        mut data: A::AutumnPleasantData,
    ) -> Self {
        Self { data }
    }

    fn exit(self, actions: &mut A, autumn_data: &mut A::AutumnData) {}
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
    ) {
        self.0
            .run_event_loop(PlantFsmEvent::TemperatureRises(params));
    }

    /// Triggers a `TemperatureDrops` event
    pub fn temperature_drops(
        &mut self,
        params: <A as IPlantFsmEventParams>::TemperatureDropsParams,
    ) {
        self.0
            .run_event_loop(PlantFsmEvent::TemperatureDrops(params));
    }

    /// Triggers a `TimeAdvances` event
    pub fn time_advances(&mut self, params: <A as IPlantFsmEventParams>::TimeAdvancesParams) {
        self.0.run_event_loop(PlantFsmEvent::TimeAdvances(params));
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

// A region is either in one of its states or has reached its final state. The machine is the
// top-level region; composite states with orthogonal regions would hold one per region. Kept
// apart from the diagram's states, so `Final` can't clash with a state name.
enum PlantFsmRegion<S> {
    Active(S),
    // The region has ended (`--> [*]`). For the machine, this is also the placeholder while a
    // transition is in progress.
    Final,
}

// Outcome of handling an event: the state is moved through the handler and handed back.
#[allow(dead_code)]
enum PlantFsmOutcome<A: IPlantFsmActions> {
    // ignored or internal transition
    Unchanged(PlantFsmStates<A>),
    // external transition, may enable direct transitions
    Changed(PlantFsmStates<A>),
    // the machine reached its final state (none in this diagram)
    Ended,
}

struct PlantFsmInner<A: IPlantFsmActions> {
    actions: A,
    state: PlantFsmRegion<PlantFsmStates<A>>,
    // This member is only generated when the FSM contains deferred events
    deferred_events: std::collections::VecDeque<PlantFsmEvent<A>>,
}

impl<A> PlantFsmInner<A>
where
    A: IPlantFsmActions,
{
    fn start(mut actions: A, winter_data: A::WinterData) -> Self {
        let state = PlantFsmStates::Winter(Winter::enter(&mut actions, winter_data));
        let mut fsm = Self {
            actions,
            state: PlantFsmRegion::Active(state),
            deferred_events: std::collections::VecDeque::new(),
        };

        fsm.try_direct_transition();
        fsm
    }

    // --- Events ---

    fn run_event_loop(&mut self, event: PlantFsmEvent<A>) {
        let pending = std::mem::take(&mut self.deferred_events);

        std::iter::once(event).chain(pending).for_each(|event| {
            self.process_event(event);
        });
    }

    fn process_event(&mut self, event: PlantFsmEvent<A>) {
        let Some(event) = self.try_defer_event(event) else {
            return;
        };
        if self.try_event_based_transition(event) {
            self.try_direct_transition();
        }
    }

    // Only generated if the FSM contains deferred events
    fn try_defer_event(&mut self, event: PlantFsmEvent<A>) -> Option<PlantFsmEvent<A>> {
        let PlantFsmRegion::Active(state) = &self.state else {
            return Some(event);
        };
        if Self::defer_event(state, &event) {
            debug!("PlantFsm: deferring event {}", event);
            self.deferred_events.push_back(event);
            None
        } else {
            Some(event)
        }
    }

    // Only generated if the FSM contains deferred events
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

    fn try_event_based_transition(&mut self, event: PlantFsmEvent<A>) -> bool {
        let Some(state) = self.take_state() else {
            return false;
        };
        let (from, event_name) = (state.id(), event.to_string());
        let outcome = Self::transition(&mut self.actions, state, event);
        let changed = self.apply(outcome);
        if changed {
            debug!("PlantFsm: {} -[{}]-> {}", from, event_name, self.current());
        }
        changed
    }

    // Transitions based on an event. Arms of substates come before those of their composite
    // state, so an event not handled by (or guarded out in) a substate falls through to its parent.
    // Within a state guarded transitions come first, an unguarded one is the default.
    // Order within a transition: guard, action (creating the target's data), exit, enter.
    #[allow(unused_variables, unused_mut)]
    fn transition(
        actions: &mut A,
        state: PlantFsmStates<A>,
        event: PlantFsmEvent<A>,
    ) -> PlantFsmOutcome<A> {
        use PlantFsmEvent as E;
        use PlantFsmOutcome as O;
        use PlantFsmStates as S;
        match (state, event) {
            // Winter::Freezing, Winter::Mild: no action -> Default data
            (
                S::Winter(Winter {
                    data: mut winter_data,
                    substate:
                        WinterStates::Freezing(WinterFreezing {
                            data: mut winter_freezing_data,
                        }),
                }),
                E::TemperatureRises(params),
            ) => {
                WinterStates::Freezing(WinterFreezing {
                    data: winter_freezing_data,
                })
                .exit(actions, &mut winter_data);
                let entered = WinterMild::enter(actions, &mut winter_data, Default::default());
                O::Changed(S::Winter(Winter {
                    data: winter_data,
                    substate: WinterStates::Mild(entered),
                }))
            }
            (
                S::Winter(Winter {
                    data: mut winter_data,
                    substate:
                        WinterStates::Mild(WinterMild {
                            data: mut winter_mild_data,
                        }),
                }),
                E::TemperatureDrops(params),
            ) => {
                WinterStates::Mild(WinterMild {
                    data: winter_mild_data,
                })
                .exit(actions, &mut winter_data);
                let entered = WinterFreezing::enter(actions, &mut winter_data, Default::default());
                O::Changed(S::Winter(Winter {
                    data: winter_data,
                    substate: WinterStates::Freezing(entered),
                }))
            }
            // Winter: no action into Spring -> Default data
            (
                S::Winter(Winter {
                    data: mut winter_data,
                    substate: mut winter_sub,
                }),
                E::TimeAdvances(params),
            ) if actions.enough_time_passed(&params) => {
                PlantFsmStates::Winter(Winter {
                    data: winter_data,
                    substate: winter_sub,
                })
                .exit(actions);
                let entered = Spring::enter(actions, Default::default());
                O::Changed(S::Spring(entered))
            }

            // Spring::Brisk, Spring::Temperate
            (
                S::Spring(Spring {
                    data: mut spring_data,
                    substate:
                        SpringStates::Brisk(SpringBrisk {
                            data: mut spring_brisk_data,
                        }),
                }),
                E::TemperatureRises(params),
            ) => {
                SpringStates::Brisk(SpringBrisk {
                    data: spring_brisk_data,
                })
                .exit(actions, &mut spring_data);
                let entered = SpringTemperate::enter(actions, &mut spring_data, Default::default());
                O::Changed(S::Spring(Spring {
                    data: spring_data,
                    substate: SpringStates::Temperate(entered),
                }))
            }
            (
                S::Spring(Spring {
                    data: mut spring_data,
                    substate:
                        SpringStates::Temperate(SpringTemperate {
                            data: mut spring_temperate_data,
                        }),
                }),
                E::TemperatureDrops(params),
            ) => {
                SpringStates::Temperate(SpringTemperate {
                    data: spring_temperate_data,
                })
                .exit(actions, &mut spring_data);
                let entered = SpringBrisk::enter(actions, &mut spring_data, Default::default());
                O::Changed(S::Spring(Spring {
                    data: spring_data,
                    substate: SpringStates::Brisk(entered),
                }))
            }
            // Spring: the action creates Summer's data
            (
                S::Spring(Spring {
                    data: mut spring_data,
                    substate: mut spring_sub,
                }),
                E::TimeAdvances(params),
            ) if actions.enough_time_passed(&params) => {
                let summer_new = actions.start_blooming(&mut spring_data, params);
                PlantFsmStates::Spring(Spring {
                    data: spring_data,
                    substate: spring_sub,
                })
                .exit(actions);
                let entered = Summer::enter(actions, summer_new);
                O::Changed(S::Summer(entered))
            }

            // Summer::Balmy
            (
                S::Summer(Summer {
                    data: mut summer_data,
                    substate:
                        SummerStates::Balmy(SummerBalmy {
                            data: mut summer_balmy_data,
                        }),
                }),
                E::TemperatureRises(params),
            ) => {
                SummerStates::Balmy(SummerBalmy {
                    data: summer_balmy_data,
                })
                .exit(actions, &mut summer_data);
                let entered = SummerScorching::enter(actions, &mut summer_data, Default::default());
                O::Changed(S::Summer(Summer {
                    data: summer_data,
                    substate: SummerStates::Scorching(entered),
                }))
            }
            // Summer::Scorching: internal transition first, it doesn't leave the state
            (
                S::Summer(Summer {
                    data: mut summer_data,
                    substate:
                        SummerStates::Scorching(SummerScorching {
                            data: mut summer_scorching_data,
                        }),
                }),
                E::TemperatureRises(params),
            ) => {
                actions.spontaneous_combustion(
                    &mut summer_data,
                    &mut summer_scorching_data,
                    params,
                );
                O::Unchanged(S::Summer(Summer {
                    data: summer_data,
                    substate: SummerStates::Scorching(SummerScorching {
                        data: summer_scorching_data,
                    }),
                }))
            }
            (
                S::Summer(Summer {
                    data: mut summer_data,
                    substate:
                        SummerStates::Scorching(SummerScorching {
                            data: mut summer_scorching_data,
                        }),
                }),
                E::TemperatureDrops(params),
            ) => {
                SummerStates::Scorching(SummerScorching {
                    data: summer_scorching_data,
                })
                .exit(actions, &mut summer_data);
                let entered = SummerBalmy::enter(actions, &mut summer_data, Default::default());
                O::Changed(S::Summer(Summer {
                    data: summer_data,
                    substate: SummerStates::Balmy(entered),
                }))
            }
            // Summer: the action creates Autumn's data
            (
                S::Summer(Summer {
                    data: mut summer_data,
                    substate: mut summer_sub,
                }),
                E::TimeAdvances(params),
            ) if actions.enough_time_passed(&params) => {
                let autumn_new = actions.ripen_fruit(&mut summer_data, params);
                PlantFsmStates::Summer(Summer {
                    data: summer_data,
                    substate: summer_sub,
                })
                .exit(actions);
                let entered = Autumn::enter(actions, autumn_new);
                O::Changed(S::Autumn(entered))
            }

            // Autumn::Crisp, Autumn::Pleasant
            (
                S::Autumn(Autumn {
                    data: mut autumn_data,
                    substate:
                        AutumnStates::Crisp(AutumnCrisp {
                            data: mut autumn_crisp_data,
                        }),
                }),
                E::TemperatureRises(params),
            ) => {
                AutumnStates::Crisp(AutumnCrisp {
                    data: autumn_crisp_data,
                })
                .exit(actions, &mut autumn_data);
                let entered = AutumnPleasant::enter(actions, &mut autumn_data, Default::default());
                O::Changed(S::Autumn(Autumn {
                    data: autumn_data,
                    substate: AutumnStates::Pleasant(entered),
                }))
            }
            (
                S::Autumn(Autumn {
                    data: mut autumn_data,
                    substate:
                        AutumnStates::Pleasant(AutumnPleasant {
                            data: mut autumn_pleasant_data,
                        }),
                }),
                E::TemperatureDrops(params),
            ) => {
                AutumnStates::Pleasant(AutumnPleasant {
                    data: autumn_pleasant_data,
                })
                .exit(actions, &mut autumn_data);
                let entered = AutumnCrisp::enter(actions, &mut autumn_data, Default::default());
                O::Changed(S::Autumn(Autumn {
                    data: autumn_data,
                    substate: AutumnStates::Crisp(entered),
                }))
            }
            // Autumn: the action creates Winter's data
            (
                S::Autumn(Autumn {
                    data: mut autumn_data,
                    substate: mut autumn_sub,
                }),
                E::TimeAdvances(params),
            ) if actions.enough_time_passed(&params) => {
                let winter_new = actions.drop_petals(&mut autumn_data, params);
                PlantFsmStates::Autumn(Autumn {
                    data: autumn_data,
                    substate: autumn_sub,
                })
                .exit(actions);
                let entered = Winter::enter(actions, winter_new);
                O::Changed(S::Winter(entered))
            }

            #[allow(unreachable_patterns)]
            (state, _) => O::Unchanged(state),
        }
    }

    // --- Direct transitions ---

    fn try_direct_transition(&mut self) {
        while let Some(state) = self.take_state() {
            let from = state.id();
            let outcome = Self::direct_transition(&mut self.actions, state);
            if !self.apply(outcome) {
                return;
            }
            debug!("PlantFsm: {} -[direct]-> {}", from, self.current());
        }
    }

    // Direct transitions of the innermost active state, not based on an event
    #[allow(unused_variables, unused_mut)]
    fn direct_transition(actions: &mut A, state: PlantFsmStates<A>) -> PlantFsmOutcome<A> {
        match state {
            PlantFsmStates::Winter(Winter {
                data: mut winter_data,
                substate:
                    WinterStates::Freezing(WinterFreezing {
                        data: mut winter_freezing_data,
                    }),
            }) if actions.has_very_cold_weather(&winter_data, &winter_freezing_data) => {
                let winter_arctic_blast_new =
                    actions.start_blizzard(&mut winter_data, &mut winter_freezing_data);
                WinterStates::Freezing(WinterFreezing {
                    data: winter_freezing_data,
                })
                .exit(actions, &mut winter_data);
                let entered =
                    WinterArcticBlast::enter(actions, &mut winter_data, winter_arctic_blast_new);
                PlantFsmOutcome::Changed(PlantFsmStates::Winter(Winter {
                    data: winter_data,
                    substate: WinterStates::ArcticBlast(entered),
                }))
            }
            #[allow(unreachable_patterns)]
            state => PlantFsmOutcome::Unchanged(state),
        }
    }

    // --- State handling ---

    // Moves the state out for a transition, leaving `Final` behind until it is put back.
    // None if the machine has ended.
    fn take_state(&mut self) -> Option<PlantFsmStates<A>> {
        match std::mem::replace(&mut self.state, PlantFsmRegion::Final) {
            PlantFsmRegion::Active(state) => Some(state),
            PlantFsmRegion::Final => None,
        }
    }

    // Puts the outcome of a transition back, returns whether the state changed.
    fn apply(&mut self, outcome: PlantFsmOutcome<A>) -> bool {
        match outcome {
            PlantFsmOutcome::Unchanged(state) => {
                self.state = PlantFsmRegion::Active(state);
                false
            }
            PlantFsmOutcome::Changed(state) => {
                self.state = PlantFsmRegion::Active(state);
                true
            }
            PlantFsmOutcome::Ended => true,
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
    use mockall::{mock, predicate};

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
        assert_eq!(
            fsm.0.deferred_events.len(),
            1,
            "Event should be deferred, not lost"
        );

        // TimeAdvances transitions Winter→Spring::Brisk
        // Then deferred TemperatureRises fires: Brisk→Temperate
        fsm.time_advances(42);
        assert_eq!(
            super::state_of(&fsm).map(PlantFsmStates::id),
            Some(PlantFsmState::SpringTemperate),
            "Deferred TemperatureRises should have fired in Spring::Brisk"
        );
        assert_eq!(
            fsm.0.deferred_events.len(),
            0,
            "Deferred event should be consumed"
        );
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
