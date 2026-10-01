mod common;

use common::*;
use ecosim_core::{model::*, world::World};
use serde_json::json;

#[test]
fn drought_tolerance_keeps_plants_healthier_in_a_drought() {
    let mut weak = world(101);
    let mut hardy = weak.clone();
    for (simulation, tolerance) in [(&mut weak, 0.0), (&mut hardy, 1.0)] {
        for biome in simulation.components.biomes.values_mut() {
            biome.moisture = 0.0;
        }
        for organism in simulation.components.organisms.values_mut() {
            organism.extra.insert(
                "genetics".into(),
                json!({"traits": {"drought_tolerance": tolerance}, "generation": 2}),
            );
        }
        simulation.step(7).unwrap();
    }
    let sum_health = |w: &World| w.components.growth.values().map(|g| g.health).sum::<f64>();
    assert!(sum_health(&hardy) > sum_health(&weak));
}

#[test]
fn catalogue_phenology_flowers_and_seeds_only_in_listed_seasons() {
    let mut meadow = world_with(
        3,
        SpeciesDefinition {
            ecology: Some(Ecology {
                flowering_seasons: vec!["spring".into()],
                fruiting_seasons: vec!["autumn".into()],
                dormant_seasons: vec![],
            }),
            ..SpeciesDefinition::default()
        },
    );
    meadow.step(360).unwrap();
    let seasons = |kind: &str| -> std::collections::BTreeSet<u64> {
        meadow
            .events
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| season_of(e.tick))
            .collect()
    };
    assert_eq!(seasons("flowering_started"), [0].into());
    assert_eq!(seasons("seeds_ripe"), [2].into());
    assert_eq!(seasons("species_reproduce"), [2].into());
}

#[test]
fn summer_dormancy_lets_spring_ephemerals_ride_out_drought() {
    let ephemeral = |dormant: Vec<String>| SpeciesDefinition {
        moisture_range: Range { min: 0.4, max: 0.9 },
        ecology: Some(Ecology {
            flowering_seasons: vec!["spring".into()],
            fruiting_seasons: vec!["spring".into()],
            dormant_seasons: dormant,
        }),
        ..SpeciesDefinition::default()
    };
    let mut sleeping = world_with(5, ephemeral(vec!["summer".into(), "autumn".into()]));
    let mut exposed = world_with(5, ephemeral(vec![]));
    sleeping.step(90).unwrap();
    exposed.step(90).unwrap();
    // A dry summer: hold every chunk at drought moisture.
    for _ in 0..90 {
        for w in [&mut sleeping, &mut exposed] {
            for biome in w.components.biomes.values_mut() {
                biome.moisture = 0.05;
            }
            w.step(1).unwrap();
        }
    }
    let alive = |w: &World| w.components.organisms.len();
    assert!(
        alive(&exposed) < alive(&sleeping),
        "{} vs {}",
        alive(&exposed),
        alive(&sleeping)
    );
    assert!(alive(&sleeping) > 0);
}

#[test]
fn runners_spread_a_plant_that_sets_no_seed() {
    let seedless = |clonal_rate: f64| SpeciesDefinition {
        seed_production: 0.0,
        clonal_rate,
        ..SpeciesDefinition::default()
    };
    let mut runners = world_with(21, seedless(0.006));
    let mut clumps = world_with(21, seedless(0.0));
    let start = runners.components.organisms.len();
    runners.step(180).unwrap();
    clumps.step(180).unwrap();
    let clonal_births = runners
        .events
        .iter()
        .filter(|e| e.kind == "species_spawn" && e.data["source"] == "clonal")
        .count();
    assert!(clonal_births > 0);
    assert!(runners.components.organisms.len() > start);
    assert!(clumps.components.organisms.len() <= start);
}

#[test]
fn collecting_takes_seed_from_the_chosen_plants_and_planting_spends_it() {
    let mut meadow = world_with(
        3,
        SpeciesDefinition {
            ecology: Some(Ecology {
                flowering_seasons: vec!["summer".into()],
                fruiting_seasons: vec!["autumn".into()],
                dormant_seasons: vec![],
            }),
            ..SpeciesDefinition::default()
        },
    );
    let species = meadow.definitions.keys().next().unwrap().clone();
    let plant = |chunk: &str| -> Command {
        serde_json::from_value(json!({"type":"plant","chunkId":chunk,"data":{"speciesId":species}}))
            .unwrap()
    };
    let collect = |chunk: &str, ids: &[String]| -> Command {
        serde_json::from_value(json!({"type":"collect","chunkId":chunk,"data":{"instanceIds":ids}}))
            .unwrap()
    };
    let everything = |w: &World| -> Vec<String> {
        w.components
            .organisms
            .values()
            .map(|o| o.id.clone())
            .collect()
    };
    assert!(
        meadow.submit(plant("chunk_0_0")).is_err(),
        "no seed in hand"
    );
    assert!(
        meadow
            .submit(collect("chunk_0_0", &everything(&meadow)))
            .is_err(),
        "nothing ripe in spring"
    );
    assert!(meadow
        .add_seeds([("missing".to_string(), 1)].into())
        .is_err());

    meadow.step(240).unwrap();
    let ripe_plants = |w: &World, chunk: &str| -> Vec<(String, f64)> {
        let c = &w.components;
        c.positions
            .iter()
            .filter(|(plant, p)| {
                c.habitats[&p.chunk].id == chunk
                    && c.reproduction[plant].stage == "fruiting"
                    && c.reproduction[plant].reserve >= 0.1
            })
            .map(|(plant, _)| (c.organisms[plant].id.clone(), c.reproduction[plant].reserve))
            .collect()
    };
    let ripe = meadow
        .components
        .habitats
        .values()
        .map(|h| h.id.clone())
        .find(|id| ripe_plants(&meadow, id).len() > 3)
        .expect("a hex with several ripe plants by mid-autumn");
    let mut before = ripe_plants(&meadow, &ripe);
    before.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (least, most) = (before[0].clone(), before[before.len() - 1].clone());
    meadow
        .submit(collect(&ripe, &[least.0.clone(), most.0.clone()]))
        .unwrap();
    assert_eq!(meadow.inventory.len(), 2, "one seed from each chosen plant");
    let left: Vec<String> = ripe_plants(&meadow, &ripe)
        .into_iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(left.len(), before.len() - 2);
    assert!(!left.contains(&least.0) && !left.contains(&most.0));
    let viability_from = |mother: &str| {
        meadow
            .inventory
            .iter()
            .find(|s| s.extra["genetics"]["mother"] == mother)
            .unwrap()
            .viability
    };
    assert!(
        viability_from(&least.0) < viability_from(&most.0),
        "seed taken early is less viable (reserves {} and {})",
        least.1,
        most.1
    );

    let genetics = meadow.inventory[0].extra["genetics"].clone();
    assert!(
        genetics.is_object(),
        "collected seed keeps its parent's genetics"
    );
    let seed = |viability: f64| Seed {
        species_id: species.clone(),
        x: 0.5,
        y: 0.5,
        viability,
        maturity_ticks: 0,
        extra: [("genetics".to_owned(), genetics.clone())].into(),
    };
    meadow.inventory = vec![seed(1.0), seed(0.0)];
    let room = meadow
        .components
        .habitats
        .iter()
        .min_by_key(|(chunk, _)| {
            meadow
                .components
                .positions
                .values()
                .filter(|p| p.chunk == **chunk)
                .count()
        })
        .map(|(_, h)| h.id.clone())
        .unwrap();
    let plants = meadow.components.organisms.len();
    meadow.submit(plant(&room)).unwrap();
    assert_eq!(meadow.inventory.len(), 1);
    assert_eq!(meadow.components.organisms.len(), plants + 1);
    let (_, planted) = meadow.components.organisms.last_key_value().unwrap();
    assert_eq!(planted.extra["genetics"], genetics);

    meadow.submit(plant(&room)).unwrap();
    assert!(meadow.inventory.is_empty(), "a dead seed is still spent");
    assert_eq!(meadow.components.organisms.len(), plants + 1);
    assert!(meadow.events.iter().any(|e| e.kind == "seed_failed"));
}

#[test]
fn plants_die_of_the_stress_that_limits_them() {
    let mut parched = world_with(
        4,
        SpeciesDefinition {
            moisture_range: Range { min: 0.9, max: 1.0 },
            ..SpeciesDefinition::default()
        },
    );
    parched.step(200).unwrap();
    assert!(parched
        .components
        .growth
        .values()
        .all(|g| g.limit.as_deref() == Some("drought")));
    assert_eq!(death_causes(&parched), ["drought".to_owned()].into());

    let mut ageing = world_with(
        4,
        SpeciesDefinition {
            lifespan_ticks: 20,
            seed_production: 0.0,
            ..SpeciesDefinition::default()
        },
    );
    ageing.step(120).unwrap();
    assert_eq!(death_causes(&ageing), ["old_age".to_owned()].into());
}

#[test]
fn plants_on_soil_outside_their_ph_range_are_limited_by_it() {
    let lime_lover = SpeciesDefinition {
        ph_range: Range { min: 7.0, max: 8.5 },
        ..SpeciesDefinition::default()
    };
    let mut acid = world_with(4, lime_lover.clone());
    let mut chalk = world_with(4, lime_lover);
    for biome in acid.components.biomes.values_mut() {
        biome.ph = 4.5;
    }
    for biome in chalk.components.biomes.values_mut() {
        biome.ph = 7.5;
    }
    acid.step(20).unwrap();
    chalk.step(20).unwrap();
    let limited = |w: &World| {
        w.components
            .growth
            .values()
            .filter(|g| g.limit.as_deref() == Some("soil_ph"))
            .count()
    };
    assert!(limited(&acid) > 0);
    assert_eq!(limited(&chalk), 0);
    acid.step(100).unwrap();
    chalk.step(100).unwrap();
    assert!(death_causes(&acid).contains("soil_ph"));
    assert!(
        acid.components.organisms.len() < chalk.components.organisms.len(),
        "{} on acid soil vs {} on chalk",
        acid.components.organisms.len(),
        chalk.components.organisms.len()
    );
}
