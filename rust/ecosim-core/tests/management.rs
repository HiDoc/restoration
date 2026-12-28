//! Managing the land: coppicing, the hay cut and nest boxes.
mod common;

use common::*;
use ecosim_core::{model::*, world::World};
use serde_json::json;

fn manage(world: &mut World, kind: &str, hex: &str) -> Result<(), String> {
    world.submit(command(json!({"type": kind, "chunkId": hex, "data": {}})))
}

fn biomass_of(world: &World, id: &str) -> Vec<f64> {
    world
        .components
        .organisms
        .iter()
        .filter(|(_, o)| o.species_id == id)
        .map(|(e, _)| world.components.growth[e].biomass)
        .collect()
}

#[test]
fn coppicing_cuts_willow_to_the_stump_and_leaves_birch_standing() {
    let mut wood = beaver_slope(3, true);
    let (willow, birch) = (biomass_of(&wood, "willow"), biomass_of(&wood, "birch"));
    manage(&mut wood, "coppice", "chunk_0_0").unwrap();
    assert!(
        (biomass_of(&wood, "willow")[0] - willow[0] * 0.1).abs() < 1e-9,
        "cut to the stump"
    );
    assert_eq!(biomass_of(&wood, "birch"), birch, "birch does not coppice");
    assert!(
        hex(&wood, 0, 0).deadwood > 0.0,
        "the cut wood is left lying"
    );
    assert!(
        manage(&mut wood, "coppice", "chunk_0_0").is_err(),
        "nothing stout left to cut"
    );
    assert!(
        manage(&mut wood, "coppice", "chunk_1_0").is_err(),
        "no coppice in this hex"
    );
}

#[test]
fn a_hay_cut_takes_the_sward_back_kills_tree_seedlings_and_carries_nutrients_off() {
    let plant = |id: &str, category: &str, max: f64| SpeciesDefinition {
        id: id.into(),
        category: category.into(),
        max_biomass: max,
        lifespan_ticks: 100_000,
        ..SpeciesDefinition::default()
    };
    let mut meadow = World::new(
        Config {
            master_seed: 4,
            world_width: 2,
            world_height: 1,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![plant("knapweed", "herb", 1.0), plant("oak", "tree", 20.0)],
    )
    .unwrap();
    let plants: Vec<_> = meadow.components.organisms.keys().copied().collect();
    for plant in plants {
        meadow.despawn(plant);
    }
    assert!(
        manage(&mut meadow, "hay_cut", "chunk_0_0").is_err(),
        "nothing to cut"
    );
    let field = *meadow
        .components
        .habitats
        .iter()
        .find(|(_, h)| (h.x, h.y) == (0, 0))
        .unwrap()
        .0;
    meadow.spawn(field, "knapweed", 0.5, 0.5, 1.0);
    meadow.spawn(field, "oak", 0.5, 0.5, 0.01);
    let (sward, soil) = (biomass_of(&meadow, "knapweed")[0], hex(&meadow, 0, 0).soil);

    manage(&mut meadow, "hay_cut", "chunk_0_0").unwrap();
    assert!(
        (biomass_of(&meadow, "knapweed")[0] - 0.1).abs() < 1e-9 && sward > 0.1,
        "cut to stubble"
    );
    assert!(
        biomass_of(&meadow, "oak").is_empty(),
        "the oak seedling is cut"
    );
    assert!(death_causes(&meadow).contains("cut"));
    assert!(
        (hex(&meadow, 0, 0).soil - (soil - 0.03)).abs() < 1e-9,
        "the hay takes nutrients away"
    );
}

#[test]
fn a_nest_box_lets_hole_nesting_birds_breed_as_an_old_tree_would() {
    let mut tit = animal("blue_tit", "clover", &[], false);
    tit.group = "bird".into();
    tit.nests_in_boxes = true;
    let mut boxed = with_fauna(5, clover(&["spring", "summer"], &["autumn"]), vec![tit]);
    let mut bare = boxed.clone();
    manage(&mut boxed, "nest_box", "chunk_0_0").unwrap();
    assert!(
        manage(&mut boxed, "nest_box", "chunk_0_0").is_err(),
        "one box a hex"
    );
    assert!(hex(&boxed, 0, 0).nest_box);
    let (with_box, without) = (
        peak_abundance(&mut boxed, "blue_tit", 120),
        peak_abundance(&mut bare, "blue_tit", 120),
    );
    assert!(
        with_box > without,
        "{with_box} with a box, {without} without"
    );
}

#[test]
fn a_restored_site_gives_seed_born_there_from_its_seed_bank() {
    let mut site = world_with(6, clover(&["spring"], &["summer"]));
    site.config.site = "meadow".into();
    let seed = |species: &str, origin: &str| Seed {
        species_id: species.into(),
        x: 0.5,
        y: 0.5,
        viability: 0.9,
        maturity_ticks: 0,
        extra: [("genetics".to_owned(), json!({ "origin": origin }))].into(),
    };
    let bank = site.components.habitats.values_mut().next().unwrap();
    bank.seeds = vec![
        seed("clover", "meadow"),
        seed("clover", "meadow"),
        seed("clover", "meadow"),
        seed("clover", "chalk"),
        seed("grass", "meadow"),
    ];
    let before = site.inventory.len();
    site.save_seed(1, 5);
    let taken: Vec<_> = site.inventory[before..]
        .iter()
        .map(|s| (s.species_id.clone(), s.extra["genetics"]["origin"].clone()))
        .collect();
    assert_eq!(
        taken,
        vec![("clover".to_owned(), json!("meadow")); 3],
        "only the commonest kind, only seed set here"
    );
    let left: Vec<_> = site
        .components
        .habitats
        .values()
        .flat_map(|h| &h.seeds)
        .map(|s| s.species_id.clone())
        .collect();
    assert_eq!(
        left.iter().filter(|s| *s == "clover").count(),
        1,
        "seed from elsewhere stays in the soil"
    );
    assert!(left.contains(&"grass".to_owned()));
}

#[test]
fn shrubs_shade_the_herbs_beneath_them_until_coppiced() {
    let plant = |id: &str, category: &str, genus: &str, max: f64| SpeciesDefinition {
        id: id.into(),
        category: category.into(),
        genus: genus.into(),
        max_biomass: max,
        light_requirement: 0.7,
        lifespan_ticks: 100_000,
        ..SpeciesDefinition::default()
    };
    let mut field = World::new(
        Config {
            master_seed: 7,
            world_width: 2,
            world_height: 1,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![
            plant("cowslip", "herb", "Primula", 0.3),
            plant("hawthorn", "shrub", "Crataegus", 4.0),
        ],
    )
    .unwrap();
    let plants: Vec<_> = field.components.organisms.keys().copied().collect();
    for plant in plants {
        field.despawn(plant);
    }
    let at = |w: &World, x: i32| {
        *w.components
            .habitats
            .iter()
            .find(|(_, h)| (h.x, h.y) == (x, 0))
            .unwrap()
            .0
    };
    let (scrub, open) = (at(&field, 0), at(&field, 1));
    for _ in 0..12 {
        field.spawn(scrub, "hawthorn", 0.5, 0.5, 1.0);
    }
    field.spawn(scrub, "cowslip", 0.5, 0.5, 0.5);
    field.spawn(open, "cowslip", 0.5, 0.5, 0.5);
    field.step(30).unwrap();
    assert!(hex(&field, 0, 0).shrub_cover > 0.5, "a thicket");
    assert_eq!(
        hex(&field, 0, 0).canopy,
        0.0,
        "shrubs are not a wood's canopy"
    );
    let health = |w: &World, chunk| {
        w.components
            .organisms
            .iter()
            .find(|(e, o)| o.species_id == "cowslip" && w.components.positions[e].chunk == chunk)
            .map(|(e, _)| w.components.growth[e].health)
            .unwrap()
    };
    assert!(
        health(&field, scrub) < health(&field, open),
        "the cowslip under the thicket suffers"
    );
    manage(&mut field, "coppice", "chunk_0_0").unwrap();
    field.step(1).unwrap();
    assert!(
        hex(&field, 0, 0).shrub_cover < 0.2,
        "coppiced, light reaches the ground"
    );
}

#[test]
fn sowing_in_a_full_hex_clears_a_patch_of_the_commonest_plant_but_never_a_tagged_one() {
    let plant = |id: &str| SpeciesDefinition {
        id: id.into(),
        max_biomass: 1.0,
        lifespan_ticks: 100_000,
        ..SpeciesDefinition::default()
    };
    let mut wood = World::new(
        Config {
            master_seed: 4,
            world_width: 1,
            world_height: 1,
            max_population_per_chunk: 4,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![plant("grass"), plant("nettle"), plant("primrose")],
    )
    .unwrap();
    let plants: Vec<_> = wood.components.organisms.keys().copied().collect();
    for plant in plants {
        wood.despawn(plant);
    }
    let floor = *wood.components.habitats.keys().next().unwrap();
    wood.spawn(floor, "nettle", 0.5, 0.5, 0.01);
    let smallest = wood.spawn(floor, "grass", 0.5, 0.5, 0.1);
    wood.spawn(floor, "grass", 0.5, 0.5, 0.2);
    wood.spawn(floor, "grass", 0.5, 0.5, 0.3);
    let followed = wood.components.organisms[&smallest].id.clone();
    wood.submit(command(
        json!({"type": "tag", "chunkId": "chunk_0_0", "data": {"instanceId": followed}}),
    ))
    .unwrap();
    let sow = |wood: &mut World| {
        wood.submit(command(
            json!({"type": "plant", "chunkId": "chunk_0_0", "data": {"speciesId": "primrose"}}),
        ))
    };

    assert!(sow(&mut wood).is_err(), "no seed in the pouch");
    assert_eq!(biomass_of(&wood, "grass").len(), 3, "so nothing is cleared");

    wood.add_seeds([("primrose".to_string(), 1)].into())
        .unwrap();
    sow(&mut wood).unwrap();
    assert_eq!(biomass_of(&wood, "primrose").len(), 1, "the seed has room");
    assert_eq!(
        biomass_of(&wood, "grass"),
        [0.1, 0.3],
        "the smallest untagged grass made way, not the tagged one"
    );
    assert_eq!(
        biomass_of(&wood, "nettle").len(),
        1,
        "the rarer plant stays"
    );
    assert!(death_causes(&wood).contains("cut"));
}
