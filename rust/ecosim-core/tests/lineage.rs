mod common;

use common::*;
use ecosim_core::{model::*, world::World};
use serde_json::{json, Value};

#[test]
fn old_genetics_convert_to_the_compact_form() {
    let mut old = world(3);
    for organism in old.components.organisms.values_mut() {
        organism.extra.insert(
            "genetics".into(),
            json!({"traits":{"__ecosimMap":[["drought_tolerance",{"id":"drought_tolerance","value":0.8,"mutationRate":0.08}],["light_sensitivity",{"value":0.2}]]},"generation":4,"mutations":["x"],"adaptationScore":0.5}),
        );
    }
    old.compact_genetics();
    let genetics = &old.components.organisms.values().next().unwrap().extra["genetics"];
    assert_eq!(
        *genetics,
        json!({"traits": {"drought_tolerance": 0.8}, "generation": 4})
    );
}

#[test]
fn founders_differ_a_little() {
    let founders = world(3);
    let drought: Vec<f64> = founders
        .components
        .organisms
        .values()
        .map(|o| {
            o.extra["genetics"]["traits"]["drought_tolerance"]
                .as_f64()
                .unwrap()
        })
        .collect();
    assert!(drought.len() > 3);
    assert!(drought.iter().all(|v| (0.35..=0.65).contains(v)));
    assert!(drought.iter().any(|v| (v - drought[0]).abs() > 0.01));
}

#[test]
fn a_seed_remembers_its_parents_and_where_it_was_set() {
    let (mut patch, hex) = bluebell_patch(5);
    patch.config.site = "meadow".into();
    patch.step(10).unwrap();
    cross(&mut patch, &hex, "native", "spanish").unwrap();
    let (mother, father) = {
        let c = &patch.components;
        let pollinated = c
            .reproduction
            .iter()
            .find(|(_, r)| r.pollen.is_some())
            .unwrap();
        (
            c.organisms[pollinated.0].id.clone(),
            pollinated.1.pollen.as_ref().unwrap().donor.clone(),
        )
    };
    patch.step(110).unwrap();
    let records: Vec<&Value> = patch
        .components
        .habitats
        .values()
        .flat_map(|h| h.seeds.iter().map(|s| &s.extra))
        .chain(patch.components.organisms.values().map(|o| &o.extra))
        .filter_map(|extra| extra.get("genetics"))
        .filter(|g| g["father"] == json!(father))
        .collect();
    assert!(!records.is_empty(), "hybrid seed or seedlings exist");
    for genetics in records {
        assert_eq!(genetics["mother"], json!(mother));
        assert_eq!(genetics["origin"], "meadow");
        assert!(genetics["generation"].as_u64().unwrap() >= 1);
    }
}

#[test]
fn a_planted_plant_is_followed_through_its_seed_offspring_and_death() {
    let mut garden = world_with(
        6,
        SpeciesDefinition {
            lifespan_ticks: 300,
            ..SpeciesDefinition::default()
        },
    );
    garden.config.site = "meadow".into();
    let species = garden.definitions.keys().next().unwrap().clone();
    garden.add_seeds([(species.clone(), 1)].into()).unwrap();
    garden
        .submit(command(json!({"type":"plant","chunkId":"chunk_1_1","x":0.5,"y":0.5,"data":{"speciesId":species}})))
        .unwrap();
    let (id, tag) = garden.tags.iter().next().unwrap();
    assert_eq!(
        (tag.label.as_str(), tag.reason.as_str()),
        ("#M1", "planted")
    );
    let id = id.clone();
    garden.step(420).unwrap();
    let tag = &garden.tags[&id];
    assert!(tag.seeds_set > 0, "it set seed");
    assert!(tag.descendants > 0, "and some of it germinated");
    let death = tag.died.as_ref().expect("past its lifespan");
    assert_eq!(death.cause, "old_age");
    let deaths = garden
        .events
        .iter()
        .filter(|e| e.kind == "tagged_died")
        .count();
    assert_eq!(deaths, 1, "its death is reported once");
}

#[test]
fn the_player_can_tag_and_name_any_plant() {
    let mut meadow = world(3);
    let (entity, instance) = meadow
        .components
        .organisms
        .iter()
        .next()
        .map(|(e, o)| (*e, o.id.clone()))
        .unwrap();
    let hex = meadow.components.habitats[&meadow.components.positions[&entity].chunk]
        .id
        .clone();
    let tag = |w: &mut World, data: Value| {
        w.submit(command(json!({"type":"tag","chunkId":hex,"data":data})))
    };
    tag(&mut meadow, json!({"instanceId": instance})).unwrap();
    assert_eq!(meadow.tags[&instance].reason, "chosen");
    tag(
        &mut meadow,
        json!({"instanceId": instance, "name": "  Old Gnarly  "}),
    )
    .unwrap();
    assert_eq!(meadow.tags[&instance].name.as_deref(), Some("Old Gnarly"));
    assert_eq!(meadow.tags.len(), 1, "naming does not tag again");
    assert!(tag(&mut meadow, json!({"instanceId": "nobody"})).is_err());
}

#[test]
fn drought_selects_for_drought_tolerance_against_the_baseline() {
    let thirsty = || SpeciesDefinition {
        moisture_range: Range {
            min: 0.45,
            max: 0.9,
        },
        ..SpeciesDefinition::default()
    };
    let mut dry = world_with(7, thirsty());
    let mut watered = world_with(7, thirsty());
    dry.step(1).unwrap();
    watered.step(1).unwrap();
    let species = dry.definitions.keys().next().unwrap().clone();
    let baseline = &dry.baselines[&species];
    assert_eq!(baseline.tick, 1, "recorded when the site is first seen");
    let counted: u32 = baseline.traits["drought_tolerance"].iter().sum();
    assert_eq!(counted as usize, dry.components.organisms.len());
    let start = mean_drought_tolerance(&dry);

    for _ in 0..6 * 360 {
        for biome in dry.components.biomes.values_mut() {
            biome.moisture = 0.3;
        }
        dry.step(1).unwrap();
    }
    watered.step(6 * 360).unwrap();
    assert_eq!(dry.baselines[&species].tick, 1, "the baseline is kept");
    let (shifted, drifted) = (
        mean_drought_tolerance(&dry) - start,
        mean_drought_tolerance(&watered) - start,
    );
    assert!(shifted > 0.04, "six dry years moved the mean by {shifted}");
    assert!(drifted.abs() < 0.02, "watered drift {drifted}");
}

#[test]
fn seed_is_planted_by_the_site_it_came_from_and_the_plant_remembers_it() {
    let mut garden = world(3);
    let species = garden.definitions.keys().next().unwrap().clone();
    let seed = |origin: Option<&str>| Seed {
        species_id: species.clone(),
        x: 0.5,
        y: 0.5,
        viability: 1.0,
        maturity_ticks: 0,
        extra: [(
            "genetics".to_owned(),
            match origin {
                Some(site) => json!({"traits": {}, "generation": 1, "origin": site}),
                None => json!({"traits": {}, "generation": 0}),
            },
        )]
        .into(),
    };
    garden.inventory = vec![seed(None), seed(Some("meadow")), seed(Some("wetland"))];
    let pouch = garden.snapshot()["pouch"][&species].clone();
    assert_eq!(pouch, json!({"": 1, "meadow": 1, "wetland": 1}));

    let hex = garden
        .components
        .habitats
        .values()
        .next()
        .unwrap()
        .id
        .clone();
    let plant = |origin: &str| {
        command(json!({"type":"plant","chunkId":hex,"data":{"speciesId":species,"origin":origin}}))
    };
    garden.submit(plant("wetland")).unwrap();
    garden.submit(plant("meadow")).unwrap();
    assert!(
        garden.submit(plant("meadow")).is_err(),
        "no more meadow seed"
    );
    let origins: Vec<_> = garden.tags.values().map(|t| t.origin.clone()).collect();
    assert_eq!(
        origins,
        [Some("wetland".to_owned()), Some("meadow".to_owned())]
    );
    assert_eq!(garden.inventory.len(), 1, "the packet seed is left");
    assert!(garden.tags.values().all(|t| t.hex == hex));
}
