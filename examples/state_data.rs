//! # State-dependent data
//!
//! Every state gets its own actions trait, so each state can be backed by its own struct holding
//! the data only that state cares about: here every season knows its own length, Summer counts
//! its blooms and its Scorching substate counts heat waves. Composite states own the structs of
//! their substates and hand them out through accessors.

use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/four_seasons/four_seasons.puml");

use plant_fsm::{
    IAutumnActions, IPlantFsmActions, IPlantFsmEventParams, ISpringActions, ISummerActions,
    ISummerScorchingActions, IWinterActions, IWinterArcticBlastActions, IWinterFreezingActions,
    NoEventData, PlantFsmState,
};

/// Days passed since the season started
type Days = u32;

struct Params;
impl IPlantFsmEventParams for Params {
    type TemperatureRisesParams = NoEventData;
    type TemperatureDropsParams = NoEventData;
    type TimeAdvancesParams = Days;
}

struct Freezing {
    very_cold: bool,
}
impl IWinterFreezingActions<Params> for Freezing {
    fn has_very_cold_weather(&self) -> bool {
        self.very_cold
    }
}

struct ArcticBlast;
impl IWinterArcticBlastActions<Params> for ArcticBlast {
    fn start_blizzard(&mut self) {
        println!("Blizzard!");
    }
}

struct Winter {
    length: Days,
    winters_seen: u32,
    freezing: Freezing,
    arctic_blast: ArcticBlast,
}
impl IWinterActions<Params> for Winter {
    type WinterFreezingActions = Freezing;
    type WinterArcticBlastActions = ArcticBlast;
    fn freezing(&mut self) -> &mut Freezing {
        &mut self.freezing
    }
    fn arctic_blast(&mut self) -> &mut ArcticBlast {
        &mut self.arctic_blast
    }
    fn winter_is_coming(&mut self) {
        self.winters_seen += 1;
        println!("Winter #{} is coming", self.winters_seen);
    }
    fn drop_petals(&mut self, days: Days) {
        println!("Autumn lasted {days} days, dropping petals");
    }
    fn enough_time_passed(&self, days: &Days) -> bool {
        *days >= self.length
    }
}

struct Spring {
    length: Days,
}
impl ISpringActions<Params> for Spring {
    fn enough_time_passed(&self, days: &Days) -> bool {
        *days >= self.length
    }
}

struct Scorching {
    heat_waves: u32,
    combustions: u32,
}
impl ISummerScorchingActions<Params> for Scorching {
    fn start_heat_wave(&mut self) {
        self.heat_waves += 1;
        println!("Heat wave #{} started", self.heat_waves);
    }
    fn end_heat_wave(&mut self) {
        println!("Heat wave #{} ended", self.heat_waves);
    }
    fn spontaneous_combustion(&mut self, _: NoEventData) {
        self.combustions += 1;
        println!("Spontaneous combustion #{}", self.combustions);
    }
}

struct Summer {
    length: Days,
    blooms: u32,
    scorching: Scorching,
}
impl ISummerActions<Params> for Summer {
    type SummerScorchingActions = Scorching;
    fn scorching(&mut self) -> &mut Scorching {
        &mut self.scorching
    }
    fn start_blooming(&mut self, days: Days) {
        self.blooms += 1;
        println!("Spring lasted {days} days, bloom #{}", self.blooms);
    }
    fn enough_time_passed(&self, days: &Days) -> bool {
        *days >= self.length
    }
}

struct Autumn {
    length: Days,
}
impl IAutumnActions<Params> for Autumn {
    fn ripen_fruit(&mut self, days: Days) {
        println!("Summer lasted {days} days, ripening fruit");
    }
    fn enough_time_passed(&self, days: &Days) -> bool {
        *days >= self.length
    }
}

/// Root actions: just owns the top-level states
struct Seasons {
    winter: Winter,
    spring: Spring,
    summer: Summer,
    autumn: Autumn,
}
impl IPlantFsmActions for Seasons {
    type EventParams = Params;
    type WinterActions = Winter;
    type SpringActions = Spring;
    type SummerActions = Summer;
    type AutumnActions = Autumn;
    fn winter(&mut self) -> &mut Winter {
        &mut self.winter
    }
    fn spring(&mut self) -> &mut Spring {
        &mut self.spring
    }
    fn summer(&mut self) -> &mut Summer {
        &mut self.summer
    }
    fn autumn(&mut self) -> &mut Autumn {
        &mut self.autumn
    }
}

fn main() {
    let seasons = Seasons {
        winter: Winter {
            length: 90,
            winters_seen: 0,
            freezing: Freezing { very_cold: false },
            arctic_blast: ArcticBlast,
        },
        spring: Spring { length: 60 },
        summer: Summer {
            length: 100,
            blooms: 0,
            scorching: Scorching {
                heat_waves: 0,
                combustions: 0,
            },
        },
        autumn: Autumn { length: 80 },
    };
    let mut fsm = plant_fsm::start(seasons);

    // Each guard compares against the length of its own season
    fsm.time_advances(30);
    assert_eq!(fsm.active_state(), Some(PlantFsmState::WinterFreezing));
    fsm.time_advances(90);
    assert_eq!(fsm.active_state(), Some(PlantFsmState::SpringBrisk));
    fsm.time_advances(60);
    assert_eq!(fsm.active_state(), Some(PlantFsmState::SummerBalmy));

    // Scorching keeps its own counters across visits
    for _ in 0..2 {
        fsm.temperature_rises(()); // enter Scorching
        fsm.temperature_rises(()); // internal transition
        fsm.temperature_drops(()); // back to Balmy
    }

    fsm.time_advances(100);
    assert_eq!(fsm.active_state(), Some(PlantFsmState::AutumnCrisp));
    fsm.time_advances(80);
    assert_eq!(fsm.active_state(), Some(PlantFsmState::WinterFreezing));
}
