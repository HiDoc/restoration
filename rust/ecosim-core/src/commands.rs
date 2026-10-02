//! The player's commands: checked, applied now or queued for their tick, and the seed pouch they draw on.
use crate::{genetics::origin_of, model::*, world::*};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

impl World {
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

    pub(crate) fn validate_command(&self, command: &Command) -> Result<(), String> {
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
            "coppice",
            "hay_cut",
            "nest_box",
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

    pub(crate) fn apply_command(&mut self, command: Command) -> Result<(), String> {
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
            "coppice" => self.coppice_command(chunk)?,
            "hay_cut" => self.hay_cut_command(chunk)?,
            "nest_box" => self.nest_box_command(chunk)?,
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

    /// A keepsake of a restored site: `per_kind` seeds of each of its `kinds` commonest species, taken from the
    /// soil's seed bank among seed set here, so they keep the site as their origin wherever they are sown.
    pub fn save_seed(&mut self, kinds: usize, per_kind: usize) {
        let site = self.config.site.clone();
        let born_here = |seed: &Seed| origin_of(&seed.extra) == site;
        let mut counts = BTreeMap::<String, usize>::new();
        for seed in self.components.habitats.values().flat_map(|h| &h.seeds) {
            if born_here(seed) {
                *counts.entry(seed.species_id.clone()).or_default() += 1;
            }
        }
        let mut common: Vec<_> = counts.into_iter().collect();
        common.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (species, _) in common.into_iter().take(kinds) {
            let mut wanted = per_kind;
            for habitat in self.components.habitats.values_mut() {
                while wanted > 0 {
                    let Some(i) = habitat
                        .seeds
                        .iter()
                        .position(|s| s.species_id == species && born_here(s))
                    else {
                        break;
                    };
                    self.inventory.push(habitat.seeds.remove(i));
                    wanted -= 1;
                }
            }
        }
    }
}
