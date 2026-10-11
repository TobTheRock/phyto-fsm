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

/// Implement this trait to provide the behavior for `PlantFsm`.
///
/// The behavior is split into one actions trait per state, reached through the accessors of this
/// trait and, for substates, of their composite state. The actions of a state are:
///
/// - **Enter / exit actions** (`fn foo(&mut self)`) — called when the machine enters or leaves
///   the state.
/// - **Transition actions** (`fn foo(&mut self, event: P::XxxParams)`) — called during an
///   event-triggered transition into the state (or an internal transition of the state); the
///   event payload is forwarded to you.
/// - **Direct transition actions** (`fn foo(&mut self)`) — called during a guard-driven
///   autonomous transition into the state (no event payload).
/// - **Guards** (`fn foo(&self, ...) -> bool`) — decide the transitions out of the state; return
///   `true` to allow a transition, `false` to block it.
///
/// States without any of these get no actions trait, e.g. `Winter::Mild`. As every state has its
/// own actions, each can carry its own, state dependent context. One type may also implement
/// several actions traits and return itself from the accessors.
///
/// Pass your implementation to [`start`] to start the machine.
pub trait IPlantFsmActions {
    /// Parameter types of the events
    type EventParams: IPlantFsmEventParams;
    type WinterActions: IWinterActions<Self::EventParams>;
    /// Actions of the `Winter` state
    fn winter(&mut self) -> &mut Self::WinterActions;
    type SpringActions: ISpringActions<Self::EventParams>;
    /// Actions of the `Spring` state
    fn spring(&mut self) -> &mut Self::SpringActions;
    type SummerActions: ISummerActions<Self::EventParams>;
    /// Actions of the `Summer` state
    fn summer(&mut self) -> &mut Self::SummerActions;
    type AutumnActions: IAutumnActions<Self::EventParams>;
    /// Actions of the `Autumn` state
    fn autumn(&mut self) -> &mut Self::AutumnActions;
}

/// Actions of the `Winter` state: its enter/exit actions, the actions of the transitions into it
/// and the guards of the transitions out of it.
pub trait IWinterActions<P: IPlantFsmEventParams> {
    type WinterFreezingActions: IWinterFreezingActions<P>;
    /// Actions of the `Winter::Freezing` state
    fn freezing(&mut self) -> &mut Self::WinterFreezingActions;
    type WinterArcticBlastActions: IWinterArcticBlastActions<P>;
    /// Actions of the `Winter::ArcticBlast` state
    fn arctic_blast(&mut self) -> &mut Self::WinterArcticBlastActions;
    /// Action run when entering `Winter`
    fn winter_is_coming(&mut self);
    /// Action triggered by the `TimeAdvances` event
    fn drop_petals(&mut self, event: P::TimeAdvancesParams);
    /// Guard for transitions triggered by the `TimeAdvances` event
    fn enough_time_passed(&self, event: &P::TimeAdvancesParams) -> bool;
}

/// Actions of the `Winter::Freezing` state: its enter/exit actions, the actions of the transitions
/// into it and the guards of the transitions out of it.
pub trait IWinterFreezingActions<P: IPlantFsmEventParams> {
    /// Guard for direct transitions
    fn has_very_cold_weather(&self) -> bool;
}

/// Actions of the `Winter::ArcticBlast` state: its enter/exit actions, the actions of the
/// transitions into it and the guards of the transitions out of it.
pub trait IWinterArcticBlastActions<P: IPlantFsmEventParams> {
    /// Action on a direct transition
    fn start_blizzard(&mut self);
}

/// Actions of the `Spring` state: its enter/exit actions, the actions of the transitions into it
/// and the guards of the transitions out of it.
pub trait ISpringActions<P: IPlantFsmEventParams> {
    /// Guard for transitions triggered by the `TimeAdvances` event
    fn enough_time_passed(&self, event: &P::TimeAdvancesParams) -> bool;
}

/// Actions of the `Summer` state: its enter/exit actions, the actions of the transitions into it
/// and the guards of the transitions out of it.
pub trait ISummerActions<P: IPlantFsmEventParams> {
    type SummerScorchingActions: ISummerScorchingActions<P>;
    /// Actions of the `Summer::Scorching` state
    fn scorching(&mut self) -> &mut Self::SummerScorchingActions;
    /// Action triggered by the `TimeAdvances` event
    fn start_blooming(&mut self, event: P::TimeAdvancesParams);
    /// Guard for transitions triggered by the `TimeAdvances` event
    fn enough_time_passed(&self, event: &P::TimeAdvancesParams) -> bool;
}

/// Actions of the `Summer::Scorching` state: its enter/exit actions, the actions of the
/// transitions into it and the guards of the transitions out of it.
pub trait ISummerScorchingActions<P: IPlantFsmEventParams> {
    /// Action triggered by the `TemperatureRises` event
    fn spontaneous_combustion(&mut self, event: P::TemperatureRisesParams);
    /// Action run when entering `Summer::Scorching`
    fn start_heat_wave(&mut self);
    /// Action run when exiting `Summer::Scorching`
    fn end_heat_wave(&mut self);
}

/// Actions of the `Autumn` state: its enter/exit actions, the actions of the transitions into it
/// and the guards of the transitions out of it.
pub trait IAutumnActions<P: IPlantFsmEventParams> {
    /// Action triggered by the `TimeAdvances` event
    fn ripen_fruit(&mut self, event: P::TimeAdvancesParams);
    /// Guard for transitions triggered by the `TimeAdvances` event
    fn enough_time_passed(&self, event: &P::TimeAdvancesParams) -> bool;
}

type NoEventData = ();

enum PlantFsmEvent<P: IPlantFsmEventParams> {
    TemperatureRises(P::TemperatureRisesParams),
    TemperatureDrops(P::TemperatureDropsParams),
    TimeAdvances(P::TimeAdvancesParams),
}

impl<P> std::fmt::Display for PlantFsmEvent<P>
where
    P: IPlantFsmEventParams,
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

struct RealState<T: IPlantFsmActions> {
    id: PlantFsmState,
    // Transition based on an event, depending on the state
    // Returns Some for external and self transitions (a real target or a pseudo-state)
    // Internal transitions will return None, same if the event is ignored
    transition:
        fn(event: PlantFsmEvent<T::EventParams>, actions: &mut T) -> Option<PlantFsmStateNode<T>>,
    // Direct transitions, not based on an event
    direct_transition: fn(actions: &mut T) -> Option<PlantFsmStateNode<T>>,
    // state to enter when transitioned to, if there are no substates this is Self
    enter_state: fn() -> PlantFsmStateNode<T>,
    // enter action, composite states check for internal transitions
    enter: fn(actions: &mut T, from: &PlantFsmStateNode<T>),
    // exit action, composite states check for internal transitions
    exit: fn(actions: &mut T, to: &PlantFsmStateNode<T>),
    // check if event would be deferred, only generated if the FSM contains deferred events
    defer_event: fn(event: &PlantFsmEvent<T::EventParams>) -> bool,
}

// Copy/Clone are implemented by hand: deriving them would require `T` (and its event params) to be
// Copy/Clone, although only fn pointers are stored
impl<T: IPlantFsmActions> Copy for RealState<T> {}
impl<T: IPlantFsmActions> Clone for RealState<T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            transition: self.transition,
            direct_transition: self.direct_transition,
            enter_state: self.enter_state,
            enter: self.enter,
            exit: self.exit,
            defer_event: self.defer_event,
        }
    }
}
impl<T: IPlantFsmActions> PartialEq for RealState<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

// Internal state representation: real states plus pseudo-states (currently only the
// implicit initial). Pseudo-states are kept here, off the public PlantFsmState enum,
// because they are transient bookkeeping rather than user-observable rest states.
#[derive(Copy, Clone, derive_more::From)]
enum PlantFsmStateNode<T: IPlantFsmActions> {
    Real(RealState<T>),
    #[from(skip)]
    Initial {
        target: fn() -> PlantFsmStateNode<T>,
    },
    #[from(skip)]
    Exit(),
}

impl<T: IPlantFsmActions> std::fmt::Display for PlantFsmStateNode<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Real(real) => write!(f, "{}", real.id),
            Self::Initial { .. } => write!(f, "[*]"),
            Self::Exit() => write!(f, "[*]"),
        }
    }
}

impl<A> PlantFsmStateNode<A>
where
    A: IPlantFsmActions,
{
    // Hidden init pseudo-state to trigger enter actions when starting the FSM
    fn init() -> Self {
        Self::Initial {
            target: Self::winter_freezing,
        }
    }

    // Real states map to their PlantFsmState id; pseudo-states have none.
    fn id(&self) -> Option<PlantFsmState> {
        match self {
            Self::Real(real) => Some(real.id),
            Self::Initial { .. } => None,
            Self::Exit() => None,
        }
    }

    // Resolve a transition target to its leaf entry state: composite states
    // delegate to their declared `enter_state`, the initial pseudo-state to its target.
    fn resolve_enter_state(&self) -> Self {
        match self {
            Self::Real(real) => (real.enter_state)(),
            Self::Initial { target } => target(),
            Self::Exit() => Self::Exit(),
        }
    }

    fn defer_event(&self, event: &PlantFsmEvent<A::EventParams>) -> bool {
        match self {
            Self::Real(real_state) => (real_state.defer_event)(event),
            Self::Initial { .. } => false,
            Self::Exit() => false,
        }
    }

    fn transition(&self, event: PlantFsmEvent<A::EventParams>, actions: &mut A) -> Option<Self> {
        match self {
            Self::Real(real) => (real.transition)(event, actions),
            Self::Initial { .. } => None,
            Self::Exit() => None,
        }
    }

    fn direct_transition(&self, actions: &mut A) -> Option<Self> {
        match self {
            Self::Real(real) => (real.direct_transition)(actions),
            Self::Initial { target } => Some(target()),
            Self::Exit() => None,
        }
    }

    fn enter(&self, actions: &mut A, from: &PlantFsmStateNode<A>) {
        match self {
            Self::Real(real) => (real.enter)(actions, from),
            Self::Initial { .. } => {}
            Self::Exit() => {}
        }
    }

    fn exit(&self, actions: &mut A, to: &PlantFsmStateNode<A>) {
        match self {
            Self::Real(real) => (real.exit)(actions, to),
            Self::Initial { .. } => {}
            Self::Exit() => {}
        }
    }
}

// State constructors live on the node type: each builds its RealState and lifts it into a
// PlantFsmStateNode, so a transition can target either a real state or a pseudo-state (e.g. Exit).
impl<T> PlantFsmStateNode<T>
where
    T: IPlantFsmActions,
{
    fn winter() -> Self {
        RealState::<T> {
            id: PlantFsmState::Winter,
            transition: |event, actions| match event {
                PlantFsmEvent::TimeAdvances(params)
                    if actions.winter().enough_time_passed(&params) =>
                {
                    Some(Self::spring())
                }
                _ => None,
            },
            direct_transition: |_action| None,
            enter_state: Self::winter_freezing,
            enter: |actions, from| {
                if matches!(
                    from.id(),
                    Some(
                        PlantFsmState::WinterFreezing
                            | PlantFsmState::WinterMild
                            | PlantFsmState::WinterArcticBlast
                    )
                ) {
                    return;
                }
                actions.winter().winter_is_coming();
            },
            exit: |_actions, _to| {},
            defer_event: |_event| false,
        }
        .into()
    }

    fn winter_freezing() -> Self {
        RealState::<T> {
            id: PlantFsmState::WinterFreezing,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureRises(_) => Some(Self::winter_mild()),
                // Check the parent
                _ => Self::winter().transition(event, actions),
            },
            direct_transition: |action| {
                if action.winter().freezing().has_very_cold_weather() {
                    action.winter().arctic_blast().start_blizzard();
                    Some(Self::winter_arctic_blast())
                } else {
                    None
                }
            },
            enter_state: Self::winter_freezing,
            enter: |actions, from| Self::winter().enter(actions, from),
            exit: |actions, to| Self::winter().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }

    fn winter_mild() -> Self {
        RealState::<T> {
            id: PlantFsmState::WinterMild,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureDrops(_) => Some(Self::winter_freezing()),
                _ => Self::winter().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::winter_mild,
            enter: |actions, from| Self::winter().enter(actions, from),
            exit: |actions, to| Self::winter().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }

    fn winter_arctic_blast() -> Self {
        RealState::<T> {
            id: PlantFsmState::WinterArcticBlast,
            transition: |event, actions| Self::winter().transition(event, actions),
            direct_transition: |_action| None,
            enter_state: Self::winter_arctic_blast,
            enter: |actions, from| Self::winter().enter(actions, from),
            exit: |actions, to| Self::winter().exit(actions, to),
            defer_event: |event| matches!(event, PlantFsmEvent::TemperatureRises(_)),
        }
        .into()
    }

    fn spring() -> Self {
        RealState::<T> {
            id: PlantFsmState::Spring,
            transition: |event, actions| match event {
                PlantFsmEvent::TimeAdvances(params)
                    if actions.spring().enough_time_passed(&params) =>
                {
                    actions.summer().start_blooming(params);
                    Some(Self::summer())
                }
                _ => None,
            },
            direct_transition: |_action| None,
            enter_state: Self::spring_brisk,
            enter: |_actions, _from| {},
            exit: |_actions, _to| {},
            defer_event: |_event| false,
        }
        .into()
    }

    fn spring_brisk() -> Self {
        RealState::<T> {
            id: PlantFsmState::SpringBrisk,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureRises(_) => Some(Self::spring_temperate()),
                _ => Self::spring().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::spring_brisk,
            enter: |actions, from| Self::spring().enter(actions, from),
            exit: |actions, to| Self::spring().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }

    fn spring_temperate() -> Self {
        RealState::<T> {
            id: PlantFsmState::SpringTemperate,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureDrops(_) => Some(Self::spring_brisk()),
                _ => Self::spring().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::spring_temperate,
            enter: |actions, from| Self::spring().enter(actions, from),
            exit: |actions, to| Self::spring().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }

    fn summer() -> Self {
        RealState::<T> {
            id: PlantFsmState::Summer,
            transition: |event, actions| match event {
                PlantFsmEvent::TimeAdvances(params)
                    if actions.summer().enough_time_passed(&params) =>
                {
                    actions.autumn().ripen_fruit(params);
                    Some(Self::autumn())
                }
                _ => None,
            },
            direct_transition: |_action| None,
            enter_state: Self::summer_balmy,
            enter: |_actions, _from| {},
            exit: |_actions, _to| {},
            defer_event: |_event| false,
        }
        .into()
    }

    fn summer_balmy() -> Self {
        RealState::<T> {
            id: PlantFsmState::SummerBalmy,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureRises(_) => Some(Self::summer_scorching()),
                _ => Self::summer().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::summer_balmy,
            enter: |actions, from| Self::summer().enter(actions, from),
            exit: |actions, to| Self::summer().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }

    fn summer_scorching() -> Self {
        RealState::<T> {
            id: PlantFsmState::SummerScorching,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureDrops(_) => Some(Self::summer_balmy()),
                PlantFsmEvent::TemperatureRises(params) => {
                    actions.summer().scorching().spontaneous_combustion(params);
                    None
                }
                _ => Self::summer().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::summer_scorching,
            enter: |actions, _from| actions.summer().scorching().start_heat_wave(),
            exit: |actions, _to| actions.summer().scorching().end_heat_wave(),
            defer_event: |_event| false,
        }
        .into()
    }

    fn autumn() -> Self {
        RealState::<T> {
            id: PlantFsmState::Autumn,
            transition: |event, actions| match event {
                PlantFsmEvent::TimeAdvances(params)
                    if actions.autumn().enough_time_passed(&params) =>
                {
                    actions.winter().drop_petals(params);
                    Some(Self::winter())
                }
                _ => None,
            },
            direct_transition: |_action| None,
            enter_state: Self::autumn_crisp,
            enter: |_actions, _from| {},
            exit: |_actions, _to| {},
            defer_event: |_event| false,
        }
        .into()
    }

    fn autumn_crisp() -> Self {
        RealState::<T> {
            id: PlantFsmState::AutumnCrisp,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureRises(_) => Some(Self::autumn_pleasant()),
                _ => Self::autumn().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::autumn_crisp,
            enter: |actions, from| Self::autumn().enter(actions, from),
            exit: |actions, to| Self::autumn().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }

    fn autumn_pleasant() -> Self {
        RealState::<T> {
            id: PlantFsmState::AutumnPleasant,
            transition: |event, actions| match event {
                PlantFsmEvent::TemperatureDrops(_) => Some(Self::autumn_crisp()),
                _ => Self::autumn().transition(event, actions),
            },
            direct_transition: |_action| None,
            enter_state: Self::autumn_pleasant,
            enter: |actions, from| Self::autumn().enter(actions, from),
            exit: |actions, to| Self::autumn().exit(actions, to),
            defer_event: |_event| false,
        }
        .into()
    }
}

struct PlantFsmImpl<A: IPlantFsmActions> {
    actions: A,
    current_state: PlantFsmStateNode<A>,
    // This member is only generated when the FSM contains deferred events
    deferred_events: std::collections::VecDeque<PlantFsmEvent<A::EventParams>>,
}

impl<A> PlantFsmImpl<A>
where
    A: IPlantFsmActions,
{
    fn start(actions: A) -> Self {
        let mut fsm = Self {
            actions,
            current_state: PlantFsmStateNode::init(),
            deferred_events: std::collections::VecDeque::new(),
        };

        fsm.try_direct_transition();
        fsm
    }

    fn run_event_loop(&mut self, event: PlantFsmEvent<A::EventParams>) {
        let pending = std::mem::take(&mut self.deferred_events);

        std::iter::once(event).chain(pending).for_each(|event| {
            self.process_event(event);
        });
    }

    fn process_event(&mut self, event: PlantFsmEvent<A::EventParams>) {
        let Some(event) = self.try_defer_event(event) else {
            return;
        };
        if self.try_event_based_transition(event) {
            self.try_direct_transition();
        }
    }

    fn try_defer_event(
        &mut self,
        event: PlantFsmEvent<A::EventParams>,
    ) -> Option<PlantFsmEvent<A::EventParams>> {
        if self.current_state.defer_event(&event) {
            debug!("PlantFsm: {} deferring event {}", self.current_state, event);
            self.deferred_events.push_back(event);
            None
        } else {
            Some(event)
        }
    }

    fn try_event_based_transition(&mut self, event: PlantFsmEvent<A::EventParams>) -> bool {
        let event_name = format!("{}", event);
        if let Some(transition_state) = self.current_state.transition(event, &mut self.actions) {
            let enter_state = transition_state.resolve_enter_state();
            debug!(
                "PlantFsm: {} -[{}]-> {}, entering {}",
                self.current_state, event_name, transition_state, enter_state
            );
            self.change_state(enter_state);
            true
        } else {
            false
        }
    }

    fn try_direct_transition(&mut self) {
        while let Some(transition_state) = self.current_state.direct_transition(&mut self.actions) {
            let enter_state = transition_state.resolve_enter_state();
            debug!(
                "PlantFsm: {} -[direct]-> {}, entering {}",
                self.current_state, transition_state, enter_state
            );
            self.change_state(enter_state);
        }
    }

    fn change_state(&mut self, next_state: PlantFsmStateNode<A>) {
        self.current_state.exit(&mut self.actions, &next_state);
        next_state.enter(&mut self.actions, &self.current_state);
        self.current_state = next_state;
    }
}

pub struct PlantFsm<A: IPlantFsmActions>(PlantFsmImpl<A>);
// This may already trigger actions, depending on the initial state
pub fn start<A: IPlantFsmActions>(actions: A) -> PlantFsm<A> {
    PlantFsm(PlantFsmImpl::start(actions))
}

impl<A> PlantFsm<A>
where
    A: IPlantFsmActions,
{
    /// Returns the currently active state. If the FSM was not started or has ended None is
    /// returned.
    pub fn active_state(&self) -> Option<PlantFsmState> {
        self.0.current_state.id()
    }

    /// Triggers a `TemperatureRises` event
    pub fn temperature_rises(
        &mut self,
        params: <A::EventParams as IPlantFsmEventParams>::TemperatureRisesParams,
    ) {
        self.0
            .run_event_loop(PlantFsmEvent::TemperatureRises(params));
    }

    /// Triggers a `TemperatureDrops` event
    pub fn temperature_drops(
        &mut self,
        params: <A::EventParams as IPlantFsmEventParams>::TemperatureDropsParams,
    ) {
        self.0
            .run_event_loop(PlantFsmEvent::TemperatureDrops(params));
    }

    /// Triggers a `TimeAdvances` event
    pub fn time_advances(
        &mut self,
        params: <A::EventParams as IPlantFsmEventParams>::TimeAdvancesParams,
    ) {
        self.0.run_event_loop(PlantFsmEvent::TimeAdvances(params));
    }
}

#[cfg(test)]
mod test {
    use mockall::{mock, predicate};

    use super::{
        IAutumnActions, IPlantFsmActions, IPlantFsmEventParams, ISpringActions, ISummerActions,
        ISummerScorchingActions, IWinterActions, IWinterArcticBlastActions, IWinterFreezingActions,
        NoEventData,
    };

    struct Params;
    impl IPlantFsmEventParams for Params {
        type TemperatureRisesParams = NoEventData;
        type TemperatureDropsParams = NoEventData;
        type TimeAdvancesParams = u32;
    }

    // Composite state actions are structs holding a mock for their own actions plus their substates
    mock! {
        Winter {
            fn winter_is_coming(&mut self);
            fn drop_petals(&mut self, event: u32);
            fn enough_time_passed(&self, event: &u32) -> bool;
        }
    }
    mock! {
        WinterFreezingActions {}
        impl IWinterFreezingActions<Params> for WinterFreezingActions {
            fn has_very_cold_weather(&self) -> bool;
        }
    }
    mock! {
        WinterArcticBlastActions {}
        impl IWinterArcticBlastActions<Params> for WinterArcticBlastActions {
            fn start_blizzard(&mut self);
        }
    }
    mock! {
        SpringActions {}
        impl ISpringActions<Params> for SpringActions {
            fn enough_time_passed(&self, event: &u32) -> bool;
        }
    }
    mock! {
        Summer {
            fn start_blooming(&mut self, event: u32);
            fn enough_time_passed(&self, event: &u32) -> bool;
        }
    }
    mock! {
        SummerScorchingActions {}
        impl ISummerScorchingActions<Params> for SummerScorchingActions {
            fn spontaneous_combustion(&mut self, event: NoEventData);
            fn start_heat_wave(&mut self);
            fn end_heat_wave(&mut self);
        }
    }
    mock! {
        AutumnActions {}
        impl IAutumnActions<Params> for AutumnActions {
            fn ripen_fruit(&mut self, event: u32);
            fn enough_time_passed(&self, event: &u32) -> bool;
        }
    }

    #[derive(Default)]
    struct WinterActions {
        own: MockWinter,
        freezing: MockWinterFreezingActions,
        arctic_blast: MockWinterArcticBlastActions,
    }

    impl IWinterActions<Params> for WinterActions {
        type WinterFreezingActions = MockWinterFreezingActions;
        fn freezing(&mut self) -> &mut Self::WinterFreezingActions {
            &mut self.freezing
        }
        type WinterArcticBlastActions = MockWinterArcticBlastActions;
        fn arctic_blast(&mut self) -> &mut Self::WinterArcticBlastActions {
            &mut self.arctic_blast
        }
        fn winter_is_coming(&mut self) {
            self.own.winter_is_coming()
        }
        fn drop_petals(&mut self, event: u32) {
            self.own.drop_petals(event)
        }
        fn enough_time_passed(&self, event: &u32) -> bool {
            self.own.enough_time_passed(event)
        }
    }

    #[derive(Default)]
    struct SummerActions {
        own: MockSummer,
        scorching: MockSummerScorchingActions,
    }

    impl ISummerActions<Params> for SummerActions {
        type SummerScorchingActions = MockSummerScorchingActions;
        fn scorching(&mut self) -> &mut Self::SummerScorchingActions {
            &mut self.scorching
        }
        fn start_blooming(&mut self, event: u32) {
            self.own.start_blooming(event)
        }
        fn enough_time_passed(&self, event: &u32) -> bool {
            self.own.enough_time_passed(event)
        }
    }

    // Root object holding the actions of each state
    #[derive(Default)]
    struct Actions {
        winter: WinterActions,
        spring: MockSpringActions,
        summer: SummerActions,
        autumn: MockAutumnActions,
    }

    impl IPlantFsmActions for Actions {
        type EventParams = Params;
        type WinterActions = WinterActions;
        type SpringActions = MockSpringActions;
        type SummerActions = SummerActions;
        type AutumnActions = MockAutumnActions;

        fn winter(&mut self) -> &mut Self::WinterActions {
            &mut self.winter
        }
        fn spring(&mut self) -> &mut Self::SpringActions {
            &mut self.spring
        }
        fn summer(&mut self) -> &mut Self::SummerActions {
            &mut self.summer
        }
        fn autumn(&mut self) -> &mut Self::AutumnActions {
            &mut self.autumn
        }
    }

    fn setup() -> Actions {
        let _ = stderrlog::new().verbosity(log::Level::Debug).init();
        Actions::default()
    }

    #[test]
    fn test_transitions() {
        let time = 42;
        let mut actions = setup();

        // Each guard is asked by the state being left
        actions
            .spring
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);
        actions
            .summer
            .own
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);
        actions
            .autumn
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);
        actions
            .winter
            .own
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);

        actions
            .summer
            .own
            .expect_start_blooming()
            .returning(|_| ())
            .with(predicate::eq(time))
            .times(1);
        actions
            .autumn
            .expect_ripen_fruit()
            .returning(|_| ())
            .times(1);
        actions
            .winter
            .own
            .expect_drop_petals()
            .returning(|_| ())
            .times(1);
        // Called twice: once on init (entering Winter::Freezing), once when returning from Autumn
        actions
            .winter
            .own
            .expect_winter_is_coming()
            .returning(|| ())
            .times(2);
        actions
            .winter
            .freezing
            .expect_has_very_cold_weather()
            .return_const(false);

        let mut fsm = super::start(actions);
        fsm.temperature_rises(());
        fsm.time_advances(time);
        fsm.time_advances(time);
        fsm.temperature_drops(());
        fsm.time_advances(time);
        fsm.time_advances(time);
    }

    #[test]
    fn test_deferred_event_fires_after_state_change() {
        let mut actions = setup();

        // Enter ArcticBlast: cold weather guard triggers direct transition
        actions
            .winter
            .freezing
            .expect_has_very_cold_weather()
            .return_const(true)
            .times(1);
        actions
            .winter
            .arctic_blast
            .expect_start_blizzard()
            .returning(|| ())
            .times(1);
        actions
            .winter
            .own
            .expect_winter_is_coming()
            .returning(|| ())
            .times(1);

        // TimeAdvances will trigger Winter→Spring (Winter's guard passes)
        actions
            .winter
            .own
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);

        // No other actions expected
        actions.summer.own.expect_start_blooming().never();
        actions.autumn.expect_ripen_fruit().never();
        actions.winter.own.expect_drop_petals().never();
        actions
            .summer
            .scorching
            .expect_spontaneous_combustion()
            .never();
        actions.summer.scorching.expect_start_heat_wave().never();
        actions.summer.scorching.expect_end_heat_wave().never();

        let mut fsm = super::start(actions);
        assert_eq!(
            fsm.active_state(),
            Some(super::PlantFsmState::WinterArcticBlast)
        );

        // Defer TemperatureRises while in ArcticBlast
        fsm.temperature_rises(());
        assert_eq!(
            fsm.active_state(),
            Some(super::PlantFsmState::WinterArcticBlast)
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
            fsm.active_state(),
            Some(super::PlantFsmState::SpringTemperate),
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
            .winter
            .own
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);
        actions
            .spring
            .expect_enough_time_passed()
            .return_const(true)
            .times(1);

        // Called once on init (entering Winter::Freezing)
        actions
            .winter
            .own
            .expect_winter_is_coming()
            .returning(|| ())
            .times(1);
        actions
            .winter
            .freezing
            .expect_has_very_cold_weather()
            .return_const(false);
        actions
            .summer
            .own
            .expect_start_blooming()
            .returning(|_| ())
            .times(1);
        actions
            .summer
            .scorching
            .expect_start_heat_wave()
            .returning(|| ())
            .times(1);
        actions
            .summer
            .scorching
            .expect_end_heat_wave()
            .returning(|| ())
            .times(1);

        let mut fsm = super::start(actions);
        // To Summer
        fsm.time_advances(time);
        fsm.time_advances(time);
        // To/Out Scorching
        fsm.temperature_rises(());
        fsm.temperature_drops(());
    }
}
