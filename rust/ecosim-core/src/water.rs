//! Water on a site: rain, evaporation and drainage in each hex; seepage between neighbours; runoff down the lie of
//! the land, from each hex to its lowest neighbour while the ground is wet enough to shed it (a trace follows these
//! courses, and floating seed rides them to where the water stops); and groundwater, recharged by what sinks below
//! the soil and welling up again in the lowest ground.
use crate::{model::*, world::World};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// How much a full step of height (0 to 1) raises water's head, in moisture units.
const RELIEF: f64 = 0.3;
/// Share of standing water per day that level ground (elevation 0.5) sheds as runoff, doubled on a rise.
const RUNOFF: f64 = 0.8;
/// Share per day of the soil water above `DRAINED` that sinks through fully permeable ground.
const PERCOLATION: f64 = 0.08;
/// Moisture porous ground drains down to: what its soil holds against gravity.
const DRAINED: f64 = 0.3;
/// Share of a flow that still moves when it would climb to higher ground: soil water rises only by capillarity.
const CAPILLARY: f64 = 0.1;
/// Open water loses more to the air than soil does.
const OPEN_WATER_EVAPORATION: f64 = 1.6;
/// Share of the water sinking below the soil that stays in the site's groundwater (the rest goes deeper).
const RECHARGE: f64 = 0.5;
/// Share of the groundwater per day that wells up in the lowest ground.
const DISCHARGE: f64 = 0.015;
/// How low a hex must lie (0 at the site's highest ground, 1 at its lowest) for groundwater to well up there.
const SPRING_LINE: f64 = 0.7;
/// Ground holding at least this much water (soil and standing) sheds the rest downhill; drier ground soaks it up.
pub const RUNNING: f64 = 0.55;

/// The six hexes around (x, y) on the map's grid, odd rows shifted right (as the map draws them).
pub fn hex_neighbours(x: i32, y: i32) -> [(i32, i32); 6] {
    let shift = if y.rem_euclid(2) == 1 { 0 } else { -1 };
    [
        (x - 1, y),
        (x + 1, y),
        (x + shift, y - 1),
        (x + shift + 1, y - 1),
        (x + shift, y + 1),
        (x + shift + 1, y + 1),
    ]
}

impl World {
    pub(crate) fn coordinates(&self) -> BTreeMap<(i32, i32), Entity> {
        self.components
            .habitats
            .iter()
            .map(|(id, h)| ((h.x, h.y), *id))
            .collect()
    }

    /// Whether the ground is wet enough to shed water.
    pub(crate) fn runs(&self, at: Entity) -> bool {
        let biome = &self.components.biomes[&at];
        biome.moisture + biome.standing_water >= RUNNING
    }

    /// The hex water runs on to from `from`, while the ground here is wet.
    pub(crate) fn downhill(
        &self,
        from: Entity,
        coordinates: &BTreeMap<(i32, i32), Entity>,
    ) -> Option<Entity> {
        // A dam holds back what reaches it.
        self.bed(from, coordinates)
            .filter(|_| self.runs(from) && self.dam() != Some(from))
    }

    /// The bed water would take from `from`, wet or dry: its lowest neighbour, when lower.
    pub(crate) fn bed(
        &self,
        from: Entity,
        coordinates: &BTreeMap<(i32, i32), Entity>,
    ) -> Option<Entity> {
        let here = &self.components.habitats[&from];
        hex_neighbours(here.x, here.y)
            .iter()
            .filter_map(|xy| coordinates.get(xy))
            .map(|e| (*e, self.components.habitats[e].elevation))
            .filter(|(_, elevation)| *elevation < here.elevation)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| e)
    }

    /// Whether a hex holds the water that reaches it: nothing around lies lower and something lies higher (a
    /// hollow's floor, the foot of a slope). Level ground sheds a downpour off the site instead.
    pub(crate) fn holds_water(
        &self,
        at: Entity,
        coordinates: &BTreeMap<(i32, i32), Entity>,
    ) -> bool {
        if self.dam() == Some(at) {
            return true;
        }
        let here = &self.components.habitats[&at];
        let around: Vec<f64> = hex_neighbours(here.x, here.y)
            .iter()
            .filter_map(|xy| coordinates.get(xy))
            .map(|e| self.components.habitats[e].elevation)
            .collect();
        around.iter().all(|e| *e >= here.elevation) && around.iter().any(|e| *e > here.elevation)
    }

    /// Where groundwater wells up, and how strongly: hexes below the spring line, the lower the more. Level ground
    /// has none.
    pub(crate) fn springs(&self) -> BTreeMap<Entity, f64> {
        let heights = || self.components.habitats.values().map(|h| h.elevation);
        let (low, high) = (
            heights().fold(f64::INFINITY, f64::min),
            heights().fold(f64::NEG_INFINITY, f64::max),
        );
        if high - low < 1e-6 {
            return BTreeMap::new();
        }
        self.components
            .habitats
            .iter()
            .map(|(e, h)| (*e, (high - h.elevation) / (high - low) - SPRING_LINE))
            .filter(|(_, depth)| *depth > 0.0)
            .collect()
    }

    /// The hexes water passes through from `from` to where it stops (`from` itself when it does not run).
    pub(crate) fn course(&self, from: Entity) -> Vec<Entity> {
        let coordinates = self.coordinates();
        let mut path = vec![from];
        // Always downhill, so it cannot loop; the map's size bounds it.
        while let Some(next) = self.downhill(*path.last().unwrap(), &coordinates) {
            path.push(next);
        }
        path
    }

    pub(crate) fn hydrology_system(&mut self) {
        let days = self.days();
        // Where each wet hex sheds its surplus: water runs down the lie of the land.
        let coordinates = self.coordinates();
        let routes: BTreeMap<Entity, Entity> = self
            .components
            .habitats
            .keys()
            .filter_map(|e| self.downhill(*e, &coordinates).map(|to| (*e, to)))
            .collect();
        let holding: BTreeSet<Entity> = self
            .components
            .habitats
            .keys()
            .filter(|e| self.holds_water(**e, &coordinates))
            .copied()
            .collect();
        let dam = self.dam();
        let springs = self.springs();
        let mut recharge = 0.0;
        let mut arriving = BTreeMap::<Entity, f64>::new();
        for (id, biome) in &mut self.components.biomes {
            let climate = &self.components.climates[id];
            let habitat = &mut self.components.habitats.get_mut(id).unwrap();
            let rain = habitat
                .extra
                .get("isRaining")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let input = if rain {
                0.05 + self.rng.sample() * 0.08
            } else {
                0.0
            };
            let evaporation =
                (0.004 + climate.temperature.max(0.0) * 0.00025 + climate.wind * 0.004)
                    * (1.0 - biome.canopy * 0.45)
                    * if biome.standing_water > 0.0 {
                        OPEN_WATER_EVAPORATION
                    } else {
                        1.0
                    };
            // Soil water above what the ground holds seeps away, the more the higher the hex; behind a dam it
            // stays.
            let drainage = if dam == Some(*id) {
                0.0
            } else {
                (biome.moisture - 0.6).max(0.0) * 0.05 * habitat.elevation
            };
            // Surface runoff: level or sloping ground sheds a downpour within days.
            let runoff = biome.standing_water * RUNOFF * habitat.elevation;
            // Porous rock such as chalk lets rain sink away, down to what the thin soil holds.
            let percolation = ((biome.moisture + biome.standing_water - DRAINED).max(0.0))
                * PERCOLATION
                * biome.permeability;
            // Runoff runs on down the course; where it ends it pools if the land holds it there, or flows off
            // level ground. Seepage sinks to depth.
            let shed = drainage
                + match routes.get(id) {
                    Some(to) => {
                        *arriving.entry(*to).or_default() += runoff * days;
                        runoff
                    }
                    None if holding.contains(id) => 0.0,
                    None => runoff,
                };
            // Clay passes little to the groundwater below; loam some; chalk, an aquifer, all it lets through.
            recharge +=
                (drainage + percolation) * days * RECHARGE * (0.25 + biome.permeability).min(1.0);
            let water = biome.moisture + biome.standing_water + input
                - (evaporation + shed + percolation) * days;
            biome.set_water(water);
        }
        // Groundwater wells up in the lowest ground, the more the lower it lies: springs and a brook's base flow.
        let welling = if springs.is_empty() {
            0.0
        } else {
            self.groundwater * (DISCHARGE * days).min(1.0)
        };
        let weight: f64 = springs.values().sum();
        for (id, share) in &springs {
            *arriving.entry(*id).or_default() += welling * share / weight;
        }
        self.groundwater += recharge - welling;
        for (id, water) in arriving {
            let biome = self.components.biomes.get_mut(&id).unwrap();
            biome.set_water(biome.moisture + biome.standing_water + water);
        }
        for (id, habitat) in &mut self.components.habitats {
            let biome = &self.components.biomes[id];
            habitat
                .extra
                .insert("waterTable".into(), json!(0.15 + biome.moisture * 0.65));
            habitat
                .extra
                .insert("surfaceWater".into(), json!(biome.standing_water));
        }
    }

    /// Water runs from high head to low (soil water, standing water and height), never more than the source
    /// can give, so slopes drain into hollows; pollution spreads evenly.
    pub(crate) fn diffusion_system(&mut self) {
        let days = self.days();
        let coordinates: BTreeMap<_, _> = self
            .components
            .habitats
            .iter()
            .map(|(id, h)| ((h.x, h.y), *id))
            .collect();
        let mut deltas = BTreeMap::<Entity, (f64, f64)>::new();
        // Accumulate flux from the previous state, then commit simultaneously.
        for (entity, h) in &self.components.habitats {
            for offset in [(1, 0), (0, 1)] {
                if let Some(neighbor) = coordinates.get(&(h.x + offset.0, h.y + offset.1)) {
                    let a = &self.components.biomes[entity];
                    let b = &self.components.biomes[neighbor];
                    let (ea, eb) = (h.elevation, self.components.habitats[neighbor].elevation);
                    let water = |biome: &Biome| biome.moisture + biome.standing_water;
                    let head = |biome: &Biome, elevation: f64| water(biome) + elevation * RELIEF;
                    let flow = (head(a, ea) - head(b, eb)) * 0.025 * days;
                    // Water runs downhill freely; a wetter foot pushes only a little back up the slope.
                    let climbs = (flow > 0.0 && eb > ea) || (flow < 0.0 && ea > eb);
                    let moisture = (flow * if climbs { CAPILLARY } else { 1.0 })
                        .clamp(-water(b) * 0.5, water(a) * 0.5);
                    let pollution = (a.pollution - b.pollution) * 0.01 * days;
                    let d = deltas.entry(*entity).or_default();
                    d.0 -= moisture;
                    d.1 -= pollution;
                    let d = deltas.entry(*neighbor).or_default();
                    d.0 += moisture;
                    d.1 += pollution;
                }
            }
        }
        for (entity, (moisture, pollution)) in deltas {
            let biome = self.components.biomes.get_mut(&entity).unwrap();
            biome.set_water(biome.moisture + biome.standing_water + moisture);
            biome.apply("pollution", pollution);
        }
    }
}
