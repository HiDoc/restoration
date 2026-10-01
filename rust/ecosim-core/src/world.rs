use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Bump when a saved world can no longer be read with serde defaults for the new fields; the game then opens
/// the site afresh with a message instead of loading an older save.
pub const SAVE_VERSION: u32 = 1;
/// Seed a fruiting plant has ripened since it last dropped or gave seed; about ten days' worth for a grass.
pub const RIPE_RESERVE: f64 = 0.1;

/// Seed taken early is often not viable: from about 0.4 at the first ripe seed to 0.95 when fully ripe.
pub fn seed_viability(reserve: f64) -> f64 {
    0.35 + 0.6 * reserve.min(1.0)
}

pub(crate) fn pouch_seed(species_id: String, extra: BTreeMap<String, Value>) -> Seed {
    Seed {
        species_id,
        x: 0.5,
        y: 0.5,
        viability: 0.95,
        maturity_ticks: 0,
        extra,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    pub version: u32,
    pub config: Config,
    pub tick: u64,
    pub elapsed_minutes: u64,
    pub next_entity_id: Entity,
    pub next_command_sequence: u64,
    pub rng: Rng,
    pub components: Components,
    pub definitions: BTreeMap<String, SpeciesDefinition>,
    #[serde(default)]
    pub fauna_definitions: BTreeMap<String, FaunaDefinition>,
    #[serde(default)]
    pub fungus_definitions: BTreeMap<String, FungusDefinition>,
    /// Mycelium per hex per fungus [0-1].
    #[serde(default)]
    pub fungi: BTreeMap<Entity, BTreeMap<String, f64>>,
    /// Fauna species seen anywhere so far, for first sightings.
    #[serde(default)]
    pub fauna_seen: BTreeSet<String>,
    /// (habitat, animal, plant) interactions already reported this season, and which season that is.
    #[serde(default)]
    pub interactions_seen: BTreeSet<(Entity, String, String)>,
    #[serde(default)]
    pub interactions_season: u64,
    pub pending_commands: Vec<QueuedCommand>,
    /// Seeds the player holds, oldest first; each keeps its parent's genetics.
    #[serde(default)]
    pub inventory: Vec<Seed>,
    /// Which patch of plant cover each planted hex belonged to last tick, to notice corridors forming.
    #[serde(default)]
    pub patch_labels: BTreeMap<Entity, usize>,
    /// Rare events' lasting effects, and the season last rolled for one.
    #[serde(default)]
    pub rare_effects: Vec<RareEffect>,
    #[serde(default)]
    pub rare_season: u64,
    /// Plants the player follows, by instance id, and the number behind the last label given.
    #[serde(default)]
    pub tags: BTreeMap<String, Tag>,
    #[serde(default)]
    pub next_tag: u32,
    /// The player's crosses, oldest first, with what was expected and the seedlings that came of them.
    #[serde(default)]
    pub crosses: Vec<Cross>,
    /// The latest soil and water sample of each hex, by hex id.
    #[serde(default)]
    pub samples: BTreeMap<String, Sample>,
    /// Hexes the player traced water from: their courses are charted on the map.
    #[serde(default)]
    pub charted: BTreeSet<String>,
    /// Water below the soil, shared by the site: recharged by what sinks, welling up in the lowest ground.
    #[serde(default)]
    pub groundwater: f64,
    /// The site's beaver, once released.
    #[serde(default)]
    pub beaver: Option<crate::beaver::Beaver>,
    /// Each species' trait spread when first recorded here.
    #[serde(default)]
    pub baselines: BTreeMap<String, Baseline>,
    #[serde(default)]
    pub weather: Vec<Weather>,
    #[serde(skip)]
    pub events: Vec<Event>,
}

impl World {
    pub fn new(
        config: Config,
        chunks: Vec<ChunkSnapshot>,
        definitions: Vec<SpeciesDefinition>,
    ) -> Result<Self, String> {
        config.validate()?;
        let mut world = Self {
            version: SAVE_VERSION,
            rng: Rng::new(config.master_seed),
            config,
            tick: 0,
            elapsed_minutes: 0,
            next_entity_id: 1,
            next_command_sequence: 0,
            components: Components::default(),
            definitions: BTreeMap::new(),
            fauna_definitions: BTreeMap::new(),
            fungus_definitions: BTreeMap::new(),
            fungi: BTreeMap::new(),
            fauna_seen: BTreeSet::new(),
            interactions_seen: BTreeSet::new(),
            interactions_season: 0,
            pending_commands: vec![],
            inventory: vec![],
            patch_labels: BTreeMap::new(),
            rare_effects: vec![],
            rare_season: 0,
            tags: BTreeMap::new(),
            next_tag: 0,
            crosses: vec![],
            samples: BTreeMap::new(),
            charted: BTreeSet::new(),
            beaver: None,
            groundwater: 0.0,
            baselines: BTreeMap::new(),
            weather: vec![],
            events: vec![],
        };
        world.set_definitions(definitions)?;
        if chunks.is_empty() {
            world.generate_world()?;
        } else {
            world.sync(chunks)?;
        }
        Ok(world)
    }

    pub fn set_fauna_definitions(
        &mut self,
        definitions: Vec<FaunaDefinition>,
    ) -> Result<(), String> {
        for def in &definitions {
            if def.id.is_empty()
                || !def.capacity_per_forage.is_finite()
                || def.capacity_per_forage < 0.0
                || def.temperature_range.min > def.temperature_range.max
                || def
                    .forage
                    .iter()
                    .any(|link| !(0.0..=1.0).contains(&link.strength))
            {
                return Err(format!("Invalid fauna definition: {}", def.id));
            }
        }
        self.fauna_definitions = definitions.into_iter().map(|d| (d.id.clone(), d)).collect();
        self.feed_on_hybrids();
        Ok(())
    }

    pub fn set_fungus_definitions(
        &mut self,
        definitions: Vec<FungusDefinition>,
    ) -> Result<(), String> {
        if let Some(def) = definitions.iter().find(|d| {
            d.id.is_empty()
                || !matches!(
                    d.lifestyle.as_str(),
                    "mycorrhizal" | "parasite" | "saprotroph"
                )
        }) {
            return Err(format!("Invalid fungus definition: {}", def.id));
        }
        self.fungus_definitions = definitions.into_iter().map(|d| (d.id.clone(), d)).collect();
        Ok(())
    }

    pub fn set_definitions(&mut self, definitions: Vec<SpeciesDefinition>) -> Result<(), String> {
        for def in &definitions {
            if def.id.is_empty()
                || !def.max_biomass.is_finite()
                || def.max_biomass <= 0.0
                || def.growth_rate < 0.0
                || def.temperature_range.min > def.temperature_range.max
                || def.moisture_range.min > def.moisture_range.max
            {
                return Err(format!("Invalid species definition: {}", def.id));
            }
        }
        if definitions.is_empty() && self.definitions.is_empty() {
            let def = SpeciesDefinition::default();
            self.definitions.insert(def.id.clone(), def);
        }
        for def in definitions {
            self.definitions.insert(def.id.clone(), def);
        }
        self.feed_on_hybrids();
        Ok(())
    }

    pub(crate) fn allocate(&mut self) -> Entity {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    fn generate_world(&mut self) -> Result<(), String> {
        let mut chunks = vec![];
        for x in 0..self.config.world_width as i32 {
            for y in 0..self.config.world_height as i32 {
                chunks.push(ChunkSnapshot {
                    id: format!("chunk_{x}_{y}"),
                    x,
                    y,
                    biome_state: Biome {
                        soil: 0.4 + self.rng.sample() * 0.4,
                        moisture: 0.35 + self.rng.sample() * 0.3,
                        pollution: self.rng.sample() * 0.15,
                        ..Biome::default()
                    },
                    climate_state: Climate::default(),
                    last_update_tick: 0,
                    species: vec![],
                    ritual_residues: vec![],
                    seed_bank: vec![],
                    elevation: flat(),
                    extra: BTreeMap::new(),
                });
            }
        }
        self.sync(chunks)?;
        let center_x = (self.config.world_width / 2) as i32;
        let center_y = (self.config.world_height / 2) as i32;
        let centers: Vec<_> = self
            .components
            .habitats
            .iter()
            .filter(|(_, h)| (h.x - center_x).abs() <= 1 && (h.y - center_y).abs() <= 1)
            .map(|(e, _)| *e)
            .collect();
        let species = self.definitions.keys().next().cloned().unwrap();
        for entity in centers {
            for _ in 0..3 {
                let x = self.rng.sample();
                let y = self.rng.sample();
                let id = self.spawn(entity, &species, x, y, 0.15);
                let extra = self.seed_record(BTreeMap::new());
                self.components.organisms.get_mut(&id).unwrap().extra = extra;
            }
        }
        Ok(())
    }

    pub fn spawn(
        &mut self,
        chunk: Entity,
        species_id: &str,
        x: f64,
        y: f64,
        fraction: f64,
    ) -> Entity {
        let id = self.allocate();
        let maximum = self
            .definitions
            .get(species_id)
            .map_or(0.5, |d| d.max_biomass);
        self.components.positions.insert(
            id,
            Position {
                chunk,
                x: x.clamp(0.0, 1.0),
                y: y.clamp(0.0, 1.0),
            },
        );
        self.components.organisms.insert(
            id,
            Organism {
                id: format!("ecs_{id}"),
                species_id: species_id.into(),
                extra: BTreeMap::new(),
            },
        );
        self.components.growth.insert(
            id,
            Growth {
                biomass: maximum * fraction,
                health: 0.9,
                age: 0,
                age_days: 0.0,
                limit: None,
            },
        );
        self.components.reproduction.insert(
            id,
            Reproduction {
                stage: "vegetative".into(),
                reserve: 0.0,
                pollinated: 0.0,
                pollen: None,
            },
        );
        id
    }

    pub fn despawn(&mut self, id: Entity) {
        self.components.positions.remove(&id);
        self.components.organisms.remove(&id);
        self.components.growth.remove(&id);
        self.components.reproduction.remove(&id);
    }

    pub fn season(&self) -> &'static str {
        ["spring", "summer", "autumn", "winter"]
            [(self.elapsed_minutes / (self.config.season_length_ticks * 1440) % 4) as usize]
    }

    pub fn emit(&mut self, kind: &str, chunk: Entity, data: Value) {
        self.events.push(Event {
            tick: self.tick,
            kind: kind.into(),
            chunk_id: self.components.habitats[&chunk].id.clone(),
            data,
        });
    }

    pub fn step(&mut self, ticks: u32) -> Result<(), String> {
        if ticks > 10000 {
            return Err("A single request may advance at most 10000 ticks".into());
        }
        if self.tick.checked_add(u64::from(ticks)).is_none()
            || self
                .elapsed_minutes
                .checked_add(u64::from(ticks) * self.config.time_per_tick_minutes)
                .is_none()
        {
            return Err("Simulation clock overflow".into());
        }
        for _ in 0..ticks {
            self.tick += 1;
            self.elapsed_minutes += self.config.time_per_tick_minutes;
            let count = self
                .pending_commands
                .partition_point(|q| q.command.tick.unwrap_or(0) <= self.tick);
            let commands: Vec<_> = self.pending_commands.drain(..count).collect();
            for queued in commands {
                if let Err(error) = self.apply_command(queued.command.clone()) {
                    self.events.push(Event {
                        tick: self.tick,
                        kind: "command_rejected".into(),
                        chunk_id: queued.command.chunk_id,
                        data: json!({"reason":error,"sequence":queued.sequence}),
                    });
                }
            }
            // One deterministic schedule. No frame time, adaptive budgets, or active-camera filtering.
            self.climate_system();
            self.hydrology_system();
            self.effect_system();
            self.growth_system();
            self.reproduction_system();
            self.germination_system();
            self.clonal_system();
            self.beaver_system();
            self.landscape_system();
            self.diffusion_system();
            self.ecosystem_system();
            self.fauna_system();
            self.fungus_system();
            self.rare_event_system();
            self.baseline_system();
            self.tray_system();
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Value {
        serde_json::to_value(self.snapshot_view(true))
            .expect("ECS projections contain only JSON values")
    }
}
