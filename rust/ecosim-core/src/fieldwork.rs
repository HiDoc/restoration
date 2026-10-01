//! Fieldwork: soil and water samples, the germination tray grown from a sample, charted watercourses, and the
//! strandline where water leaves the seed it carried.
use crate::{
    model::*,
    world::{pouch_seed, World},
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Days a germination tray takes to show what the soil holds.
const TRAY_DAYS: u64 = 14;
/// Drifted seed one search of a strandline turns up, at most.
const STRANDLINE_SEEDS: usize = 5;

impl World {
    /// The `trace` command: the course from this hex is charted, and drawn on the map from now on.
    pub(crate) fn trace_command(&mut self, chunk: Entity) {
        let id = self.components.habitats[&chunk].id.clone();
        self.charted.insert(id);
    }

    /// The `strandline` command: gather the seed water left where it slowed, once a season. The host may name a
    /// seed washed down from beyond the site (`beyond`), where a stream flows in from upstream.
    pub(crate) fn strandline_command(&mut self, chunk: Entity, data: &Value) -> Result<(), String> {
        let season = self.elapsed_minutes / (self.config.season_length_ticks * 1440);
        let beyond = data
            .get("beyond")
            .and_then(Value::as_str)
            .filter(|id| self.definitions.contains_key(*id))
            .map(str::to_owned);
        let habitat = self.components.habitats.get_mut(&chunk).unwrap();
        if habitat
            .extra
            .get("strandlineSeason")
            .and_then(Value::as_u64)
            == Some(season)
        {
            return Err("This strandline was searched this season".into());
        }
        let mut found = vec![];
        let mut at = 0;
        while at < habitat.seeds.len() && found.len() < STRANDLINE_SEEDS {
            if habitat.seeds[at].extra.contains_key("drift") {
                let mut seed = habitat.seeds.remove(at);
                seed.extra.remove("drift");
                found.push(Seed {
                    x: 0.5,
                    y: 0.5,
                    maturity_ticks: 0,
                    ..seed
                });
            } else {
                at += 1;
            }
        }
        found.extend(beyond.map(|species| pouch_seed(species, BTreeMap::new())));
        if found.is_empty() {
            return Err("Nothing lies on the strandline".into());
        }
        habitat
            .extra
            .insert("strandlineSeason".into(), json!(season));
        let mut counts = BTreeMap::<String, usize>::new();
        for seed in &found {
            *counts.entry(seed.species_id.clone()).or_default() += 1;
        }
        self.inventory.extend(found);
        self.emit("strandline_searched", chunk, json!({ "counts": counts }));
        Ok(())
    }

    /// The `sample` command: read the hex's soil and water, and start a tray of its soil. Each buried seed comes
    /// up in the tray as often as it is viable.
    pub(crate) fn sample_command(&mut self, chunk: Entity) {
        let biome = self.components.biomes[&chunk].clone();
        let seeds: Vec<(String, f64)> = self.components.habitats[&chunk]
            .seeds
            .iter()
            .map(|seed| (seed.species_id.clone(), seed.viability))
            .collect();
        let tray: BTreeSet<String> = seeds
            .into_iter()
            .filter(|(_, viability)| self.rng.sample() < *viability)
            .map(|(species, _)| species)
            .collect();
        let tray_ticks = TRAY_DAYS * 1440 / self.config.time_per_tick_minutes;
        let id = self.components.habitats[&chunk].id.clone();
        self.samples.insert(
            id,
            Sample {
                tick: self.tick,
                ph: biome.ph,
                moisture: biome.moisture,
                nutrients: biome.soil,
                pollution: biome.pollution,
                standing_water: biome.standing_water,
                tray: tray.into_iter().collect(),
                tray_ready: self.tick + tray_ticks.max(1),
            },
        );
    }

    /// Tell the player when a tray has grown on.
    pub(crate) fn tray_system(&mut self) {
        let ready: Vec<(String, Vec<String>)> = self
            .samples
            .iter()
            .filter(|(_, sample)| sample.tray_ready == self.tick)
            .map(|(id, sample)| (id.clone(), sample.tray.clone()))
            .collect();
        for (id, species) in ready {
            let chunk = *self
                .components
                .habitats
                .iter()
                .find(|(_, h)| h.id == id)
                .unwrap()
                .0;
            self.emit("tray_ready", chunk, json!({ "species": species }));
        }
    }
}
