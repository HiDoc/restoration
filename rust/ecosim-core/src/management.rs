//! Managing the land as wardens do: coppicing a wood, cutting a hay meadow, putting up a nest box. Each holds back
//! what succession would otherwise bring: shade closing over the ground, scrub over the meadow.
use crate::{definitions::SpeciesDefinition, model::*, world::World};
use serde_json::json;
use std::collections::BTreeMap;

/// Genera that grow back from the stump when cut (coppice); hawthorn as in a laid hedge.
pub(crate) const COPPICE: [&str; 6] = [
    "Salix",
    "Alnus",
    "Corylus",
    "Quercus",
    "Fraxinus",
    "Crataegus",
];
/// Share of a coppiced stem's biomass left on the stump.
pub(crate) const STUMP: f64 = 0.1;
/// Biomass a grass or herb keeps after a hay cut, as a mower leaves stubble at one height: tall plants lose
/// most, low rosettes nothing. Below its flowering size, a cut plant flowers again only once it has grown back.
const STUBBLE: f64 = 0.1;
/// Nutrients carried off the hex with the hay: cutting year after year leaves the poorer ground meadow flowers
/// hold on to and coarse grasses do not.
const HAY_NUTRIENTS: f64 = 0.03;
/// A tree or shrub still below this share of its full size is young enough for the cut to take.
const SEEDLING: f64 = 0.25;

impl World {
    fn stems(&self, chunk: Entity, keep: impl Fn(&SpeciesDefinition) -> bool) -> Vec<Entity> {
        self.components
            .organisms
            .iter()
            .filter(|(entity, organism)| {
                self.components.positions[entity].chunk == chunk
                    && self
                        .definitions
                        .get(&organism.species_id)
                        .is_some_and(&keep)
            })
            .map(|(entity, _)| *entity)
            .collect()
    }

    /// Cut every stout shrub and coppicing tree in the hex to the stump; each grows back, and leaves its wood lying.
    pub(crate) fn coppice_command(&mut self, chunk: Entity) -> Result<(), String> {
        let stems: Vec<Entity> = self
            .stems(chunk, |def| {
                def.category == "shrub" || COPPICE.contains(&def.genus.as_str())
            })
            .into_iter()
            .filter(|stem| self.components.growth[stem].biomass > 0.2)
            .collect();
        if stems.is_empty() {
            return Err("Nothing here grows back from the stump".into());
        }
        for stem in &stems {
            let species = self.components.organisms[stem].species_id.clone();
            self.leave_deadwood(chunk, &species);
            self.components.growth.get_mut(stem).unwrap().biomass *= STUMP;
        }
        self.emit("coppiced", chunk, json!({ "stems": stems.len() }));
        Ok(())
    }

    /// Cut the hex for hay: grasses and herbs back to stubble, tree and shrub seedlings gone, nutrients carried off.
    pub(crate) fn hay_cut_command(&mut self, chunk: Entity) -> Result<(), String> {
        let sward = self.stems(chunk, |def| {
            matches!(def.category.as_str(), "grass" | "herb")
        });
        let seedlings: Vec<Entity> = self
            .stems(chunk, |def| {
                matches!(def.category.as_str(), "tree" | "shrub")
            })
            .into_iter()
            .filter(|stem| {
                let max = self.definitions[&self.components.organisms[stem].species_id].max_biomass;
                self.components.growth[stem].biomass < SEEDLING * max
            })
            .collect();
        if sward.is_empty() && seedlings.is_empty() {
            return Err("Nothing here to cut".into());
        }
        for stem in &sward {
            let growth = self.components.growth.get_mut(stem).unwrap();
            growth.biomass = growth.biomass.min(STUBBLE);
        }
        for seedling in &seedlings {
            let species = self.components.organisms[seedling].species_id.clone();
            self.emit(
                "species_die",
                chunk,
                json!({ "speciesId": species, "cause": "cut" }),
            );
            self.record_death(*seedling, chunk, "cut");
            self.despawn(*seedling);
        }
        self.components
            .biomes
            .get_mut(&chunk)
            .unwrap()
            .apply("soil", -HAY_NUTRIENTS);
        self.emit(
            "hay_cut",
            chunk,
            json!({ "cut": sward.len(), "seedlings": seedlings.len() }),
        );
        Ok(())
    }

    /// Clear a small patch to sow in a full hex: the smallest plant of its commonest kind makes way. Plants the
    /// player follows are left standing.
    pub(crate) fn clear_patch(&mut self, chunk: Entity) -> Result<(), String> {
        let mut kinds = BTreeMap::<&str, Vec<Entity>>::new();
        for stem in self.stems(chunk, |_| true) {
            let organism = &self.components.organisms[&stem];
            if !self.tags.contains_key(&organism.id) {
                kinds.entry(&organism.species_id).or_default().push(stem);
            }
        }
        let biomass = |stem: &Entity| self.components.growth[stem].biomass;
        let (species, smallest) = kinds
            .into_iter()
            .max_by_key(|(_, stems)| stems.len())
            .and_then(|(species, stems)| {
                let smallest = stems
                    .into_iter()
                    .min_by(|a, b| biomass(a).total_cmp(&biomass(b)))?;
                Some((species.to_string(), smallest))
            })
            .ok_or("Every plant here is tagged")?;
        self.emit(
            "species_die",
            chunk,
            json!({ "speciesId": species, "cause": "cut" }),
        );
        self.despawn(smallest);
        Ok(())
    }

    /// Put up a nest box: a hole to nest in for the birds that take one, as an old tree offers.
    pub(crate) fn nest_box_command(&mut self, chunk: Entity) -> Result<(), String> {
        let biome = self.components.biomes.get_mut(&chunk).unwrap();
        if biome.nest_box {
            return Err("This hex already has its nest box".into());
        }
        biome.nest_box = true;
        self.emit("nest_box", chunk, json!({}));
        Ok(())
    }
}
