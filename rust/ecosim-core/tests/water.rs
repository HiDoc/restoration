mod common;

use common::*;
use ecosim_core::{model::*, world::World};
use serde_json::{json, Value};

#[test]
fn floating_seed_rides_the_water_down_to_where_it_stops() {
    let plant = |seed_dispersal: &str| SpeciesDefinition {
        seed_dispersal: seed_dispersal.into(),
        moisture_range: Range { min: 0.2, max: 1.0 },
        flood_tolerance: 1.0,
        ..SpeciesDefinition::default()
    };
    let drift = |dispersal: &str| {
        let mut slope = world_with(6, plant(dispersal));
        let bottom = slope
            .components
            .habitats
            .values()
            .map(|h| h.y)
            .max()
            .unwrap();
        // The land falls from the top row to the bottom one, wet from the start.
        shape(&mut slope, |_, y| 1.0 - y as f64 / bottom as f64);
        for biome in slope.components.biomes.values_mut() {
            biome.moisture = 0.8;
        }
        slope.step(360).unwrap();
        let rows: Vec<i32> = slope
            .components
            .habitats
            .values()
            .flat_map(|h| {
                h.seeds
                    .iter()
                    .filter(|s| s.extra.contains_key("drift"))
                    .map(|_| h.y)
            })
            .collect();
        (rows, bottom)
    };
    let (floated, bottom) = drift("water");
    assert!(!floated.is_empty(), "water-dispersed seed was carried");
    assert!(
        floated.iter().all(|&y| y == bottom),
        "it lodged at the foot: {floated:?}"
    );
    assert!(
        drift("wind").0.is_empty(),
        "wind-dispersed seed does not float"
    );
}

#[test]
fn water_runs_into_a_hollow_and_pools_on_its_floor() {
    // A level twin with the same seed has the same weather, so the difference is the lie of the land.
    let mut level = World::new(
        Config {
            master_seed: 8,
            world_width: 5,
            world_height: 5,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![],
    )
    .unwrap();
    for biome in level.components.biomes.values_mut() {
        biome.moisture = 0.6;
    }
    let mut hollow = level.clone();
    shape(&mut hollow, |x, y| if (x, y) == (2, 2) { 0.0 } else { 1.0 });
    hollow.step(30).unwrap();
    level.step(30).unwrap();
    let water = |w: &World, x, y| {
        let b = hex(w, x, y);
        b.moisture + b.standing_water
    };
    assert!(
        water(&hollow, 2, 2) > water(&level, 2, 2) + 0.2,
        "the floor gathers water: {} vs {}",
        water(&hollow, 2, 2),
        water(&level, 2, 2)
    );
    assert!(hex(&hollow, 2, 2).standing_water > 0.0, "and it pools");
    assert!(
        water(&hollow, 2, 1) < water(&level, 2, 1),
        "the slopes give it up"
    );
}

#[test]
fn a_shallow_pond_dries_out_in_summer() {
    // A hollow keeps standing water (no runoff or drainage); only the air takes it.
    let mut pond = world(8);
    shape(&mut pond, |_, _| 0.0);
    for biome in pond.components.biomes.values_mut() {
        biome.set_water(1.2);
    }
    pond.step(60).unwrap();
    assert!(
        pond.components
            .biomes
            .values()
            .any(|b| b.standing_water > 0.0),
        "spring keeps it"
    );
    pond.step(80).unwrap();
    assert!(pond
        .components
        .biomes
        .values()
        .all(|b| b.standing_water == 0.0));
}

#[test]
fn flooding_drowns_plants_that_cannot_stand_it() {
    let flooded = |tolerance: f64| {
        let mut marsh = world_with(
            6,
            SpeciesDefinition {
                flood_tolerance: tolerance,
                seed_production: 0.0,
                ..SpeciesDefinition::default()
            },
        );
        shape(&mut marsh, |_, _| 0.0);
        for biome in marsh.components.biomes.values_mut() {
            biome.set_water(1.8);
        }
        marsh.step(60).unwrap();
        marsh
    };
    let dryland = flooded(0.0);
    assert!(dryland.components.organisms.is_empty());
    assert_eq!(death_causes(&dryland), ["waterlogging".to_owned()].into());
    assert!(!flooded(1.0).components.organisms.is_empty());
}

#[test]
fn a_sample_reads_the_hex_and_its_tray_shows_the_buried_seed() {
    let mut meadow = world(6);
    let (&chunk, habitat) = meadow.components.habitats.iter().next().unwrap();
    let id = habitat.id.clone();
    let buried = |species: &str, viability: f64| Seed {
        species_id: species.into(),
        x: 0.5,
        y: 0.5,
        viability,
        maturity_ticks: 0,
        extra: Default::default(),
    };
    let habitat = meadow.components.habitats.get_mut(&chunk).unwrap();
    habitat.seeds = vec![buried("violet", 1.0), buried("dead", 0.0)];
    meadow.components.biomes.get_mut(&chunk).unwrap().ph = 5.2;
    meadow
        .submit(command(json!({"type":"sample","chunkId":id,"data":{}})))
        .unwrap();
    let sample = meadow.samples[&id].clone();
    assert_eq!(sample.ph, 5.2);
    assert_eq!(sample.tray, ["violet"], "only viable seed comes up");
    let projected = meadow.snapshot();
    let hex = projected["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id.as_str())
        .unwrap();
    assert_eq!(hex["sample"]["ph"], 5.2);

    meadow.step(13).unwrap();
    assert!(!meadow.events.iter().any(|e| e.kind == "tray_ready"));
    meadow.step(2).unwrap();
    let ready: Vec<_> = meadow
        .events
        .iter()
        .filter(|e| e.kind == "tray_ready")
        .collect();
    assert_eq!(ready.len(), 1, "announced once, after two weeks");
    assert_eq!(ready[0].data["species"], json!(["violet"]));
}

#[test]
fn water_runs_downhill_while_the_ground_is_wet() {
    let mut slope = World::new(
        Config {
            master_seed: 8,
            world_width: 3,
            world_height: 1,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![],
    )
    .unwrap();
    shape(&mut slope, |x, _| 1.0 - x as f64 * 0.5);
    let read = |w: &World, key: &str| {
        let chunks = w.snapshot()["chunks"].clone();
        (0..3).map(|x| chunks[x][key].clone()).collect::<Vec<_>>()
    };
    let bed = vec![json!("chunk_1_0"), json!("chunk_2_0"), Value::Null];
    for biome in slope.components.biomes.values_mut() {
        biome.moisture = 0.9;
    }
    assert_eq!(read(&slope, "bed"), bed, "the bed runs down to the foot");
    assert_eq!(
        read(&slope, "running"),
        vec![json!(true); 3],
        "wet ground sheds water"
    );
    for biome in slope.components.biomes.values_mut() {
        biome.moisture = 0.3;
    }
    assert_eq!(read(&slope, "bed"), bed, "the bed stays when dry");
    assert_eq!(
        read(&slope, "running"),
        vec![json!(false); 3],
        "dry ground soaks it up"
    );
}

#[test]
fn a_traced_course_is_charted_and_its_strandline_searched_once_a_season() {
    let mut pond = world_with(
        6,
        SpeciesDefinition {
            seed_dispersal: "water".into(),
            ..SpeciesDefinition::default()
        },
    );
    let species = pond.definitions.keys().next().unwrap().clone();
    let (entity, hex) = pond
        .components
        .habitats
        .iter()
        .next()
        .map(|(e, h)| (*e, h.id.clone()))
        .unwrap();
    let run = |w: &mut World, kind: &str, data: Value| {
        w.submit(command(json!({"type": kind, "chunkId": hex, "data": data})))
    };
    run(&mut pond, "trace", json!({})).unwrap();
    assert!(pond.snapshot()["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == hex.as_str() && c["charted"] == true));

    assert!(
        run(&mut pond, "strandline", json!({})).is_err(),
        "nothing drifted here yet"
    );
    let drifted = Seed {
        species_id: species.clone(),
        x: 0.2,
        y: 0.7,
        viability: 0.8,
        maturity_ticks: 30,
        extra: [("drift".to_owned(), json!(true))].into(),
    };
    pond.components
        .habitats
        .get_mut(&entity)
        .unwrap()
        .seeds
        .extend([drifted.clone(), drifted]);
    let before = pond.inventory.len();
    run(&mut pond, "strandline", json!({"beyond": species, })).unwrap();
    assert_eq!(
        pond.inventory.len(),
        before + 3,
        "two drifted seeds and one from upstream"
    );
    assert!(pond
        .inventory
        .iter()
        .all(|s| !s.extra.contains_key("drift")));
    assert!(pond.components.habitats[&entity]
        .seeds
        .iter()
        .all(|s| !s.extra.contains_key("drift")));
    assert!(
        run(&mut pond, "strandline", json!({"beyond": species})).is_err(),
        "once a season"
    );
    pond.step(90).unwrap();
    assert!(run(&mut pond, "strandline", json!({"beyond": species})).is_ok());
}

#[test]
fn a_beaver_dams_the_course_and_fells_birch_while_willow_grows_back() {
    let mut valley = beaver_slope(5, true);
    let mut twin = valley.clone();
    assert!(
        release(&mut valley, "chunk_2_0").is_err(),
        "nothing runs on from the foot"
    );
    release(&mut valley, "chunk_1_0").unwrap();
    assert!(
        release(&mut valley, "chunk_0_0").is_err(),
        "one beaver a site"
    );

    let water = |w: &World| {
        let b = hex(w, 1, 0);
        b.moisture + b.standing_water
    };
    valley.step(60).unwrap();
    twin.step(60).unwrap();
    let chunks = valley.snapshot()["chunks"].clone();
    assert_eq!(chunks[1]["beaver"], "lodge");
    assert!(chunks[1]["bed"] == "chunk_2_0" && chunks[1]["running"] == true);
    assert!(water(&valley) > water(&twin), "the dam holds water back");

    // Into autumn and winter, when it lives on bark.
    valley.step(240).unwrap();
    let felled: Vec<_> = valley
        .events
        .iter()
        .filter(|e| e.kind == "beaver_felled")
        .map(|e| (e.data["speciesId"].clone(), e.data["coppiced"].clone()))
        .collect();
    assert!(felled.contains(&(json!("birch"), json!(false))));
    assert!(felled.contains(&(json!("willow"), json!(true))));
    let alive = |id: &str| {
        valley
            .components
            .organisms
            .values()
            .any(|o| o.species_id == id)
    };
    assert!(
        valley.events.iter().any(|e| e.kind == "species_die"
            && e.data["speciesId"] == "birch"
            && e.data["cause"] == "felled"),
        "felled birch dies"
    );
    assert!(alive("willow"), "willow grows back from the stump");
    assert!(hex(&valley, 1, 0).deadwood > 0.0);
}

#[test]
fn a_hungry_beaver_leaves_and_its_dam_fails_a_year_later() {
    let mut bare = beaver_slope(5, false);
    release(&mut bare, "chunk_1_0").unwrap();
    let state = |w: &World| w.snapshot()["chunks"][1]["beaver"].clone();
    bare.step(361).unwrap();
    assert!(bare.events.iter().any(|e| e.kind == "beaver_left"));
    assert_eq!(state(&bare), "dam");
    bare.step(361).unwrap();
    assert_eq!(state(&bare), "gone");
}
