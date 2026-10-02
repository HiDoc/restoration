//! Worlds, species and readings the engine tests share. Each test file uses some of them.
#![allow(dead_code)]

use ecosim_core::{model::*, world::World};
use serde_json::{json, Value};

pub fn world(seed: u32) -> World {
    World::new(
        Config {
            master_seed: seed,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![],
    )
    .unwrap()
}

pub fn state(world: &World) -> Value {
    serde_json::to_value(world).unwrap()
}

pub fn world_with(seed: u32, definition: SpeciesDefinition) -> World {
    World::new(
        Config {
            master_seed: seed,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![definition],
    )
    .unwrap()
}

/// 0 = spring … 3 = winter, for the default 90-day seasons.
pub fn season_of(tick: u64) -> u64 {
    (tick / 90) % 4
}

pub fn clover(flowering: &[&str], fruiting: &[&str]) -> SpeciesDefinition {
    SpeciesDefinition {
        id: "clover".into(),
        pollination: "insect".into(),
        ecology: Some(Ecology {
            flowering_seasons: flowering.iter().map(|s| s.to_string()).collect(),
            fruiting_seasons: fruiting.iter().map(|s| s.to_string()).collect(),
            dormant_seasons: vec![],
        }),
        ..SpeciesDefinition::default()
    }
}

pub fn animal(id: &str, feeds_on: &str, hosts: &[&str], needs_host: bool) -> FaunaDefinition {
    FaunaDefinition {
        id: id.into(),
        group: if needs_host { "butterfly" } else { "bee" }.into(),
        active_seasons: vec!["spring".into(), "summer".into(), "autumn".into()],
        temperature_range: Range {
            min: -50.0,
            max: 50.0,
        },
        pollution_tolerance: 1.0,
        foraging_range: 1,
        capacity_per_forage: 0.6,
        forage: vec![FaunaLink {
            plant: feeds_on.into(),
            strength: 0.8,
            takes: "nectar".into(),
            pollinates: true,
            disperses: false,
        }],
        hosts: hosts.iter().map(|s| s.to_string()).collect(),
        needs_host,
        nests_in_boxes: false,
    }
}

pub fn with_fauna(seed: u32, plant: SpeciesDefinition, fauna: Vec<FaunaDefinition>) -> World {
    let mut world = world_with(seed, plant);
    world.set_fauna_definitions(fauna).unwrap();
    world
}

pub fn peak_abundance(world: &mut World, id: &str, ticks: u32) -> f64 {
    let mut peak: f64 = 0.0;
    for _ in 0..ticks {
        world.step(1).unwrap();
        let total: f64 = world
            .components
            .fauna
            .values()
            .filter_map(|p| p.get(id))
            .sum();
        peak = peak.max(total);
    }
    peak
}

/// Two bluebells of one genus and a clover of another, all flowering in spring and fruiting in summer, with
/// mature plants of each in one hex.
pub fn bluebell_patch(seed: u32) -> (World, String) {
    let plant = |id: &str, genus: &str, max_biomass: f64| SpeciesDefinition {
        id: id.into(),
        genus: genus.into(),
        max_biomass,
        pollination: "insect".into(),
        ecology: Some(Ecology {
            flowering_seasons: vec!["spring".into()],
            fruiting_seasons: vec!["summer".into()],
            dormant_seasons: vec![],
        }),
        ..SpeciesDefinition::default()
    };
    let mut world = World::new(
        Config {
            master_seed: seed,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![
            plant("clover", "Trifolium", 0.5),
            plant("native", "Hyacinthoides", 0.4),
            plant("spanish", "Hyacinthoides", 0.8),
        ],
    )
    .unwrap();
    let (&hex, habitat) = world.components.habitats.iter().next().unwrap();
    let id = habitat.id.clone();
    for species in ["native", "spanish", "native", "spanish"] {
        world.spawn(hex, species, 0.5, 0.5, 1.0);
    }
    (world, id)
}

/// Cross the first plant of `receiver` not yet hand-pollinated with the first other plant of `donor`.
pub fn cross(world: &mut World, hex: &str, receiver: &str, donor: &str) -> Result<(), String> {
    cross_with(world, hex, receiver, donor, json!({}))
}

pub fn cross_with(
    world: &mut World,
    hex: &str,
    receiver: &str,
    donor: &str,
    prediction: Value,
) -> Result<(), String> {
    let c = &world.components;
    let plant = |species: &str, skip: Option<&str>| {
        c.organisms
            .iter()
            .find(|(e, o)| {
                o.species_id == species
                    && c.habitats[&c.positions[e].chunk].id == hex
                    && Some(o.id.as_str()) != skip
                    && (skip.is_some() || c.reproduction[e].pollen.is_none())
            })
            .map(|(_, o)| o.id.clone())
            .unwrap()
    };
    let mother = plant(receiver, None);
    let father = plant(donor, Some(&mother));
    let data = json!({"mother": mother, "father": father, "prediction": prediction});
    world.submit(serde_json::from_value(json!({"type":"cross","chunkId":hex,"data":data})).unwrap())
}

pub fn pollinated(world: &World) -> Vec<&str> {
    world
        .components
        .reproduction
        .iter()
        .filter_map(|(entity, r)| {
            r.pollen
                .as_ref()
                .map(|_| world.components.organisms[entity].species_id.as_str())
        })
        .collect()
}

pub fn death_causes(world: &World) -> std::collections::BTreeSet<String> {
    world
        .events
        .iter()
        .filter(|e| e.kind == "species_die")
        .map(|e| e.data["cause"].as_str().unwrap_or("").to_owned())
        .collect()
}

/// Shape the land: `height(x, y)` for each hex.
pub fn shape(world: &mut World, height: impl Fn(i32, i32) -> f64) {
    for habitat in world.components.habitats.values_mut() {
        habitat.elevation = height(habitat.x, habitat.y);
    }
}

pub fn hex(world: &World, x: i32, y: i32) -> &Biome {
    let (entity, _) = world
        .components
        .habitats
        .iter()
        .find(|(_, h)| (h.x, h.y) == (x, y))
        .unwrap();
    &world.components.biomes[entity]
}

/// A 5×5 map whose only plants are a fixed clover patch in the given hexes (no seed, no runners).
pub fn clover_islands(seed: u32, hexes: &[(i32, i32)], fauna: Vec<FaunaDefinition>) -> World {
    let flowers = SpeciesDefinition {
        seed_production: 0.0,
        ..clover(&["spring", "summer"], &["autumn"])
    };
    let mut world = World::new(
        Config {
            master_seed: seed,
            world_width: 5,
            world_height: 5,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![flowers],
    )
    .unwrap();
    let c = &mut world.components;
    c.organisms.clear();
    c.positions.clear();
    c.growth.clear();
    c.reproduction.clear();
    for habitat in c.habitats.values_mut() {
        habitat.seeds.clear();
    }
    for &(x, y) in hexes {
        let (hex, _) = world
            .components
            .habitats
            .iter()
            .find(|(_, h)| (h.x, h.y) == (x, y))
            .map(|(e, h)| (*e, h.id.clone()))
            .unwrap();
        for _ in 0..4 {
            world.spawn(hex, "clover", 0.5, 0.5, 1.0);
        }
    }
    world.set_fauna_definitions(fauna).unwrap();
    world
}

pub fn ranging(mut animal: FaunaDefinition, range: u32) -> FaunaDefinition {
    animal.foraging_range = range;
    animal
}

pub fn rare(world: &World) -> Vec<&Value> {
    world
        .events
        .iter()
        .filter(|e| e.kind == "rare_event")
        .map(|e| &e.data)
        .collect()
}

pub fn births(world: &World, source: &str) -> usize {
    world
        .events
        .iter()
        .filter(|e| e.kind == "species_spawn" && e.data["source"] == source)
        .count()
}

pub fn command(json: Value) -> Command {
    serde_json::from_value(json).unwrap()
}

pub fn mean_drought_tolerance(world: &World) -> f64 {
    let values: Vec<f64> = world
        .components
        .organisms
        .values()
        .map(|o| {
            o.extra["genetics"]["traits"]["drought_tolerance"]
                .as_f64()
                .unwrap()
        })
        .collect();
    values.iter().sum::<f64>() / values.len() as f64
}

pub fn fungus(id: &str, lifestyle: &str, host: &str, seasons: &[&str]) -> FungusDefinition {
    FungusDefinition {
        id: id.into(),
        lifestyle: lifestyle.into(),
        hosts: vec![host.into()],
        fruiting_seasons: seasons.iter().map(|s| s.to_string()).collect(),
    }
}

pub fn birches(seed: u32, fungi: Vec<FungusDefinition>) -> World {
    let tree = SpeciesDefinition {
        id: "birch".into(),
        category: "tree".into(),
        moisture_range: Range { min: 0.4, max: 0.9 },
        ..SpeciesDefinition::default()
    };
    let mut w = world_with(seed, tree);
    w.set_fungus_definitions(fungi).unwrap();
    w
}

pub fn mean_health(w: &World) -> f64 {
    w.components.growth.values().map(|g| g.health).sum::<f64>() / w.components.growth.len() as f64
}

/// A three-hex slope (high, middle, foot), with a willow and a birch on the high bank above the middle hex.
pub fn beaver_slope(seed: u32, food: bool) -> World {
    let tree = |id: &str, genus: &str| SpeciesDefinition {
        id: id.into(),
        genus: genus.into(),
        category: "tree".into(),
        lifespan_ticks: 100_000,
        ..SpeciesDefinition::default()
    };
    let mut world = World::new(
        Config {
            master_seed: seed,
            world_width: 3,
            world_height: 1,
            rare_events: false,
            ..Config::default()
        },
        vec![],
        vec![tree("willow", "Salix"), tree("birch", "Betula")],
    )
    .unwrap();
    shape(&mut world, |x, _| 1.0 - x as f64 * 0.5);
    for biome in world.components.biomes.values_mut() {
        biome.moisture = 0.9;
    }
    // Only the trees placed here: none, or a willow and a birch on the bank (trees in the pond itself drown).
    let plants: Vec<_> = world.components.organisms.keys().copied().collect();
    for plant in plants {
        world.despawn(plant);
    }
    if food {
        let bank = *world
            .components
            .habitats
            .iter()
            .find(|(_, h)| (h.x, h.y) == (0, 0))
            .unwrap()
            .0;
        world.spawn(bank, "willow", 0.5, 0.5, 2.0);
        world.spawn(bank, "birch", 0.5, 0.5, 3.0);
    }
    world
}

pub fn release(world: &mut World, hex: &str) -> Result<(), String> {
    world.submit(command(json!({"type":"beaver","chunkId":hex,"data":{}})))
}
