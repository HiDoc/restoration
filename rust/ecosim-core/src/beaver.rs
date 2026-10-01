//! The beaver (Castor fiber), a keystone engineer the player releases once on a site with running water. It dams
//! the course at its lodge, so water pools there and soaks the ground around while less runs on downstream, and it
//! fells the willow, birch, alder and hazel near its lodge for bark in autumn and winter: willow, alder and hazel
//! grow back from the stump, birch dies and lies as dead wood. With nothing left to eat for a year it leaves, and
//! its untended dam fails a year after that.
use crate::{model::*, water::hex_neighbours, world::World};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Genera a beaver eats and fells.
const FOOD: [&str; 5] = ["Salix", "Betula", "Populus", "Alnus", "Corylus"];
/// Those that grow back from the stump when felled (coppice).
const COPPICE: [&str; 3] = ["Salix", "Alnus", "Corylus"];
/// Share of a coppiced stem's biomass left on the stump.
const STUMP: f64 = 0.1;
/// Days between fellings while it lives on bark.
const FELL_EVERY_DAYS: f64 = 15.0;
/// Days without food before it leaves, and after that before its dam fails.
const HUNGRY_DAYS: f64 = 360.0;
const DAM_LASTS_DAYS: f64 = 360.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Beaver {
    /// The hex its lodge and dam stand in.
    pub hex: String,
    /// Days without food while it lives here; days since it left, once it has.
    pub hungry_days: f64,
    pub since_felling: f64,
    pub left: bool,
}

impl World {
    /// The `beaver` command: release the site's one beaver here, where water runs on to be dammed.
    pub(crate) fn release_beaver_command(&mut self, chunk: Entity) -> Result<(), String> {
        if self.beaver.is_some() {
            return Err("This site already has its beaver".into());
        }
        if self.bed(chunk, &self.coordinates()).is_none() {
            return Err("No water runs on from here to dam".into());
        }
        self.beaver = Some(Beaver {
            hex: self.components.habitats[&chunk].id.clone(),
            hungry_days: 0.0,
            since_felling: 0.0,
            left: false,
        });
        self.emit("beaver_released", chunk, json!({}));
        Ok(())
    }

    fn lodge(&self) -> Option<Entity> {
        let hex = &self.beaver.as_ref()?.hex;
        self.components
            .habitats
            .iter()
            .find(|(_, h)| &h.id == hex)
            .map(|(e, _)| *e)
    }

    /// The hex a standing dam holds water in: the lodge, until the dam fails after the beaver has gone.
    pub(crate) fn dam(&self) -> Option<Entity> {
        let beaver = self.beaver.as_ref()?;
        if beaver.left && beaver.hungry_days > DAM_LASTS_DAYS {
            return None;
        }
        self.lodge()
    }

    /// What a hex shows of the beaver: its "lodge", an abandoned "dam", or "gone" once the dam has failed.
    pub(crate) fn beaver_at(&self, hex: &str) -> Option<&'static str> {
        let beaver = self.beaver.as_ref().filter(|b| b.hex == hex)?;
        Some(match (beaver.left, self.dam().is_some()) {
            (false, _) => "lodge",
            (true, true) => "dam",
            (true, false) => "gone",
        })
    }

    pub(crate) fn beaver_system(&mut self) {
        let days = self.days();
        let Some(lodge) = self.lodge() else { return };
        if self.beaver.as_ref().unwrap().left {
            self.beaver.as_mut().unwrap().hungry_days += days;
            return;
        }
        let bark_season = matches!(self.season(), "autumn" | "winter");
        let here = &self.components.habitats[&lodge];
        let coordinates = self.coordinates();
        let range: Vec<Entity> = std::iter::once(lodge)
            .chain(
                hex_neighbours(here.x, here.y)
                    .iter()
                    .filter_map(|xy| coordinates.get(xy).copied()),
            )
            .collect();
        let genus = |species: &str| {
            self.definitions
                .get(species)
                .map(|d| d.genus.clone())
                .unwrap_or_default()
        };
        // The stoutest stem in reach.
        let food = self
            .components
            .organisms
            .iter()
            .filter(|(e, o)| {
                range.contains(&self.components.positions[e].chunk)
                    && FOOD.contains(&genus(&o.species_id).as_str())
            })
            .map(|(e, o)| (*e, o.species_id.clone(), self.components.growth[e].biomass))
            .filter(|(_, _, biomass)| *biomass > 0.2)
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let coppiced = food
            .as_ref()
            .is_some_and(|(_, species, _)| COPPICE.contains(&genus(species).as_str()));
        let beaver = self.beaver.as_mut().unwrap();
        let Some((stem, species, biomass)) = food else {
            beaver.hungry_days += days;
            if beaver.hungry_days >= HUNGRY_DAYS {
                beaver.left = true;
                beaver.hungry_days = 0.0;
                self.emit("beaver_left", lodge, json!({}));
            }
            return;
        };
        beaver.hungry_days = 0.0;
        if bark_season {
            beaver.since_felling += days;
        }
        if beaver.since_felling < FELL_EVERY_DAYS {
            return;
        }
        beaver.since_felling = 0.0;
        let chunk = self.components.positions[&stem].chunk;
        self.leave_deadwood(chunk, &species);
        if coppiced {
            self.components.growth.get_mut(&stem).unwrap().biomass = biomass * STUMP;
        } else {
            self.emit(
                "species_die",
                chunk,
                json!({"speciesId": species, "cause": "felled", "biomass": biomass}),
            );
            self.record_death(stem, chunk, "felled");
            self.despawn(stem);
        }
        self.emit(
            "beaver_felled",
            chunk,
            json!({"speciesId": species, "coppiced": coppiced}),
        );
    }
}
