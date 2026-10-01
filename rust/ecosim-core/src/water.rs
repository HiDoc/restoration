//! Where water runs: over the lie of the land, from each hex to its lowest neighbour, while the ground is wet
//! enough to shed it. A trace follows these courses, and floating seed rides them to where the water stops.
use crate::{model::*, world::World};
use std::collections::BTreeMap;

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
}
