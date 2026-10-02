//! Animals on the map: the food each plant offers them, where they live and breed, and what they do for plants
//! (pollen carried, seed dispersed).
use crate::{model::*, world::World};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

impl World {
    /// How much of a service (pollination, seed carrying) each plant species gets per habitat from the animals
    /// active there: Σ abundance × link strength / `saturation`.
    pub(crate) fn fauna_service(
        &self,
        provides: impl Fn(&FaunaLink) -> bool,
        saturation: f64,
    ) -> BTreeMap<(Entity, String), f64> {
        let season = self.season();
        let mut service = BTreeMap::new();
        for (habitat, populations) in &self.components.fauna {
            for (id, abundance) in populations {
                let Some(def) = self.fauna_definitions.get(id) else {
                    continue;
                };
                if *abundance < 1.0 || !def.active_seasons.iter().any(|s| s == season) {
                    continue;
                }
                for link in def.forage.iter().filter(|link| provides(link)) {
                    *service.entry((*habitat, link.plant.clone())).or_insert(0.0) +=
                        abundance * link.strength / saturation;
                }
            }
        }
        service
    }

    /// Animals follow their food: each species' abundance in a habitat grows towards what the plants in and
    /// around it offer, spreads to neighbours, and arrives from beyond the map where food appears.
    pub(crate) fn fauna_system(&mut self) {
        if self.fauna_definitions.is_empty() {
            return;
        }
        let days = self.days();
        let season = self.season();
        let season_index = self.elapsed_minutes / (self.config.season_length_ticks * 1440);
        if season_index != self.interactions_season {
            self.interactions_seen.clear();
            self.interactions_season = season_index;
        }
        // What each plant species offers per habitat: (flowering, fruiting, not dormant).
        let mut offer = BTreeMap::<(Entity, String), (f64, f64, f64)>::new();
        for (entity, organism) in &self.components.organisms {
            let chunk = self.components.positions[entity].chunk;
            let stage = self.components.reproduction[entity].stage.as_str();
            let o = offer
                .entry((chunk, organism.species_id.clone()))
                .or_default();
            o.0 += f64::from(u8::from(stage == "flowering"));
            o.1 += f64::from(u8::from(stage == "fruiting"));
            o.2 += f64::from(u8::from(stage != "dormant"));
        }
        let offered = |habitat: Entity, link: &FaunaLink| -> f64 {
            let (flowering, fruiting, active) = offer
                .get(&(habitat, link.plant.clone()))
                .copied()
                .unwrap_or_default();
            let plants = match link.takes.as_str() {
                "nectar" => flowering,
                "fruit" | "seed" => fruiting,
                _ => active,
            };
            plants * link.strength
        };
        let coordinates: BTreeMap<_, _> = self
            .components
            .habitats
            .iter()
            .map(|(id, h)| ((h.x, h.y), *id))
            .collect();
        let previous = self.components.fauna.clone();
        // Animals move only through habitat and arrive from beyond the map only where it links to the border;
        // how far they can hop across bare ground is their foraging range.
        let habitat_hexes = self.habitat_hexes();
        let reachable: BTreeMap<u32, BTreeSet<Entity>> = self
            .fauna_definitions
            .values()
            .map(|def| def.foraging_range)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|range| {
                (
                    range,
                    self.reachable_from_border(&habitat_hexes, range as i32),
                )
            })
            .collect();
        let mut events = vec![];
        let mut next = BTreeMap::<Entity, BTreeMap<String, f64>>::new();
        for (habitat, h) in &self.components.habitats {
            let biome = &self.components.biomes[habitat];
            let temperature = self.components.climates[habitat].temperature;
            for def in self.fauna_definitions.values() {
                let range = def.foraging_range as i32;
                let nearby: Vec<Entity> = (-range..=range)
                    .flat_map(|dx| (-range..=range).map(move |dy| (dx, dy)))
                    .filter(|offset| *offset != (0, 0))
                    .filter_map(|(dx, dy)| coordinates.get(&(h.x + dx, h.y + dy)).copied())
                    .collect();
                let forage = |habitat: Entity| -> f64 {
                    def.forage.iter().map(|link| offered(habitat, link)).sum()
                };
                // Animals live where they feed: their own patch counts fully and food within range at half its average;
                // a patch with no food of its own sees only passing visitors.
                let nearby_food = if nearby.is_empty() {
                    0.0
                } else {
                    nearby.iter().map(|n| forage(*n)).sum::<f64>() / nearby.len() as f64
                };
                let own = forage(*habitat);
                let food = own + if own > 0.0 { 0.5 } else { 0.1 } * nearby_food;
                let around = || std::iter::once(habitat).chain(nearby.iter());
                let host_nearby = def.hosts.iter().any(|plant| {
                    around().any(|n| offer.get(&(*n, plant.clone())).is_some_and(|o| o.2 > 0.0))
                }) || (def.nests_in_boxes
                    && around().any(|n| self.components.biomes[n].nest_box));
                let breeding = match (def.needs_host, host_nearby) {
                    (true, false) => 0.2,
                    (false, true) => 1.3,
                    _ => 1.0,
                };
                let pollution =
                    (1.0 - biome.pollution / def.pollution_tolerance.max(0.05)).clamp(0.0, 1.0);
                let capacity = food * def.capacity_per_forage * pollution * breeding;
                let before = previous
                    .get(habitat)
                    .and_then(|p| p.get(&def.id))
                    .copied()
                    .unwrap_or(0.0);
                let in_season = def.active_seasons.iter().any(|s| s == season);
                let active = in_season
                    && (def.temperature_range.min..=def.temperature_range.max)
                        .contains(&temperature);
                let mut after = if !in_season {
                    // Overwintering unseen (queens, pupae, birds wintering elsewhere).
                    before * (1.0 - 0.003 * days)
                } else if !active {
                    before
                } else if capacity > 0.05 {
                    let arriving = 0.03
                        * days
                        * nearby
                            .iter()
                            .filter(|n| {
                                habitat_hexes.contains(habitat) && habitat_hexes.contains(n)
                            })
                            .filter_map(|n| previous.get(n).and_then(|p| p.get(&def.id)))
                            .sum::<f64>();
                    before + 0.12 * before * (1.0 - before / capacity) * days + arriving
                } else {
                    before * (1.0 - 0.03 * days)
                };
                if active
                    && after < 1.0
                    && capacity >= 1.0
                    && reachable[&def.foraging_range].contains(habitat)
                    && self.rng.sample() < 0.003 * capacity * days
                {
                    after = after.max(1.5);
                }
                after = after.clamp(0.0, 1000.0);
                if active && before < 1.0 && after >= 1.0 {
                    events.push((*habitat, "fauna_arrived", def.id.clone(), String::new()));
                } else if active && before >= 1.0 && after < 1.0 {
                    events.push((*habitat, "fauna_left", def.id.clone(), String::new()));
                }
                if active && after >= 1.0 {
                    for link in &def.forage {
                        let key = (*habitat, def.id.clone(), link.plant.clone());
                        if offered(*habitat, link) > 0.0
                            && !self.interactions_seen.contains(&key)
                            && self.rng.sample() < link.strength * 0.3 * days
                        {
                            self.interactions_seen.insert(key);
                            events.push((
                                *habitat,
                                "interaction_observed",
                                def.id.clone(),
                                link.plant.clone(),
                            ));
                        }
                    }
                }
                if after >= 0.05 {
                    next.entry(*habitat)
                        .or_default()
                        .insert(def.id.clone(), after);
                }
            }
        }
        self.components.fauna = next;
        for (habitat, kind, animal, plant) in events {
            if kind == "fauna_arrived" && self.fauna_seen.insert(animal.clone()) {
                self.emit("first_sighting", habitat, json!({ "faunaId": animal }));
            }
            let data = if plant.is_empty() {
                json!({ "faunaId": animal })
            } else {
                json!({ "faunaId": animal, "plantId": plant })
            };
            self.emit(kind, habitat, data);
        }
        self.project_fauna();
    }

    /// Renderer fields: visible animals per habitat, plus the legacy pollinator and bird summaries.
    pub(crate) fn project_fauna(&mut self) {
        let season = self.season();
        for (habitat, h) in &mut self.components.habitats {
            let mut visible = serde_json::Map::new();
            let mut birds = serde_json::Map::new();
            let (mut pollinators, mut bird_total) = (0.0, 0.0);
            for (id, abundance) in self.components.fauna.get(habitat).into_iter().flatten() {
                let Some(def) = self.fauna_definitions.get(id) else {
                    continue;
                };
                if *abundance < 1.0 || !def.active_seasons.iter().any(|s| s == season) {
                    continue;
                }
                let count = abundance.floor();
                visible.insert(id.clone(), json!(count));
                if def.group == "bird" {
                    birds.insert(id.clone(), json!(count));
                    bird_total += count;
                } else {
                    pollinators += count;
                }
            }
            h.extra.insert("fauna".into(), Value::Object(visible));
            h.extra.insert("birds".into(), Value::Object(birds));
            h.extra.insert("birdsTotal".into(), json!(bird_total));
            h.extra
                .insert("birdsActivity".into(), json!((bird_total / 5.0).min(1.0)));
            h.extra.insert(
                "pollinatorDensity".into(),
                json!((pollinators / 10.0).min(1.0)),
            );
        }
    }
}
