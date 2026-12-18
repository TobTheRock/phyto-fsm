///Test that the FSM generated from four_seasons.puml works as expected.
///Covers direct transitions and single event transitions with actions
mod fuzz;
mod reference;

use phyto_fsm::generate_fsm;
generate_fsm!(
    file_path = "test/four_seasons/four_seasons.puml",
    log_level = "debug"
);

use plant_fsm::{IPlantFsmActions, IPlantFsmData, IPlantFsmEventParams, NoEventData};

use mockall::{mock, predicate};

mock! {
    PlantFsmActions {}
    impl IPlantFsmActions for PlantFsmActions {
        // Transition actions
        fn start_blooming(&mut self, spring: &mut (), event: <MockPlantFsmActions as IPlantFsmEventParams>::TimeAdvancesParams);
        fn ripen_fruit(&mut self, summer: &mut (), event: <MockPlantFsmActions as IPlantFsmEventParams>::TimeAdvancesParams);
        fn drop_petals(&mut self, autumn: &mut (), event: <MockPlantFsmActions as IPlantFsmEventParams>::TimeAdvancesParams);
        fn spontaneous_combustion(&mut self, summer: &mut (), scorching: &mut (), event: <MockPlantFsmActions as IPlantFsmEventParams>::TemperatureRisesParams);
        // Direct transition actions
        fn start_blizzard(&mut self, winter: &mut (), freezing: &mut ());
        // Enter actions
        fn winter_is_coming(&mut self, winter: &mut ());
        fn start_heat_wave(&mut self, summer: &mut (), scorching: &mut ());
        // Exit actions
        fn end_heat_wave(&mut self, summer: &mut (), scorching: &mut ());
        // Guards
        fn enough_time_passed(
            &self,
            event: &<MockPlantFsmActions as IPlantFsmEventParams>::TimeAdvancesParams,
        ) -> bool;
        // Direct transition guards
        fn has_very_cold_weather(&self, winter: &(), freezing: &()) -> bool;
    }
}

impl IPlantFsmEventParams for MockPlantFsmActions {
    type TemperatureRisesParams = NoEventData;
    type TemperatureDropsParams = NoEventData;
    type TimeAdvancesParams = std::time::SystemTime;
}

impl IPlantFsmData for MockPlantFsmActions {
    type Context = ();
    type WinterData = ();
    type WinterFreezingData = ();
    type WinterMildData = ();
    type WinterArcticBlastData = ();
    type SpringData = ();
    type SpringBriskData = ();
    type SpringTemperateData = ();
    type SummerData = ();
    type SummerBalmyData = ();
    type SummerScorchingData = ();
    type AutumnData = ();
    type AutumnCrispData = ();
    type AutumnPleasantData = ();
}

impl AsRef<()> for MockPlantFsmActions {
    fn as_ref(&self) -> &() {
        &()
    }
}

#[test]
/// This test covers:
/// - state transitions associated with only one event with and without actions
fn test_transitions() {
    // let _ = stderrlog::new().verbosity(log::Level::Debug).init();
    let time = std::time::SystemTime::now();
    let mut actions = MockPlantFsmActions::new();

    // Guards
    actions
        .expect_enough_time_passed()
        .returning(|_| true)
        .times(4);

    // Transition actions
    actions
        .expect_start_blooming()
        .returning(|_, _| ())
        .with(predicate::always(), predicate::eq(time))
        .times(1);
    actions.expect_ripen_fruit().returning(|_, _| ()).times(1);
    actions.expect_drop_petals().returning(|_, _| ()).times(1);

    // Enter/exit actions
    // winter_is_coming: called on start() and when returning from Autumn
    actions.expect_winter_is_coming().returning(|_| ()).times(2);
    // start_heat_wave/end_heat_wave/spontaneous_combustion: not called (never enter Scorching)
    actions.expect_start_heat_wave().never();
    actions.expect_end_heat_wave().never();
    actions.expect_spontaneous_combustion().never();

    // Direct transition guards (no blizzard in this test)
    actions
        .expect_has_very_cold_weather()
        .returning(|_, _| false);
    actions.expect_start_blizzard().never();

    let mut fsm = plant_fsm::start_default(actions);
    assert_eq!(
        plant_fsm::state_of(&fsm).map(|s| s.id()),
        Some(plant_fsm::PlantFsmState::WinterFreezing)
    );

    fsm.temperature_rises(());
    assert_eq!(
        plant_fsm::state_of(&fsm).map(|s| s.id()),
        Some(plant_fsm::PlantFsmState::WinterMild)
    );

    fsm.time_advances(time);
    assert_eq!(
        plant_fsm::state_of(&fsm).map(|s| s.id()),
        Some(plant_fsm::PlantFsmState::SpringBrisk)
    );

    fsm.time_advances(time);
    assert_eq!(
        plant_fsm::state_of(&fsm).map(|s| s.id()),
        Some(plant_fsm::PlantFsmState::SummerBalmy)
    );

    fsm.temperature_drops(());
    fsm.time_advances(time);
    assert_eq!(
        plant_fsm::state_of(&fsm).map(|s| s.id()),
        Some(plant_fsm::PlantFsmState::AutumnCrisp)
    );

    fsm.time_advances(time);
    assert_eq!(
        plant_fsm::state_of(&fsm).map(|s| s.id()),
        Some(plant_fsm::PlantFsmState::WinterFreezing)
    );
}
