use crate::{genetics::origin_of, model::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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

    fn allocate(&mut self) -> Entity {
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

    /// Import browser projections without resetting the RNG or stable organism identities.
    pub fn sync(&mut self, mut chunks: Vec<ChunkSnapshot>) -> Result<(), String> {
        if chunks.len() > 65536 {
            return Err("Too many chunks".into());
        }
        chunks.sort_by(|a, b| a.id.cmp(&b.id));
        let mut seen_chunks = BTreeSet::new();
        let mut seen_plants = BTreeSet::new();
        for chunk in &chunks {
            if chunk.x < 0
                || chunk.y < 0
                || chunk.x as u32 >= self.config.world_width
                || chunk.y as u32 >= self.config.world_height
            {
                return Err("Chunk coordinates outside world".into());
            }
            if chunk
                .ritual_residues
                .iter()
                .any(|(_, value)| !value.is_object())
            {
                return Err("Effect records must be objects".into());
            }
            if !seen_chunks.insert(&chunk.id) {
                return Err("Duplicate chunk identifier".into());
            }
            if chunk.species.len() > self.config.max_population_per_chunk
                || chunk.seed_bank.len() > 4096
            {
                return Err("Chunk population or seed bank exceeds its limit".into());
            }
            for (_, plant) in &chunk.species {
                if !seen_plants.insert(&plant.id) {
                    return Err("Duplicate organism identifier".into());
                }
                if plant.id.is_empty()
                    || plant.biomass < 0.0
                    || !(0.0..=1.0).contains(&plant.health)
                {
                    return Err("Invalid organism state".into());
                }
            }
            if chunk
                .seed_bank
                .iter()
                .any(|s| !(0.0..=1.0).contains(&s.viability))
            {
                return Err("Invalid seed viability".into());
            }
        }
        let habitat_lookup: BTreeMap<_, _> = self
            .components
            .habitats
            .iter()
            .map(|(e, h)| (h.id.clone(), *e))
            .collect();
        let plant_lookup: BTreeMap<_, _> = self
            .components
            .organisms
            .iter()
            .map(|(e, p)| (p.id.clone(), *e))
            .collect();
        for chunk in chunks {
            let entity = habitat_lookup
                .get(&chunk.id)
                .copied()
                .unwrap_or_else(|| self.allocate());
            let removals: Vec<_> = self
                .components
                .positions
                .iter()
                .filter(|(_, p)| p.chunk == entity)
                .map(|(e, _)| *e)
                .collect();
            // What a summary projection leaves out of each plant (place, pollen, genetics) is kept from before.
            let mut before = BTreeMap::new();
            for id in removals {
                let organism = &self.components.organisms[&id];
                before.insert(
                    organism.id.clone(),
                    (
                        self.components.positions[&id].clone(),
                        self.components.reproduction[&id].clone(),
                        organism.extra.clone(),
                    ),
                );
                self.despawn(id);
            }
            // Courses and samples are the engine's own, projected for reading; copies must not settle into the hex.
            let mut extra = chunk.extra;
            for key in ["bed", "running", "charted", "drift", "beaver"] {
                extra.remove(key);
            }
            extra.remove("sample");
            extra.remove("fungi");
            extra.remove("fruiting");
            // Projected seeds carry no genetics (nor, in a summary, their place): a seed coming back without them is
            // matched, in order, to the hex's stored seeds of its species. The host only adds or removes seeds.
            let mut kept = BTreeMap::<String, VecDeque<Seed>>::new();
            for seed in self
                .components
                .habitats
                .get_mut(&entity)
                .map(|h| std::mem::take(&mut h.seeds))
                .unwrap_or_default()
            {
                kept.entry(seed.species_id.clone())
                    .or_default()
                    .push_back(seed);
            }
            let mut seeds = chunk.seed_bank;
            for seed in seeds
                .iter_mut()
                .filter(|s| !s.extra.contains_key("genetics"))
            {
                if let Some(stored) = kept.get_mut(&seed.species_id).and_then(VecDeque::pop_front) {
                    // The host sees and edits viability only; the rest is the stored seed's.
                    *seed = Seed {
                        viability: seed.viability,
                        ..stored
                    };
                }
            }
            // A seed the host added without a place lies in the middle of the hex.
            for seed in &mut seeds {
                if seed.x.is_nan() || seed.y.is_nan() {
                    (seed.x, seed.y) = (0.5, 0.5);
                }
            }
            let mut biome = chunk.biome_state;
            biome.normalize();
            self.components.biomes.insert(entity, biome);
            self.components.climates.insert(entity, chunk.climate_state);
            self.components.habitats.insert(
                entity,
                Habitat {
                    id: chunk.id,
                    x: chunk.x,
                    y: chunk.y,
                    seeds,
                    residues: chunk.ritual_residues,
                    elevation: chunk.elevation.clamp(0.0, 1.0),
                    extra,
                },
            );
            let mut plants = chunk.species;
            plants.sort_by(|a, b| a.1.id.cmp(&b.1.id));
            for (_, mut plant) in plants {
                let (place, kept_bloom, kept) = before.remove(&plant.id).map_or(
                    (None, None, BTreeMap::new()),
                    |(p, bloom, extra): (Position, Reproduction, _)| (Some(p), Some(bloom), extra),
                );
                // Pollen rides in the projection's plant record; it belongs to the reproduction component.
                let pollen = match plant.extra.remove("pollen") {
                    Some(value) => serde_json::from_value(value).ok(),
                    None => kept_bloom.as_ref().and_then(|b| b.pollen.clone()),
                };
                for (key, value) in kept {
                    plant.extra.entry(key).or_insert(value);
                }
                // Derived each tick, or the projection's copy of a component: none settles into the record.
                for key in ["limit", "reproductiveUrge"] {
                    plant.extra.remove(key);
                }
                let age_days = plant
                    .extra
                    .remove("ageDays")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(
                        plant.age as f64 * self.config.time_per_tick_minutes as f64 / 1440.0,
                    );
                // Plants the host adds (a site's starting plants) are founders.
                let extra = self.seed_record(std::mem::take(&mut plant.extra));
                let id = plant_lookup
                    .get(&plant.id)
                    .copied()
                    .unwrap_or_else(|| self.allocate());
                self.components.positions.insert(
                    id,
                    Position {
                        chunk: entity,
                        x: plant
                            .x
                            .or(place.as_ref().map(|p| p.x))
                            .unwrap_or(0.5)
                            .clamp(0.0, 1.0),
                        y: plant
                            .y
                            .or(place.as_ref().map(|p| p.y))
                            .unwrap_or(0.5)
                            .clamp(0.0, 1.0),
                    },
                );
                self.components.organisms.insert(
                    id,
                    Organism {
                        id: plant.id,
                        species_id: plant.species_id,
                        extra,
                    },
                );
                self.components.growth.insert(
                    id,
                    Growth {
                        age: plant.age,
                        age_days,
                        biomass: plant.biomass.max(0.0),
                        health: plant.health.clamp(0.0, 1.0),
                        limit: None,
                    },
                );
                self.components.reproduction.insert(
                    id,
                    Reproduction {
                        stage: plant.phenology_stage,
                        reserve: plant.reproductive_output.max(0.0),
                        pollinated: kept_bloom.map_or(0.0, |b| b.pollinated),
                        pollen,
                    },
                );
            }
        }
        // Plants and seeds from the host or an old save may carry the older genetics format.
        self.compact_genetics();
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

    pub fn submit(&mut self, command: Command) -> Result<(), String> {
        self.validate_command(&command)?;
        if command.tick.is_some_and(|t| t < self.tick) {
            return Err("Cannot schedule a command in the past".into());
        }
        if command.tick.is_none_or(|t| t == self.tick) {
            return self.apply_command(command);
        }
        self.pending_commands.push(QueuedCommand {
            sequence: self.next_command_sequence,
            command,
        });
        self.next_command_sequence += 1;
        self.pending_commands
            .sort_by_key(|q| (q.command.tick, q.sequence));
        Ok(())
    }

    fn validate_command(&self, command: &Command) -> Result<(), String> {
        if !self
            .components
            .habitats
            .values()
            .any(|h| h.id == command.chunk_id)
        {
            return Err("Unknown chunk".into());
        }
        if ![
            "plant",
            "collect",
            "cross",
            "tag",
            "sample",
            "irrigate",
            "cleanse",
            "ritual",
            "trace",
            "strandline",
            "beaver",
        ]
        .contains(&command.kind.as_str())
        {
            return Err("Unknown intervention type".into());
        }
        if command.kind == "plant" {
            let species = command
                .data
                .get("speciesId")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !self.definitions.contains_key(species) {
                return Err("Unknown species".into());
            }
        }
        Ok(())
    }

    fn apply_command(&mut self, command: Command) -> Result<(), String> {
        let chunk = *self
            .components
            .habitats
            .iter()
            .find(|(_, h)| h.id == command.chunk_id)
            .ok_or("Unknown chunk")?
            .0;
        let amount = command
            .data
            .get("amount")
            .and_then(Value::as_f64)
            .unwrap_or(0.3)
            .clamp(0.0, 1.0);
        match command.kind.as_str() {
            "plant" => {
                if self
                    .components
                    .positions
                    .values()
                    .filter(|p| p.chunk == chunk)
                    .count()
                    >= self.config.max_population_per_chunk
                {
                    return Err("Habitat is at carrying capacity".into());
                }
                let species = command.data["speciesId"]
                    .as_str()
                    .ok_or("Missing speciesId")?;
                // Seed from a chosen site, when the player picks one: "" is packet seed.
                let origin = command.data.get("origin").and_then(Value::as_str);
                let index = self
                    .inventory
                    .iter()
                    .position(|seed| {
                        seed.species_id == species
                            && origin.is_none_or(|o| origin_of(&seed.extra) == o)
                    })
                    .ok_or("No seeds of that species")?;
                let seed = self.inventory.remove(index);
                // A seed that is not viable is spent without coming up.
                if self.rng.sample() < seed.viability {
                    let id = self.spawn(chunk, species, command.x, command.y, 0.2);
                    let extra = self.seed_record(seed.extra);
                    self.components.organisms.get_mut(&id).unwrap().extra = extra;
                    // Seed of a cross comes up as that cross's seedling, as if it had fallen; any other is
                    // followed as planted.
                    self.count_seedling(id);
                    if !self.tags.contains_key(&self.components.organisms[&id].id) {
                        self.tag(id, "planted");
                    }
                } else {
                    self.emit("seed_failed", chunk, json!({ "speciesId": species }));
                }
            }
            "collect" => {
                // Seed is taken from the plants the player chose, each giving the seed it has been ripening.
                let ids: BTreeSet<&str> = command.data["instanceIds"]
                    .as_array()
                    .ok_or("Missing instanceIds")?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let picked: Vec<Entity> = self
                    .components
                    .organisms
                    .iter()
                    .filter(|(entity, organism)| {
                        let reproduction = &self.components.reproduction[entity];
                        ids.contains(organism.id.as_str())
                            && self.components.positions[entity].chunk == chunk
                            && reproduction.stage == "fruiting"
                            && reproduction.reserve >= RIPE_RESERVE
                    })
                    .map(|(entity, _)| *entity)
                    .collect();
                if picked.is_empty() {
                    return Err("Nothing ripe to collect here".into());
                }
                // Counted by what the seed is, which differs from the plant for hand-pollinated blooms.
                let mut counts = BTreeMap::<String, usize>::new();
                for entity in picked {
                    let bloom = self.components.reproduction.get_mut(&entity).unwrap();
                    let viability = seed_viability(bloom.reserve);
                    bloom.reserve = 0.0;
                    let pollen = bloom.pollen.clone();
                    let organism = &self.components.organisms[&entity];
                    let (mother, mother_id, parent) = (
                        organism.species_id.clone(),
                        organism.id.clone(),
                        organism.extra.clone(),
                    );
                    let (species, genetics) =
                        self.seed_of(&mother, &mother_id, &parent, pollen.as_ref());
                    self.count_seed(&mother_id);
                    *counts.entry(species.clone()).or_default() += 1;
                    self.inventory.push(Seed {
                        viability,
                        ..pouch_seed(species, [("genetics".into(), genetics)].into())
                    });
                }
                self.emit("seeds_collected", chunk, json!({ "counts": counts }));
            }
            "irrigate" => self
                .components
                .biomes
                .get_mut(&chunk)
                .unwrap()
                .apply("moisture", amount),
            "cleanse" => self
                .components
                .biomes
                .get_mut(&chunk)
                .unwrap()
                .apply("pollution", -amount),
            "ritual" => {
                let biome = self.components.biomes.get_mut(&chunk).unwrap();
                biome.apply("soil", 0.15);
                biome.apply("moisture", 0.1);
                biome.apply("pollution", -0.1);
            }
            "tag" => self.tag_command(chunk, &command.data)?,
            "sample" => self.sample_command(chunk),
            "trace" => self.trace_command(chunk),
            "strandline" => self.strandline_command(chunk, &command.data)?,
            "beaver" => self.release_beaver_command(chunk)?,
            "cross" => self.cross_command(chunk, &command.data)?,
            _ => return Err("Unknown intervention type".into()),
        }
        self.emit(
            "player_intervention",
            chunk,
            serde_json::to_value(&command).map_err(|error| error.to_string())?,
        );
        Ok(())
    }

    /// Replace the pouch, as when the player arrives from another site carrying it.
    pub fn set_inventory(&mut self, seeds: Vec<Seed>) -> Result<(), String> {
        if let Some(seed) = seeds
            .iter()
            .find(|s| !self.definitions.contains_key(&s.species_id))
        {
            return Err(format!("Unknown species: {}", seed.species_id));
        }
        self.inventory = seeds;
        Ok(())
    }

    /// Fresh seeds with no inherited genetics, for starter packets and rewards.
    pub fn add_seeds(&mut self, counts: BTreeMap<String, usize>) -> Result<(), String> {
        if let Some(species) = counts.keys().find(|s| !self.definitions.contains_key(*s)) {
            return Err(format!("Unknown species: {species}"));
        }
        for (species, count) in counts {
            self.inventory
                .extend((0..count).map(|_| pouch_seed(species.clone(), BTreeMap::new())));
        }
        Ok(())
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

    pub fn validate_state(&self) -> Result<(), String> {
        if self.version != SAVE_VERSION {
            return Err(format!(
                "Unsupported Rust simulation save version {}",
                self.version
            ));
        }
        self.config.validate()?;
        if self.config.season_length_ticks == 0
            || self.config.time_per_tick_minutes == 0
            || self.rng.state == 0
        {
            return Err("Invalid simulation clock or RNG state".into());
        }
        let c = &self.components;
        let entities: BTreeSet<_> = c.organisms.keys().collect();
        if entities != c.positions.keys().collect()
            || entities != c.growth.keys().collect()
            || entities != c.reproduction.keys().collect()
        {
            return Err("Incomplete organism components".into());
        }
        let habitats: BTreeSet<_> = c.habitats.keys().collect();
        if habitats.is_empty() || habitats.len() > 65536 || !habitats.is_disjoint(&entities) {
            return Err("Invalid habitat entity set".into());
        }
        if habitats != c.biomes.keys().collect() || habitats != c.climates.keys().collect() {
            return Err("Incomplete habitat components".into());
        }
        if self.fungi.iter().any(|(hex, present)| {
            !c.habitats.contains_key(hex) || present.values().any(|e| !(0.0..=1.0).contains(e))
        }) {
            return Err("Invalid fungal mycelium".into());
        }
        if c.positions
            .values()
            .any(|p| !c.habitats.contains_key(&p.chunk))
            || c.organisms
                .keys()
                .chain(c.habitats.keys())
                .any(|id| *id >= self.next_entity_id)
        {
            return Err("Invalid entity reference or allocator state".into());
        }
        if self.next_entity_id == u64::MAX
            || self.tick == u64::MAX
            || self.elapsed_minutes == u64::MAX
            || self.next_command_sequence == u64::MAX
        {
            return Err("Simulation counters exhausted".into());
        }
        let mut names = BTreeSet::new();
        if c.organisms.values().any(|p| !names.insert(&p.id)) {
            return Err("Duplicate organism identifier".into());
        }
        if c.growth.values().any(|g| {
            !g.biomass.is_finite()
                || g.biomass < 0.0
                || !(0.0..=1.0).contains(&g.health)
                || g.age == u64::MAX
                || !g.age_days.is_finite()
                || g.age_days < 0.0
        }) {
            return Err("Invalid growth component".into());
        }
        if c.positions
            .values()
            .any(|p| !(0.0..=1.0).contains(&p.x) || !(0.0..=1.0).contains(&p.y))
        {
            return Err("Invalid position component".into());
        }
        if c.reproduction
            .values()
            .any(|r| !r.reserve.is_finite() || r.reserve < 0.0)
        {
            return Err("Invalid reproduction component".into());
        }
        let mut habitat_names = BTreeSet::new();
        for habitat in c.habitats.values() {
            if !habitat_names.insert(&habitat.id)
                || habitat.x < 0
                || habitat.y < 0
                || habitat.x as u32 >= self.config.world_width
                || habitat.y as u32 >= self.config.world_height
                || habitat.seeds.len() > 4096
                || habitat.residues.iter().any(|(_, value)| !value.is_object())
            {
                return Err("Invalid habitat component".into());
            }
        }
        if self.definitions.values().any(|d| {
            d.max_biomass <= 0.0
                || !d.max_biomass.is_finite()
                || !d.growth_rate.is_finite()
                || d.growth_rate < 0.0
                || d.temperature_range.min > d.temperature_range.max
                || d.moisture_range.min > d.moisture_range.max
        }) {
            return Err("Invalid species definition".into());
        }
        if self
            .inventory
            .iter()
            .any(|seed| !self.definitions.contains_key(&seed.species_id))
        {
            return Err("Inventory holds an unknown species".into());
        }
        let mut previous = None;
        for queued in &self.pending_commands {
            self.validate_command(&queued.command)?;
            let tick = queued.command.tick.ok_or("Queued command missing tick")?;
            let key = (tick, queued.sequence);
            if tick <= self.tick
                || queued.sequence >= self.next_command_sequence
                || previous.is_some_and(|p| p >= key)
            {
                return Err("Invalid command queue order".into());
            }
            previous = Some(key);
        }
        if self.weather.len() > 2
            || self.weather.iter().any(|w| {
                !(0.0..=1.0).contains(&w.intensity)
                    || w.radius < 0
                    || w.radius > 65536
                    || !["storm", "drought", "cold_snap"].contains(&w.kind.as_str())
            })
        {
            return Err("Invalid weather state".into());
        }
        Ok(())
    }
}
