//! Small deterministic restoration scenario layered over the shared ecological simulation.

use ecosim_core::{
    model::{
        Biome, ChunkSnapshot, Climate, Command, Config, FaunaDefinition, FaunaLink,
        FungusDefinition, Range, SpeciesDefinition, SpeciesInstance,
    },
    world::World,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const SAVE_VERSION: u32 = 1;
const SITE_ID: &str = "north_marsh_restoration";
const RADIUS: i32 = 4;
const MAX_SAVE_BYTES: usize = 64 * 1024 * 1024;
const MAX_ADVANCE_TICKS: u32 = 10_000;
const MAX_RETAINED_EVENTS: usize = 4_096;
const STARTER_SPECIES: [&str; 5] = [
    "common_grass",
    "white_clover",
    "wild_bluebell",
    "yarrow",
    "meadowsweet",
];

/// The four initial restoration tools, all backed by authoritative core commands.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    NativePlanting,
    Cleanse,
    Irrigate,
    Habitat,
}

impl Tool {
    pub const ALL: [Self; 4] = [
        Self::NativePlanting,
        Self::Cleanse,
        Self::Irrigate,
        Self::Habitat,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::NativePlanting => "Native planting",
            Self::Cleanse => "Cleanse soil",
            Self::Irrigate => "Irrigate",
            Self::Habitat => "Nest box",
        }
    }
}

/// Read-only data for drawing and selecting one axial hex.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TileSnapshot {
    pub id: String,
    pub q: i32,
    pub r: i32,
    pub biome: String,
    pub elevation: f64,
    pub moisture: f64,
    pub standing_water: f64,
    pub pollution: f64,
    pub vitality: f64,
    pub canopy: f64,
    pub shrub_cover: f64,
    pub deadwood: f64,
    pub species_count: usize,
    pub plant_count: usize,
    pub nest_box: bool,
    pub plants: Vec<PlantSnapshot>,
    pub fauna: Vec<FaunaCount>,
    pub fungi: Vec<FungusCount>,
}

/// Aggregated living vegetation of a tile, derived from core organism components.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantSnapshot {
    pub species_id: String,
    pub abundance: usize,
    pub biomass: f64,
    pub health: f64,
    /// Relative height from 0 (ground cover) to 1 (mature canopy).
    pub height: f64,
    pub canopy_layer: String,
    /// Stable renderer palette key: grass, flower, tree, shrub, fern, or moss.
    pub color_category: String,
}

/// Abundance of one core-defined fauna species or site resident in a tile.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaunaCount {
    pub species_id: String,
    pub group: String,
    pub abundance: f64,
}

/// Mycelium amount and current fruiting state for a catalogue-defined fungus.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FungusCount {
    pub species_id: String,
    pub abundance: f64,
    pub fruiting: bool,
}

/// Site-wide fauna counts aggregated from tile populations and the core beaver state.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WildlifeSnapshot {
    pub by_species: Vec<FaunaCount>,
    pub by_group: BTreeMap<String, f64>,
}

/// Site-wide indicators. These never stop or gate the simulation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub mean_vitality: f64,
    pub mean_pollution: f64,
    pub total_plants: usize,
    pub restored_tile_count: usize,
    pub sim_day: f64,
}

/// Informational guidance derived from the current site state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Milestone {
    ProtectTheRefuge,
    BringBackNativePlants,
    ConnectHabitat,
    RecoverTheLandscape,
}

impl Milestone {
    pub fn title(self) -> &'static str {
        match self {
            Self::ProtectTheRefuge => "Protect the surviving refuge",
            Self::BringBackNativePlants => "Bring back native plants",
            Self::ConnectHabitat => "Connect habitat patches",
            Self::RecoverTheLandscape => "Watch the landscape recover",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::ProtectTheRefuge => "Improve soil and water around the small surviving meadow.",
            Self::BringBackNativePlants => {
                "Sow native species into damaged ground and let them establish."
            }
            Self::ConnectHabitat => {
                "Restore neighboring hexes so plants and wildlife can move through the site."
            }
            Self::RecoverTheLandscape => {
                "Keep monitoring the recovering mosaic as ecological change continues."
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveFile {
    save_version: u32,
    scenario: String,
    world: World,
}

/// An open-ended restoration session. There is no budget or terminal success state.
#[derive(Clone, Debug)]
pub struct Session {
    world: World,
}

impl Session {
    /// Create the deterministic 61-hex degraded marsh and its small surviving refuge.
    pub fn new() -> Result<Self, String> {
        let catalogue = catalogue()?;
        let definitions = catalogue_definitions(&catalogue)?;
        let definition_ids: BTreeSet<_> = definitions.iter().map(|d| d.id.as_str()).collect();
        for id in STARTER_SPECIES {
            if !definition_ids.contains(id) {
                return Err(format!(
                    "Restoration catalogue is missing required species: {id}"
                ));
            }
        }

        let config = Config {
            world_width: 9,
            world_height: 9,
            master_seed: 87421,
            season_length_ticks: 90,
            time_per_tick_minutes: 1440,
            max_population_per_chunk: 64,
            site: SITE_ID.into(),
            rare_events: false,
        };
        let mut world = World::new(config, scenario_chunks(), definitions)?;
        world.set_fauna_definitions(catalogue_fauna(&catalogue)?)?;
        world.set_fungus_definitions(catalogue_fungi(&catalogue)?)?;
        seed_restoration_wildlife(&mut world);
        seed_restoration_fungi(&mut world);
        release_restoration_beaver(&mut world)?;
        Ok(Self { world })
    }

    /// Advance ecological time by a fixed number of whole days.
    pub fn advance(&mut self, ticks: u32) -> Result<(), String> {
        if ticks > MAX_ADVANCE_TICKS {
            return Err(format!(
                "A single restoration advance may be at most {MAX_ADVANCE_TICKS} days"
            ));
        }
        self.world.step(ticks)?;
        self.trim_events();
        Ok(())
    }

    /// Apply one intervention to a tile. The simulation remains open after any ecological collapse.
    pub fn apply_intervention(&mut self, tile_id: &str, tool: Tool) -> Result<(), String> {
        self.submit_intervention(tile_id, tool, None)?;
        self.trim_events();
        Ok(())
    }

    /// Queue an intervention at an absolute simulation tick. Saves preserve queued actions.
    pub fn schedule_intervention(
        &mut self,
        tile_id: &str,
        tool: Tool,
        at_tick: u64,
    ) -> Result<(), String> {
        self.submit_intervention(tile_id, tool, Some(at_tick))?;
        self.trim_events();
        Ok(())
    }

    fn submit_intervention(
        &mut self,
        tile_id: &str,
        tool: Tool,
        tick: Option<u64>,
    ) -> Result<(), String> {
        let tile = self
            .world
            .components
            .habitats
            .values()
            .find(|tile| tile.id == tile_id)
            .ok_or_else(|| format!("Unknown restoration tile: {tile_id}"))?;

        let kind = match tool {
            Tool::NativePlanting => "plant",
            Tool::Cleanse => "cleanse",
            Tool::Irrigate => "irrigate",
            Tool::Habitat => "nest_box",
        };
        let data = match tool {
            Tool::NativePlanting => {
                let moisture = self
                    .world
                    .components
                    .biomes
                    .iter()
                    .find(|(id, _)| self.world.components.habitats[id].id == tile_id)
                    .map(|(_, biome)| biome.moisture)
                    .unwrap_or(0.4);
                let species_id = if moisture > 0.58 {
                    "meadowsweet"
                } else if moisture > 0.45 {
                    "white_clover"
                } else if (tile.x + tile.y) % 2 == 0 {
                    "wild_bluebell"
                } else {
                    "common_grass"
                };
                self.world.add_seeds([(species_id.to_string(), 1)].into())?;
                json!({ "speciesId": species_id, "amount": 1.0 })
            }
            Tool::Cleanse => json!({ "amount": 0.24 }),
            Tool::Irrigate => json!({ "amount": 0.28 }),
            Tool::Habitat => json!({}),
        };

        self.world.submit(Command {
            tick,
            kind: kind.into(),
            chunk_id: tile_id.into(),
            x: 0.5,
            y: 0.5,
            data,
            player_id: None,
        })
    }

    /// Return tiles in stable id order with read-only visual ecology projections.
    pub fn snapshot(&self) -> Vec<TileSnapshot> {
        let mut tiles: Vec<_> = self
            .world
            .components
            .habitats
            .iter()
            .map(|(entity, habitat)| {
                let biome = &self.world.components.biomes[entity];
                let mut grouped = BTreeMap::<String, (usize, f64, f64, f64)>::new();
                for (plant_entity, position) in &self.world.components.positions {
                    if position.chunk != *entity {
                        continue;
                    }
                    let Some(plant) = self.world.components.organisms.get(plant_entity) else {
                        continue;
                    };
                    let growth = &self.world.components.growth[plant_entity];
                    let aggregate = grouped.entry(plant.species_id.clone()).or_default();
                    aggregate.0 += 1;
                    aggregate.1 += growth.biomass;
                    aggregate.2 += growth.health;
                    aggregate.3 += plant_height(&self.world, &plant.species_id, growth.biomass);
                }
                let plants: Vec<_> = grouped
                    .into_iter()
                    .map(|(species_id, (abundance, biomass, health, height))| {
                        let definition = &self.world.definitions[&species_id];
                        PlantSnapshot {
                            species_id: species_id.clone(),
                            abundance,
                            biomass,
                            health: health / abundance as f64,
                            height: height / abundance as f64,
                            canopy_layer: canopy_layer(&definition.category).into(),
                            color_category: plant_color_category(&definition.category, &species_id),
                        }
                    })
                    .collect();
                let mut fauna: Vec<FaunaCount> = self
                    .world
                    .components
                    .fauna
                    .get(entity)
                    .into_iter()
                    .flatten()
                    .filter(|(_, abundance)| **abundance >= 0.05)
                    .filter_map(|(species_id, abundance)| {
                        self.world
                            .fauna_definitions
                            .get(species_id)
                            .map(|definition| FaunaCount {
                                species_id: species_id.clone(),
                                group: definition.group.clone(),
                                abundance: *abundance,
                            })
                    })
                    .collect();
                if self
                    .world
                    .beaver
                    .as_ref()
                    .is_some_and(|beaver| !beaver.left && beaver.hex == habitat.id)
                {
                    fauna.push(FaunaCount {
                        species_id: "castor_fiber".into(),
                        group: "beaver".into(),
                        abundance: 1.0,
                    });
                }
                fauna.sort_by(|a, b| a.species_id.cmp(&b.species_id));
                let fungi = self
                    .world
                    .fungi
                    .get(entity)
                    .into_iter()
                    .flatten()
                    .filter(|(_, abundance)| **abundance >= 0.01)
                    .map(|(species_id, abundance)| FungusCount {
                        species_id: species_id.clone(),
                        abundance: *abundance,
                        fruiting: *abundance >= 0.3
                            && self.world.fungus_definitions.get(species_id).is_some_and(
                                |definition| {
                                    definition
                                        .fruiting_seasons
                                        .iter()
                                        .any(|season| season == self.world.season())
                                },
                            ),
                    })
                    .collect();
                let species_count = plants.len();
                let plant_count = plants.iter().map(|plant| plant.abundance).sum();
                TileSnapshot {
                    id: habitat.id.clone(),
                    q: habitat.x - habitat.y.div_euclid(2) - 2,
                    r: habitat.y - RADIUS,
                    biome: habitat
                        .extra
                        .get("restorationBiome")
                        .and_then(Value::as_str)
                        .unwrap_or("damaged wetland")
                        .into(),
                    elevation: habitat.elevation,
                    moisture: biome.moisture,
                    standing_water: biome.standing_water,
                    pollution: biome.pollution,
                    vitality: biome.vitality,
                    canopy: biome.canopy,
                    shrub_cover: biome.shrub_cover,
                    deadwood: biome.deadwood,
                    species_count,
                    plant_count,
                    nest_box: biome.nest_box,
                    plants,
                    fauna,
                    fungi,
                }
            })
            .collect();
        tiles.sort_by(|a, b| a.id.cmp(&b.id));
        tiles
    }

    /// Aggregate catalogue-defined animals by species and ecological group.
    pub fn wildlife_snapshot(&self) -> WildlifeSnapshot {
        let mut totals = BTreeMap::<String, f64>::new();
        for populations in self.world.components.fauna.values() {
            for (species_id, abundance) in populations {
                *totals.entry(species_id.clone()).or_default() += abundance;
            }
        }
        let mut by_species: Vec<_> = totals
            .into_iter()
            .filter(|(_, abundance)| *abundance >= 0.05)
            .filter_map(|(species_id, abundance)| {
                self.world
                    .fauna_definitions
                    .get(&species_id)
                    .map(|definition| FaunaCount {
                        species_id,
                        group: definition.group.clone(),
                        abundance,
                    })
            })
            .collect();
        if self
            .world
            .beaver
            .as_ref()
            .is_some_and(|beaver| !beaver.left)
        {
            by_species.push(FaunaCount {
                species_id: "castor_fiber".into(),
                group: "beaver".into(),
                abundance: 1.0,
            });
        }
        by_species.sort_by(|a, b| a.species_id.cmp(&b.species_id));
        let mut by_group = BTreeMap::new();
        for species in &by_species {
            *by_group.entry(species.group.clone()).or_insert(0.0) += species.abundance;
        }
        WildlifeSnapshot {
            by_species,
            by_group,
        }
    }

    pub fn metrics(&self) -> Metrics {
        let tiles = self.snapshot();
        let n = tiles.len().max(1) as f64;
        Metrics {
            mean_vitality: tiles.iter().map(|tile| tile.vitality).sum::<f64>() / n,
            mean_pollution: tiles.iter().map(|tile| tile.pollution).sum::<f64>() / n,
            total_plants: tiles.iter().map(|tile| tile.plant_count).sum(),
            restored_tile_count: tiles
                .iter()
                .filter(|tile| {
                    tile.vitality >= 0.55 && tile.pollution <= 0.32 && tile.species_count > 0
                })
                .count(),
            sim_day: self.world.elapsed_minutes as f64 / 1440.0,
        }
    }

    pub fn milestone(&self) -> Milestone {
        let metrics = self.metrics();
        if metrics.restored_tile_count >= 30 {
            Milestone::RecoverTheLandscape
        } else if metrics.restored_tile_count >= 10 {
            Milestone::ConnectHabitat
        } else if metrics.total_plants >= 8 {
            Milestone::BringBackNativePlants
        } else {
            Milestone::ProtectTheRefuge
        }
    }

    pub fn tick(&self) -> u64 {
        self.world.tick
    }

    fn trim_events(&mut self) {
        let excess = self.world.events.len().saturating_sub(MAX_RETAINED_EVENTS);
        if excess > 0 {
            self.world.events.drain(..excess);
        }
    }

    pub fn save(&self) -> Result<String, String> {
        let save = serde_json::to_string(&SaveFile {
            save_version: SAVE_VERSION,
            scenario: SITE_ID.into(),
            world: self.world.clone(),
        })
        .map_err(|error| format!("Could not encode restoration save: {error}"))?;
        if save.len() > MAX_SAVE_BYTES {
            return Err("Restoration save exceeds the 64 MiB limit".into());
        }
        Ok(save)
    }

    /// Load only recognized restoration saves, then validate the authoritative core state.
    pub fn load(save: &str) -> Result<Self, String> {
        if save.len() > MAX_SAVE_BYTES {
            return Err("Restoration save exceeds the 64 MiB limit".into());
        }
        let parsed: SaveFile = serde_json::from_str(save)
            .map_err(|error| format!("Invalid restoration save: {error}"))?;
        if parsed.save_version != SAVE_VERSION || parsed.scenario != SITE_ID {
            return Err("Unsupported restoration save version or scenario".into());
        }
        if parsed.world.config.site != SITE_ID
            || parsed.world.config.world_width != 9
            || parsed.world.config.world_height != 9
        {
            return Err("Restoration save has incompatible world settings".into());
        }
        validate_scenario_geometry(&parsed.world)?;
        parsed.world.validate_state()?;
        Ok(Self {
            world: parsed.world,
        })
    }
}

fn plant_height(world: &World, species_id: &str, biomass: f64) -> f64 {
    let Some(definition) = world.definitions.get(species_id) else {
        return 0.05;
    };
    let fraction = (biomass / definition.max_biomass.max(0.01)).clamp(0.0, 1.0);
    let stature: f64 = match definition.category.as_str() {
        "tree" => 0.35 + fraction * 0.65,
        "shrub" => 0.18 + fraction * 0.42,
        "fern" => 0.08 + fraction * 0.24,
        "moss" => 0.02 + fraction * 0.04,
        _ if definition.category == "grass" => 0.04 + fraction * 0.12,
        _ => 0.08 + fraction * 0.32,
    };
    stature.clamp(0.0, 1.0)
}

fn canopy_layer(category: &str) -> &'static str {
    match category {
        "tree" => "canopy",
        "shrub" => "shrub",
        "grass" | "moss" => "ground",
        _ => "understory",
    }
}

fn plant_color_category(category: &str, species_id: &str) -> String {
    match category {
        "tree" => "tree",
        "shrub" => "shrub",
        "fern" => "fern",
        "moss" => "moss",
        "grass" => "grass",
        _ if matches!(
            species_id,
            "white_clover"
                | "yarrow"
                | "marsh_marigold"
                | "yellow_flag"
                | "purple_loosestrife"
                | "meadowsweet"
                | "wild_bluebell"
        ) =>
        {
            "flower"
        }
        _ => "herb",
    }
    .into()
}

fn catalogue() -> Result<Value, String> {
    serde_json::from_str(include_str!("../../../src/database/catalogue.json"))
        .map_err(|error| format!("Could not read species catalogue: {error}"))
}

fn catalogue_definitions(data: &Value) -> Result<Vec<SpeciesDefinition>, String> {
    let plants = data
        .get("plants")
        .cloned()
        .ok_or("Species catalogue has no plants list")?;
    serde_json::from_value(plants)
        .map_err(|error| format!("Could not load species definitions: {error}"))
}

#[derive(Deserialize)]
struct PollinatorRecord {
    id: String,
    pollinator_group: String,
    flight_seasons: String,
    temp_min: f64,
    temp_max: f64,
    pollution_tolerance: f64,
    foraging_range: u32,
}

#[derive(Deserialize)]
struct BirdRecord {
    id: String,
    body_mass_g: f64,
    diet_type: String,
    migration_pattern: String,
    temp_range_min: f64,
    temp_range_max: f64,
}

#[derive(Deserialize)]
struct InteractionRecord {
    species_a_id: String,
    species_b_id: String,
    interaction_type: String,
    interaction_strength: f64,
}

#[derive(Deserialize)]
struct FungusRecord {
    id: String,
    lifestyle: String,
    fruiting_seasons: String,
}

fn catalogue_fauna(data: &Value) -> Result<Vec<FaunaDefinition>, String> {
    let interactions: Vec<InteractionRecord> = serde_json::from_value(
        data.get("interactions")
            .cloned()
            .ok_or("Species catalogue has no interactions list")?,
    )
    .map_err(|error| format!("Could not load ecological interactions: {error}"))?;
    let pollinators: Vec<PollinatorRecord> = serde_json::from_value(
        data.get("pollinators")
            .cloned()
            .ok_or("Species catalogue has no pollinators list")?,
    )
    .map_err(|error| format!("Could not load pollinator definitions: {error}"))?;
    let birds: Vec<BirdRecord> = serde_json::from_value(
        data.get("birds")
            .cloned()
            .ok_or("Species catalogue has no birds list")?,
    )
    .map_err(|error| format!("Could not load bird definitions: {error}"))?;

    let mut fauna = Vec::new();
    for pollinator in pollinators {
        let active_seasons = serde_json::from_str(&pollinator.flight_seasons)
            .map_err(|error| format!("Invalid seasons for {}: {error}", pollinator.id))?;
        let forage = interactions
            .iter()
            .filter(|link| {
                link.species_b_id == pollinator.id && link.interaction_type == "pollination"
            })
            .map(|link| FaunaLink {
                plant: link.species_a_id.clone(),
                strength: link.interaction_strength,
                takes: "nectar".into(),
                pollinates: true,
                disperses: false,
            })
            .collect();
        let hosts = interactions
            .iter()
            .filter(|link| {
                link.species_b_id == pollinator.id && link.interaction_type == "larval_host"
            })
            .map(|link| link.species_a_id.clone())
            .collect();
        fauna.push(FaunaDefinition {
            id: pollinator.id,
            group: pollinator.pollinator_group.clone(),
            active_seasons,
            temperature_range: Range {
                min: pollinator.temp_min,
                max: pollinator.temp_max,
            },
            pollution_tolerance: pollinator.pollution_tolerance,
            foraging_range: pollinator.foraging_range,
            capacity_per_forage: 0.6,
            forage,
            needs_host: matches!(pollinator.pollinator_group.as_str(), "butterfly" | "moth"),
            hosts,
            nests_in_boxes: false,
        });
    }
    for bird in birds {
        let forage = interactions
            .iter()
            .filter(|link| {
                link.species_b_id == bird.id
                    && matches!(link.interaction_type.as_str(), "seed_dispersal" | "feeding")
            })
            .map(|link| {
                let disperses = link.interaction_type == "seed_dispersal";
                let takes = if disperses {
                    "fruit"
                } else if bird.diet_type == "granivore" {
                    "seed"
                } else if bird.diet_type == "insectivore" {
                    "insects"
                } else {
                    "seed"
                };
                FaunaLink {
                    plant: link.species_a_id.clone(),
                    strength: link.interaction_strength,
                    takes: takes.into(),
                    pollinates: false,
                    disperses,
                }
            })
            .collect();
        let hosts = interactions
            .iter()
            .filter(|link| link.species_b_id == bird.id && link.interaction_type == "nesting")
            .map(|link| link.species_a_id.clone())
            .collect();
        fauna.push(FaunaDefinition {
            id: bird.id.clone(),
            group: "bird".into(),
            active_seasons: if bird.migration_pattern == "long_distance" {
                vec!["spring".into(), "summer".into()]
            } else {
                vec![
                    "spring".into(),
                    "summer".into(),
                    "autumn".into(),
                    "winter".into(),
                ]
            },
            temperature_range: Range {
                min: bird.temp_range_min,
                max: bird.temp_range_max,
            },
            pollution_tolerance: 0.5,
            foraging_range: if bird.body_mass_g > 150.0 { 2 } else { 1 },
            capacity_per_forage: 0.35,
            forage,
            hosts,
            needs_host: false,
            nests_in_boxes: matches!(bird.id.as_str(), "blue_tit" | "great_tit" | "nuthatch"),
        });
    }
    Ok(fauna)
}

fn catalogue_fungi(data: &Value) -> Result<Vec<FungusDefinition>, String> {
    let fungi: Vec<FungusRecord> = serde_json::from_value(
        data.get("fungi")
            .cloned()
            .ok_or("Species catalogue has no fungi list")?,
    )
    .map_err(|error| format!("Could not load fungus definitions: {error}"))?;
    let interactions: Vec<InteractionRecord> = serde_json::from_value(
        data.get("interactions")
            .cloned()
            .ok_or("Species catalogue has no interactions list")?,
    )
    .map_err(|error| format!("Could not load ecological interactions: {error}"))?;
    fungi
        .into_iter()
        .map(|fungus| {
            Ok(FungusDefinition {
                hosts: interactions
                    .iter()
                    .filter(|link| link.species_b_id == fungus.id)
                    .map(|link| link.species_a_id.clone())
                    .collect(),
                fruiting_seasons: serde_json::from_str(&fungus.fruiting_seasons)
                    .map_err(|error| format!("Invalid seasons for {}: {error}", fungus.id))?,
                id: fungus.id,
                lifestyle: fungus.lifestyle,
            })
        })
        .collect()
}

fn seed_restoration_wildlife(world: &mut World) {
    for (entity, habitat) in &world.components.habitats {
        let q = habitat.x - habitat.y.div_euclid(2) - 2;
        let r = habitat.y - RADIUS;
        let plants: BTreeSet<&str> = world
            .components
            .positions
            .iter()
            .filter(|(_, position)| position.chunk == *entity)
            .filter_map(|(plant, _)| {
                world
                    .components
                    .organisms
                    .get(plant)
                    .map(|organism| organism.species_id.as_str())
            })
            .collect();
        let population = world.components.fauna.entry(*entity).or_default();
        if plants.contains("common_grass") {
            population.insert("meadow_brown".into(), 2.0);
        }
        if plants.contains("pioneer_willow") || plants.contains("hawthorn") {
            population.insert("red_mason_bee".into(), 2.0);
        }
        if plants
            .iter()
            .any(|id| matches!(*id, "alder" | "silver_birch" | "sessile_oak"))
        {
            population.insert("blue_tit".into(), 1.5);
        }
        if plants.contains("grey_willow")
            || (q == 2 && r.abs() <= 3 && plants.contains("meadowsweet"))
        {
            population.insert("reed_warbler".into(), 1.5);
        }
    }
}

fn release_restoration_beaver(world: &mut World) -> Result<(), String> {
    let mut wetland_tiles: Vec<_> = world
        .components
        .habitats
        .values()
        .filter(|habitat| {
            world.components.biomes.iter().any(|(entity, biome)| {
                world
                    .components
                    .habitats
                    .get(entity)
                    .is_some_and(|tile| tile.id == habitat.id)
                    && biome.moisture + biome.standing_water >= 0.72
            })
        })
        .map(|habitat| habitat.id.clone())
        .collect();
    wetland_tiles.sort();
    for tile_id in wetland_tiles {
        let result = world.submit(Command {
            tick: None,
            kind: "beaver".into(),
            chunk_id: tile_id,
            x: 0.5,
            y: 0.5,
            data: json!({}),
            player_id: None,
        });
        if result.is_ok() {
            return Ok(());
        }
    }
    Err("Restoration wetland has no core-eligible beaver dam site".into())
}

fn seed_restoration_fungi(world: &mut World) {
    for entity in world.components.habitats.keys() {
        let plants: BTreeSet<&str> = world
            .components
            .positions
            .iter()
            .filter(|(_, position)| position.chunk == *entity)
            .filter_map(|(plant, _)| {
                world
                    .components
                    .organisms
                    .get(plant)
                    .map(|organism| organism.species_id.as_str())
            })
            .collect();
        let deadwood = world.components.biomes[entity].deadwood;
        let fungi = world.fungi.entry(*entity).or_default();
        for definition in world.fungus_definitions.values() {
            let on_host = definition
                .hosts
                .iter()
                .any(|host| plants.contains(host.as_str()));
            let deadwood_species = definition.lifestyle == "saprotroph" && deadwood >= 0.3;
            if on_host || deadwood_species {
                fungi.insert(
                    definition.id.clone(),
                    if deadwood_species { 0.4 } else { 0.35 },
                );
            }
        }
    }
}

fn validate_scenario_geometry(world: &World) -> Result<(), String> {
    let expected: BTreeSet<_> = (-RADIUS..=RADIUS)
        .flat_map(|q| {
            (-RADIUS..=RADIUS)
                .filter(move |r| q.abs().max(r.abs()).max((q + r).abs()) <= RADIUS)
                .map(move |r| {
                    let (x, y) = axial_to_offset(q, r);
                    (tile_id(q, r), x, y)
                })
        })
        .collect();
    if expected.len() != 61 || world.components.habitats.len() != expected.len() {
        return Err("Restoration save must contain the complete 61-hex site".into());
    }
    let actual: BTreeSet<_> = world
        .components
        .habitats
        .values()
        .map(|tile| (tile.id.clone(), tile.x, tile.y))
        .collect();
    if actual != expected {
        return Err("Restoration save has invalid tile ids or hex coordinates".into());
    }
    Ok(())
}

fn scenario_chunks() -> Vec<ChunkSnapshot> {
    let mut chunks = Vec::with_capacity(61);
    for q in -RADIUS..=RADIUS {
        for r in -RADIUS..=RADIUS {
            let distance = q.abs().max(r.abs()).max((q + r).abs());
            if distance > RADIUS {
                continue;
            }
            let wetland = q == 2 && r.abs() <= 3;
            let refuge = distance <= 1 && !wetland;
            let wooded = !wetland && distance <= 3 && (q - r).rem_euclid(4) == 0;
            let ruined = distance >= 3;
            let moisture = if wetland {
                0.82 + f64::from((r + 3).rem_euclid(3)) * 0.04
            } else if refuge {
                0.54 + f64::from((q - r).rem_euclid(3)) * 0.06
            } else {
                0.20 + f64::from((q * 3 + r * 5).rem_euclid(5)) * 0.035
            };
            let biome = Biome {
                vitality: if refuge {
                    0.76
                } else if wetland {
                    0.58
                } else if ruined {
                    0.20
                } else {
                    0.36
                },
                soil: if refuge {
                    0.62
                } else if wetland {
                    0.55
                } else if ruined {
                    0.23
                } else {
                    0.36
                },
                moisture,
                diversity: if refuge {
                    0.40
                } else if wetland {
                    0.24
                } else {
                    0.0
                },
                canopy: if wooded {
                    0.32
                } else if refuge {
                    0.12
                } else {
                    0.0
                },
                pollution: if refuge {
                    0.10
                } else if wetland {
                    0.24
                } else if ruined {
                    0.68
                } else {
                    0.46
                },
                invasion: if ruined {
                    0.54
                } else if refuge {
                    0.08
                } else {
                    0.32
                },
                succession: if refuge || wetland || wooded {
                    0.34
                } else {
                    0.12
                },
                standing_water: if wetland {
                    0.18 + f64::from((r + 3).rem_euclid(3)) * 0.06
                } else {
                    0.0
                },
                deadwood: if wooded && (q + r).rem_euclid(2) == 0 {
                    0.42
                } else if ruined {
                    0.18
                } else {
                    0.0
                },
                shrub_cover: if wooded {
                    0.28
                } else if refuge {
                    0.12
                } else {
                    0.0
                },
                ..Biome::default()
            };
            let mut species = Vec::new();
            if refuge {
                species.extend([
                    starting_plant(&format!("refuge_grass_{q}_{r}"), "common_grass", 0.23),
                    starting_plant(&format!("refuge_clover_{q}_{r}"), "white_clover", 0.18),
                    starting_plant(&format!("refuge_yarrow_{q}_{r}"), "yarrow", 0.12),
                    starting_plant(&format!("refuge_bluebell_{q}_{r}"), "wild_bluebell", 0.16),
                ]);
            }
            if wetland {
                species.push(starting_plant(
                    &format!("wetland_meadowsweet_{r}"),
                    "meadowsweet",
                    0.30,
                ));
                species.push(starting_plant(
                    &format!("wetland_flag_{r}"),
                    "yellow_flag",
                    0.25,
                ));
                if r.rem_euclid(2) == 0 {
                    species.push(starting_plant(&format!("wetland_alder_{r}"), "alder", 1.2));
                    species.push(starting_plant(
                        &format!("wetland_willow_{r}"),
                        "grey_willow",
                        0.9,
                    ));
                    species.push(starting_plant(
                        &format!("pollinator_willow_{r}"),
                        "pioneer_willow",
                        0.9,
                    ));
                }
            } else if wooded {
                let (id, biomass) = if moisture > 0.4 {
                    ("alder", 1.0)
                } else if (q + r).rem_euclid(3) == 0 {
                    ("sessile_oak", 1.8)
                } else {
                    ("silver_birch", 1.6)
                };
                species.push(starting_plant(
                    &format!("woodland_tree_{q}_{r}"),
                    id,
                    biomass,
                ));
                species.push(starting_plant(
                    &format!("woodland_hazel_{q}_{r}"),
                    "hazel",
                    0.72,
                ));
            }
            if refuge && (q + r).rem_euclid(2) == 0 {
                species.push(starting_plant(
                    &format!("refuge_hazel_{q}_{r}"),
                    "hazel",
                    0.5,
                ));
            }
            let (x, y) = axial_to_offset(q, r);
            let biome_name = if refuge {
                "surviving native meadow refuge"
            } else if wetland {
                "reedbed and shallow water"
            } else if wooded {
                "young wet woodland"
            } else if ruined && moisture < 0.3 {
                "polluted bare ground"
            } else if moisture >= 0.3 {
                "degraded wet meadow"
            } else {
                "damaged meadow"
            };
            chunks.push(ChunkSnapshot {
                id: tile_id(q, r),
                x,
                y,
                biome_state: biome,
                climate_state: Climate::default(),
                last_update_tick: 0,
                species,
                ritual_residues: Vec::new(),
                seed_bank: Vec::new(),
                elevation: if wetland {
                    0.40 + f64::from((r + 3).rem_euclid(3)) * 0.02
                } else {
                    0.5 + f64::from((q - r).rem_euclid(3)) * 0.03
                },
                extra: [("restorationBiome".into(), json!(biome_name))].into(),
            });
        }
    }
    chunks
}

fn starting_plant(id: &str, species_id: &str, biomass: f64) -> (String, SpeciesInstance) {
    (
        id.into(),
        SpeciesInstance {
            id: id.into(),
            species_id: species_id.into(),
            x: Some(0.5),
            y: Some(0.5),
            age: 30,
            biomass,
            health: 0.78,
            phenology_stage: "vegetative".into(),
            reproductive_output: 0.0,
            extra: BTreeMap::new(),
        },
    )
}

fn tile_id(q: i32, r: i32) -> String {
    format!("hex_{q}_{r}")
}

/// Convert axial coordinates to the odd-row offset grid used by ecosim-core.
fn axial_to_offset(q: i32, r: i32) -> (i32, i32) {
    let y = r + RADIUS;
    (q + y.div_euclid(2) + 2, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_degraded_hex_site_with_surviving_refuge() {
        let session = Session::new().unwrap();
        let tiles = session.snapshot();
        assert_eq!(tiles.len(), 61);
        assert!(tiles.iter().filter(|tile| tile.plant_count > 0).count() >= 15);
        assert!(
            tiles
                .iter()
                .filter(|tile| tile.vitality >= 0.55 && tile.plant_count > 0)
                .count()
                >= 5
        );
        assert!(tiles.iter().any(|tile| tile.standing_water > 0.15));
        assert!(tiles.iter().any(|tile| tile.deadwood > 0.3));
        assert!(tiles
            .iter()
            .flat_map(|tile| &tile.plants)
            .any(|plant| plant.canopy_layer == "canopy"));
        assert!(tiles
            .iter()
            .flat_map(|tile| &tile.plants)
            .any(|plant| plant.color_category == "flower"));
        assert!(tiles
            .iter()
            .flat_map(|tile| &tile.fungi)
            .any(|fungus| fungus.abundance > 0.0));
        assert!(tiles
            .iter()
            .filter(|tile| tile.plant_count == 0)
            .any(|tile| tile.pollution > 0.6));
        assert!(
            tiles
                .iter()
                .map(|tile| tile.biome.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                > 1
        );
        assert!(session.world.fauna_definitions["blue_tit"].nests_in_boxes);
        assert!(!session.world.fungus_definitions.is_empty());
        assert!(session.metrics().total_plants >= 30);
        let wildlife = session.wildlife_snapshot();
        assert!(wildlife
            .by_species
            .iter()
            .any(|animal| animal.species_id == "blue_tit" && animal.group == "bird"));
        assert!(wildlife
            .by_species
            .iter()
            .any(|animal| animal.species_id == "meadow_brown" && animal.group == "butterfly"));
        assert!(wildlife
            .by_species
            .iter()
            .any(|animal| animal.species_id == "red_mason_bee" && animal.group == "bee"));
        assert!(wildlife
            .by_species
            .iter()
            .any(|animal| animal.species_id == "reed_warbler" && animal.group == "bird"));
    }

    #[test]
    fn resident_beaver_projection_tracks_core_save_and_advance_state() {
        let mut session = Session::new().unwrap();
        let resident = session
            .world
            .beaver
            .as_ref()
            .expect("scenario releases core beaver");
        assert!(!resident.left);
        let lodge = resident.hex.clone();
        let beaver = session
            .snapshot()
            .into_iter()
            .find(|tile| tile.id == lodge)
            .unwrap()
            .fauna
            .into_iter()
            .find(|animal| animal.species_id == "castor_fiber")
            .unwrap();
        assert_eq!(beaver.group, "beaver");
        assert_eq!(beaver.abundance, 1.0);
        assert_eq!(session.wildlife_snapshot().by_group["beaver"], 1.0);

        let mut loaded = Session::load(&session.save().unwrap()).unwrap();
        assert_eq!(loaded.snapshot(), session.snapshot());
        assert_eq!(loaded.wildlife_snapshot(), session.wildlife_snapshot());
        session.advance(30).unwrap();
        loaded.advance(30).unwrap();
        assert_eq!(loaded.snapshot(), session.snapshot());
        let still_resident = session
            .world
            .beaver
            .as_ref()
            .is_some_and(|beaver| !beaver.left);
        let projected_residents: f64 = session
            .snapshot()
            .iter()
            .flat_map(|tile| &tile.fauna)
            .filter(|animal| animal.species_id == "castor_fiber")
            .map(|animal| animal.abundance)
            .sum();
        assert_eq!(projected_residents, f64::from(still_resident as u8));
    }

    #[test]
    fn visual_snapshots_follow_core_population_and_serialize_stably() {
        let mut session = Session::new().unwrap();
        let tile = session
            .snapshot()
            .into_iter()
            .find(|tile| !tile.fauna.is_empty())
            .unwrap();
        let entity = session
            .world
            .components
            .habitats
            .iter()
            .find(|(_, habitat)| habitat.id == tile.id)
            .map(|(id, _)| *id)
            .unwrap();
        let core_total: f64 = session
            .world
            .components
            .fauna
            .get(&entity)
            .unwrap()
            .values()
            .sum();
        let view_total: f64 = tile.fauna.iter().map(|animal| animal.abundance).sum();
        assert_eq!(view_total, core_total);
        assert!(tile
            .plants
            .iter()
            .all(|plant| plant.abundance > 0 && plant.height > 0.0 && plant.height <= 1.0));
        let json = serde_json::to_value(&tile).unwrap();
        assert!(json.get("standingWater").is_some());
        assert!(json.get("plants").is_some());
        assert!(json.get("fauna").is_some());
        let before = session.snapshot();
        session.advance(1).unwrap();
        let after = session.snapshot();
        assert_ne!(before, after);
        let loaded = Session::load(&session.save().unwrap()).unwrap();
        assert_eq!(loaded.snapshot(), session.snapshot());
        assert_eq!(loaded.wildlife_snapshot(), session.wildlife_snapshot());
    }

    #[test]
    fn axial_rendered_neighbours_match_core_hex_neighbours() {
        let session = Session::new().unwrap();
        let axial_steps = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)];
        let tile_by_coordinates: BTreeMap<_, _> = session
            .world
            .components
            .habitats
            .values()
            .map(|tile| ((tile.x, tile.y), tile.id.as_str()))
            .collect();

        for tile in session.world.components.habitats.values() {
            let q = tile.x - tile.y.div_euclid(2) - 2;
            let r = tile.y - RADIUS;
            let actual: BTreeSet<_> = ecosim_core::hex_neighbours(tile.x, tile.y)
                .into_iter()
                .filter_map(|coordinate| {
                    tile_by_coordinates
                        .get(&coordinate)
                        .map(|neighbor_id| (*neighbor_id).to_string())
                })
                .collect();
            let expected: BTreeSet<_> = axial_steps
                .iter()
                .filter_map(|(dq, dr)| {
                    let nq = q + dq;
                    let nr = r + dr;
                    (nq.abs().max(nr.abs()).max((nq + nr).abs()) <= RADIUS).then(|| tile_id(nq, nr))
                })
                .collect();
            assert_eq!(actual, expected, "neighbor mismatch for {}", tile.id);
        }
    }

    #[test]
    fn each_tool_changes_its_tile_and_native_planting_replenishes_seed() {
        let mut session = Session::new().unwrap();
        let tile_id = "hex_1_0";
        let before = session
            .snapshot()
            .into_iter()
            .find(|tile| tile.id == tile_id)
            .unwrap();

        session.apply_intervention(tile_id, Tool::Cleanse).unwrap();
        session.apply_intervention(tile_id, Tool::Irrigate).unwrap();
        session.apply_intervention(tile_id, Tool::Habitat).unwrap();
        session
            .apply_intervention(tile_id, Tool::NativePlanting)
            .unwrap();
        session
            .apply_intervention(tile_id, Tool::NativePlanting)
            .unwrap();

        let after = session
            .snapshot()
            .into_iter()
            .find(|tile| tile.id == tile_id)
            .unwrap();
        assert!(after.pollution < before.pollution);
        assert!(after.moisture > before.moisture);
        assert!(after.nest_box);
        assert_eq!(after.plant_count, before.plant_count + 2);
    }

    #[test]
    fn queued_intervention_survives_save_and_load() {
        let mut session = Session::new().unwrap();
        let tile_id = "hex_1_0";
        session
            .schedule_intervention(tile_id, Tool::Cleanse, 2)
            .unwrap();
        let mut loaded = Session::load(&session.save().unwrap()).unwrap();
        let mut control = Session::new().unwrap();

        session.advance(1).unwrap();
        loaded.advance(1).unwrap();
        assert_eq!(loaded.snapshot(), session.snapshot());
        control.advance(1).unwrap();
        assert_eq!(loaded.snapshot(), control.snapshot());
        let pollution_after_day_one = loaded
            .snapshot()
            .into_iter()
            .find(|tile| tile.id == tile_id)
            .unwrap()
            .pollution;

        session.advance(1).unwrap();
        loaded.advance(1).unwrap();
        assert_eq!(loaded.metrics(), session.metrics());
        assert_eq!(loaded.snapshot(), session.snapshot());
        assert_eq!(loaded.tick(), 2);
        assert!(
            loaded
                .snapshot()
                .into_iter()
                .find(|tile| tile.id == tile_id)
                .unwrap()
                .pollution
                < pollution_after_day_one
        );
    }

    #[test]
    fn rejects_unknown_tiles_and_future_versions() {
        let mut session = Session::new().unwrap();
        assert!(session
            .apply_intervention("missing", Tool::Irrigate)
            .is_err());
        let save = session
            .save()
            .unwrap()
            .replace("\"saveVersion\":1", "\"saveVersion\":99");
        assert!(Session::load(&save).is_err());
    }

    #[test]
    fn rejects_saved_hex_geometry_that_does_not_match_the_scenario() {
        let session = Session::new().unwrap();
        let tile_id = "hex_-4_0";
        let mut save: Value = serde_json::from_str(&session.save().unwrap()).unwrap();
        let habitats = save["world"]["components"]["habitats"]
            .as_object_mut()
            .unwrap();
        let habitat = habitats
            .values_mut()
            .find(|habitat| habitat["id"] == tile_id)
            .unwrap();
        habitat["x"] = json!(habitat["x"].as_i64().unwrap() + 1);
        assert!(Session::load(&serde_json::to_string(&save).unwrap()).is_err());
    }

    #[test]
    fn bounds_advance_requests_and_retained_events() {
        let mut session = Session::new().unwrap();
        assert!(session.advance(MAX_ADVANCE_TICKS + 1).is_err());
        assert_eq!(session.tick(), 0);

        for _ in 0..(MAX_RETAINED_EVENTS + 4) {
            session
                .apply_intervention("hex_1_0", Tool::Cleanse)
                .unwrap();
        }
        assert_eq!(session.world.events.len(), MAX_RETAINED_EVENTS);
    }
}
