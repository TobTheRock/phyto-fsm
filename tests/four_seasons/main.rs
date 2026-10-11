///Test that the FSM generated from four_seasons.puml works as expected.
///Covers direct transitions and single event transitions with actions
mod fuzz;
mod reference;

use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/four_seasons/four_seasons.puml",
    log_level = "debug"
);

use plant_fsm::{
    IAutumnActions, IPlantFsmActions, IPlantFsmEventParams, ISpringActions, ISummerActions,
    ISummerScorchingActions, IWinterActions, IWinterArcticBlastActions, IWinterFreezingActions,
    NoEventData,
};

use mockall::{mock, predicate};

type Time = std::time::SystemTime;

struct Params;
impl IPlantFsmEventParams for Params {
    type TemperatureRisesParams = NoEventData;
    type TemperatureDropsParams = NoEventData;
    type TimeAdvancesParams = Time;
}

// Composite state actions are structs holding a mock for their own actions plus their substates
mock! {
    Winter {
        fn winter_is_coming(&mut self);
        fn drop_petals(&mut self, event: Time);
        fn enough_time_passed(&self, event: &Time) -> bool;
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
        fn enough_time_passed(&self, event: &Time) -> bool;
    }
}
mock! {
    Summer {
        fn start_blooming(&mut self, event: Time);
        fn enough_time_passed(&self, event: &Time) -> bool;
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
        fn ripen_fruit(&mut self, event: Time);
        fn enough_time_passed(&self, event: &Time) -> bool;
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
    fn drop_petals(&mut self, event: Time) {
        self.own.drop_petals(event)
    }
    fn enough_time_passed(&self, event: &Time) -> bool {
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
    fn start_blooming(&mut self, event: Time) {
        self.own.start_blooming(event)
    }
    fn enough_time_passed(&self, event: &Time) -> bool {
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

#[test]
/// This test covers:
/// - state transitions associated with only one event with and without actions
fn test_transitions() {
    // let _ = stderrlog::new().verbosity(log::Level::Debug).init();
    let time = std::time::SystemTime::now();
    let mut actions = Actions::default();

    // Guards are asked by the state being left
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

    // Transition actions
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

    // Enter/exit actions
    // winter_is_coming: called on start() and when returning from Autumn
    actions
        .winter
        .own
        .expect_winter_is_coming()
        .returning(|| ())
        .times(2);
    // start_heat_wave/end_heat_wave/spontaneous_combustion: not called (never enter Scorching)
    actions.summer.scorching.expect_start_heat_wave().never();
    actions.summer.scorching.expect_end_heat_wave().never();
    actions
        .summer
        .scorching
        .expect_spontaneous_combustion()
        .never();

    // Direct transition guards (no blizzard in this test)
    actions
        .winter
        .freezing
        .expect_has_very_cold_weather()
        .return_const(false);
    actions.winter.arctic_blast.expect_start_blizzard().never();

    let mut fsm = plant_fsm::start(actions);
    assert_eq!(
        fsm.active_state(),
        Some(plant_fsm::PlantFsmState::WinterFreezing)
    );

    fsm.temperature_rises(());
    assert_eq!(
        fsm.active_state(),
        Some(plant_fsm::PlantFsmState::WinterMild)
    );

    fsm.time_advances(time);
    assert_eq!(
        fsm.active_state(),
        Some(plant_fsm::PlantFsmState::SpringBrisk)
    );

    fsm.time_advances(time);
    assert_eq!(
        fsm.active_state(),
        Some(plant_fsm::PlantFsmState::SummerBalmy)
    );

    fsm.temperature_drops(());
    fsm.time_advances(time);
    assert_eq!(
        fsm.active_state(),
        Some(plant_fsm::PlantFsmState::AutumnCrisp)
    );

    fsm.time_advances(time);
    assert_eq!(
        fsm.active_state(),
        Some(plant_fsm::PlantFsmState::WinterFreezing)
    );
}
