use crate::{model::*, world::World};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Shade per unit of shrub biomass, against a tree's.
const SHRUB_SHADE: f64 = 2.0;

impl World {
    pub(crate) fn days(&self) -> f64 {
        self.config.time_per_tick_minutes as f64 / 1440.0
    }

    pub(crate) fn climate_system(&mut self) {
        let year_minutes = self.config.season_length_ticks * 1440 * 4;
        let phase = (self.elapsed_minutes % year_minutes) as f64 / year_minutes as f64;
        // Continuous triangular seasons avoid platform-specific transcendental functions.
        let warmth = 1.0 - 4.0 * (phase - 0.375).abs().min(1.0 - (phase - 0.375).abs());
        let days = self.days();
        for weather in &mut self.weather {
            weather.remaining_minutes = weather
                .remaining_minutes
                .saturating_sub(self.config.time_per_tick_minutes);
        }
        self.weather.retain(|weather| weather.remaining_minutes > 0);
        if self.weather.len() < 2 && self.rng.sample() < 0.025 * days {
            let kind = match self.season() {
                "summer" => {
                    if self.rng.sample() < 0.65 {
                        "drought"
                    } else {
                        "storm"
                    }
                }
                "winter" => "cold_snap",
                _ => "storm",
            };
            let duration_days = if kind == "drought" {
                18
            } else if kind == "cold_snap" {
                8
            } else {
                4
            };
            let habitats: Vec<_> = self.components.habitats.keys().copied().collect();
            if !habitats.is_empty() {
                let entity = habitats[(self.rng.sample() * habitats.len() as f64) as usize];
                let habitat = &self.components.habitats[&entity];
                let weather = Weather {
                    id: format!("weather_{}", self.tick),
                    kind: kind.into(),
                    center_x: habitat.x,
                    center_y: habitat.y,
                    radius: 2,
                    intensity: 0.5 + self.rng.sample() * 0.5,
                    start_tick: self.tick,
                    duration: duration_days * 1440 / self.config.time_per_tick_minutes,
                    remaining_minutes: duration_days * 1440,
                };
                self.emit(
                    "weather_change",
                    entity,
                    json!({"type":kind,"intensity":weather.intensity,"duration":weather.duration}),
                );
                self.weather.push(weather);
            }
        }
        for (id, climate) in &mut self.components.climates {
            let habitat = &mut self.components.habitats.get_mut(id).unwrap();
            let latitude = habitat.y as f64 / f64::from(self.config.world_height).max(1.0);
            let modifier = habitat
                .extra
                .get("temperatureModifier")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let weather = self.weather.iter().find(|w| {
                (w.center_x - habitat.x).abs() <= w.radius
                    && (w.center_y - habitat.y).abs() <= w.radius
            });
            let kind = weather.map_or("", |w| w.kind.as_str());
            let intensity = weather.map_or(0.0, |w| w.intensity);
            let weather_temperature = match kind {
                "drought" => 5.0 * intensity,
                "cold_snap" => -9.0 * intensity,
                _ => 0.0,
            };
            let target = 15.0 + 12.0 * warmth - 3.0 * (latitude - 0.5).abs()
                + modifier
                + weather_temperature;
            climate.temperature += (target + (self.rng.sample() - 0.5) * 3.0 - climate.temperature)
                * (0.3 * days).min(1.0);
            climate.light = (0.65 + warmth * 0.25).clamp(0.2, 1.0);
            climate.wind = (0.2 + self.rng.sample() * 0.3).clamp(0.0, 1.0);
            climate.rain_likelihood = (0.15 - warmth * 0.04).clamp(0.0, 1.0);
            if kind == "drought" {
                climate.rain_likelihood *= 0.05;
            }
            if kind == "storm" {
                climate.rain_likelihood = 0.65 + intensity * 0.25;
                climate.wind = 0.65 + intensity * 0.3;
            }
            let rain = self.rng.sample() < climate.rain_likelihood * days;
            habitat.extra.insert("isRaining".into(), json!(rain));
            habitat.extra.insert(
                "weatherType".into(),
                json!(if !kind.is_empty() {
                    kind
                } else if rain {
                    "rain"
                } else if warmth > 0.7 {
                    "clear"
                } else {
                    "cloudy"
                }),
            );
        }
    }

    pub(crate) fn effect_system(&mut self) {
        let days = self.days();
        for (id, habitat) in &mut self.components.habitats {
            let biome = self.components.biomes.get_mut(id).unwrap();
            habitat.residues.retain_mut(|(_, residue)| {
                let duration = residue["duration"].as_f64().unwrap_or(0.0) - days;
                residue["duration"] = json!(duration);
                let strength = residue["strength"].as_f64().unwrap_or(1.0);
                if let Some(effects) = residue["effects"].as_object() {
                    for (name, value) in effects {
                        biome.apply(name, value.as_f64().unwrap_or(0.0) * strength * days * 0.01);
                    }
                }
                duration > 0.0
            });
        }
    }

    pub(crate) fn ecosystem_system(&mut self) {
        let days = self.days();
        let mut richness = BTreeMap::<Entity, BTreeMap<String, usize>>::new();
        let mut biomass = BTreeMap::<Entity, (f64, f64, f64)>::new();
        let mut shrubs = BTreeMap::<Entity, f64>::new();
        for (entity, organism) in &self.components.organisms {
            let chunk = self.components.positions[entity].chunk;
            *richness
                .entry(chunk)
                .or_default()
                .entry(organism.species_id.clone())
                .or_default() += 1;
            let growth = &self.components.growth[entity];
            let b = biomass.entry(chunk).or_default();
            b.0 += growth.biomass;
            b.2 += growth.health;
            match self
                .definitions
                .get(&organism.species_id)
                .map(|d| d.category.as_str())
            {
                Some("tree") => b.1 += growth.biomass,
                Some("shrub") => *shrubs.entry(chunk).or_default() += growth.biomass,
                _ => {}
            }
        }
        for (entity, biome) in &mut self.components.biomes {
            let species = richness.get(entity);
            let count = species.map_or(0, |s| s.values().sum::<usize>());
            let unique = species.map_or(0, BTreeMap::len);
            let (total, trees, health) = biomass.get(entity).copied().unwrap_or_default();
            biome.canopy = (trees / 100.0).clamp(0.0, 0.9);
            // A shrub is mostly leaf where a tree is mostly trunk: per unit of biomass it shades twice as much.
            biome.shrub_cover =
                (shrubs.get(entity).copied().unwrap_or(0.0) * SHRUB_SHADE / 100.0).clamp(0.0, 0.9);
            biome.diversity = (unique as f64 / 5.0).min(1.0);
            biome.pollution = (biome.pollution - (0.00012 + total * 0.000004) * days).max(0.0);
            biome.soil = (biome.soil
                + (0.0001 + biome.diversity * 0.0004 - total * 0.000001) * days)
                .clamp(0.0, 1.0);
            biome.vitality = ((if count > 0 {
                health / count as f64
            } else {
                0.0
            }) * 0.35
                + biome.soil * 0.25
                + (1.0 - biome.pollution) * 0.15
                + biome.diversity * 0.15
                + (count as f64 / 12.0).min(1.0) * 0.1)
                .clamp(0.0, 1.0);
            biome.succession =
                (biome.succession + (biome.vitality - 0.4) * 0.001 * days).clamp(0.0, 1.0);
            biome.invasion =
                (biome.invasion + (0.3 - biome.vitality) * 0.001 * days).clamp(0.0, 1.0);
            let h = self.components.habitats.get_mut(entity).unwrap();
            let climate = &self.components.climates[entity];
            h.extra.insert(
                "groundLight".into(),
                json!(climate.light * (1.0 - biome.canopy * 0.7)),
            );
        }
    }
}
