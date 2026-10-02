//! What the host tells the engine about each species: plants, animals and fungi, and how they link.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SpeciesDefinition {
    pub id: String,
    pub category: String,
    pub max_biomass: f64,
    pub growth_rate: f64,
    pub lifespan_ticks: u64,
    pub reproduction_threshold: f64,
    pub reproduction_need: f64,
    pub seed_production: f64,
    pub seed_maturity_ticks: u64,
    pub reproduction_seasons: Vec<String>,
    pub temperature_range: Range,
    pub moisture_range: Range,
    pub light_requirement: f64,
    pub shade_tolerance_max: f64,
    pub dispersal_range: f64,
    /// How its seed travels: "wind", "animal", "water", "gravity" or "ballistic".
    pub seed_dispersal: String,
    pub pollination: String,
    /// Age before a plant can flower; 0 means biomass alone decides.
    pub maturity_days: f64,
    /// New shoots per plant per growing day from runners, rhizomes or bulbs.
    pub clonal_rate: f64,
    /// Catalogue phenology; when absent, `reproduction_seasons` drives a flower-then-fruit cycle.
    pub ecology: Option<Ecology>,
    /// Only species of one genus can cross. Empty means the species crosses with nothing.
    pub genus: String,
    /// For a hybrid, the non-hybrid species it descends from, sorted.
    pub hybrid_of: Vec<String>,
    /// How well roots stand standing water [0-1]: 0 drowns, 1 is a marsh plant.
    pub flood_tolerance: f64,
    /// Soil pH the species grows in without stress.
    #[serde(rename = "pHRange")]
    pub ph_range: Range,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ecology {
    pub flowering_seasons: Vec<String>,
    pub fruiting_seasons: Vec<String>,
    pub dormant_seasons: Vec<String>,
}

impl Default for SpeciesDefinition {
    fn default() -> Self {
        Self {
            id: "common_grass".into(),
            category: "grass".into(),
            max_biomass: 0.5,
            growth_rate: 1.5,
            lifespan_ticks: 2000,
            reproduction_threshold: 0.05,
            reproduction_need: 0.3,
            seed_production: 120.0,
            seed_maturity_ticks: 2,
            reproduction_seasons: vec!["spring".into(), "summer".into(), "autumn".into()],
            temperature_range: Range {
                min: -5.0,
                max: 35.0,
            },
            moisture_range: Range { min: 0.1, max: 0.9 },
            light_requirement: 0.3,
            shade_tolerance_max: 0.4,
            dispersal_range: 2.0,
            seed_dispersal: String::new(),
            pollination: "self".into(),
            maturity_days: 0.0,
            clonal_rate: 0.0,
            ecology: None,
            genus: String::new(),
            hybrid_of: vec![],
            ph_range: Range {
                min: 0.0,
                max: 14.0,
            },
            flood_tolerance: 0.0,
        }
    }
}

/// A fungus: how it lives ("mycorrhizal", "parasite" or "saprotroph"), the plants it lives with or on, and
/// when it fruits.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FungusDefinition {
    pub id: String,
    pub lifestyle: String,
    pub hosts: Vec<String>,
    pub fruiting_seasons: Vec<String>,
}

/// An animal species: what it eats, where it can breed and when it is about.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FaunaDefinition {
    pub id: String,
    /// "bee", "butterfly", "hoverfly", "bird", …
    pub group: String,
    pub active_seasons: Vec<String>,
    pub temperature_range: Range,
    pub pollution_tolerance: f64,
    /// Hexes it forages across; also how far it spreads.
    pub foraging_range: u32,
    /// Animals supported per unit of forage (one plant in the right stage × link strength).
    pub capacity_per_forage: f64,
    pub forage: Vec<FaunaLink>,
    /// Larval host or nesting plants.
    pub hosts: Vec<String>,
    /// Without a host in range the population cannot breed (e.g. butterflies without larval food plants).
    pub needs_host: bool,
    /// Nests in holes, so a nest box serves it as a host plant would (tits, nuthatch).
    pub nests_in_boxes: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FaunaLink {
    pub plant: String,
    pub strength: f64,
    /// "nectar" (plant flowering), "fruit" or "seed" (plant fruiting), "insects" (plant not dormant).
    pub takes: String,
    pub pollinates: bool,
    pub disperses: bool,
}
