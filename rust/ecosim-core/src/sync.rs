//! Bringing the host's chunks into the world: hexes, plants and seed matched to what the engine already holds.
use crate::{model::*, world::*};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

impl World {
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
}
