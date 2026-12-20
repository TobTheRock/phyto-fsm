//! # Persistence: plants kept in a database
//!
//! A service that restarts, or several services sharing the plants, keep no machine in memory.
//! The database is the source of truth, and every event goes through load → resume → handle →
//! save. The diagram is [`src/test/persistence/garden.puml`](../src/test/persistence/garden.puml).
//!
//! - `serde = true` makes the generated states serializable, bounded by the data types only.
//! - `plant::resume` continues a machine in loaded states without running any action.
//! - Deferred events are not part of the states: with deferral, save when none is pending.
//!
//! With a real database, run the steps in one transaction and lock the row (`SELECT ... FOR
//! UPDATE`, or a version column), so two services can't handle events of the same plant at once.
//! Actions with effects outside the database belong in an outbox table: a rolled back transaction
//! then can't leave them half done.

use std::collections::HashMap;

use phyto_fsm::generate_fsm;
generate_fsm!(file_path = "test/persistence/garden.puml", serde = true);

use plant::{
    Growing, GrowingFlowering, GrowingStates, IPlantActions, IPlantData, IPlantEventParams, Plant,
    PlantEventOutcome, PlantStates,
};

/// Stands in for a database table: plant id -> its states as JSON
type Table = HashMap<u32, String>;

struct Gardener;

impl IPlantEventParams for Gardener {
    plant::event_params! { type WaterParams = u32; } // millilitres
}

impl IPlantData for Gardener {
    plant::data_types! {
        type GrowingData = u32; // millilitres it germinated with
        type GrowingFloweringData = u32; // flowers
    }
}

impl AsRef<()> for Gardener {
    fn as_ref(&self) -> &() {
        &()
    }
}

impl IPlantActions for Gardener {
    fn is_enough(&self, _seed: &(), ml: &u32) -> bool {
        *ml >= 100
    }
    fn germinate(&mut self, _seed: &mut (), ml: u32) -> u32 {
        ml
    }
    fn bloom(&mut self, _growing: &mut u32, flowers: &mut u32, _: ()) {
        *flowers += 1;
    }
}

/// Sends one event to the plant stored under `id`: load, resume, handle, save. A new plant
/// starts as a seed.
fn handle(
    table: &mut Table,
    id: u32,
    event: impl FnOnce(&mut Plant<Gardener>) -> PlantEventOutcome,
) -> PlantEventOutcome {
    let mut fsm = match table.get(&id) {
        Some(json) => plant::resume(Gardener, serde_json::from_str(json).expect("valid states")),
        None => plant::start_default(Gardener),
    };
    let outcome = event(&mut fsm);
    let states = plant::state_of(&fsm).expect("a plant never ends");
    table.insert(
        id,
        serde_json::to_string(states).expect("serializable states"),
    );
    outcome
}

fn main() {
    let mut table = Table::new();

    handle(&mut table, 1, |plant| plant.water(200));
    handle(&mut table, 1, |plant| plant.sun(())); // Sprouting -> Flowering
    handle(&mut table, 1, |plant| plant.sun(())); // blooms
    handle(&mut table, 2, |plant| plant.water(50)); // not enough: stays a seed

    // After a restart only the table is left
    println!("{table:#?}");
    let first = plant::resume(Gardener, serde_json::from_str(&table[&1]).unwrap());
    assert!(matches!(
        plant::state_of(&first),
        Some(PlantStates::Growing(Growing {
            data: 200,
            substate: GrowingStates::Flowering(GrowingFlowering { data: 1 }),
        }))
    ));
}
