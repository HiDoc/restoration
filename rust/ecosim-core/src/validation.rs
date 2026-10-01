//! The integrity check run on a loaded or synced world: every component refers to things that exist.
use crate::world::*;
use std::collections::BTreeSet;

impl World {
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
