//! Plants through the year: growth and the stresses that limit it, flowering, fruiting and seed (floating seed
//! rides the water), germination, and spreading without seed.
use crate::{fungi, genetics::trait_value, model::*, world::World};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Share of a water-dispersed plant's seed that running water takes.
const FLOAT_SHARE: f64 = 0.5;
/// Stress per pH unit outside a species' range: a whole unit off is about as hard as moderate drought.
const PH_STRESS: f64 = 0.3;

impl World {
    pub(crate) fn growth_system(&mut self) {
        let days = self.days();
        let winter = self.season() == "winter";
        let mut populations = BTreeMap::<Entity, usize>::new();
        for position in self.components.positions.values() {
            *populations.entry(position.chunk).or_default() += 1;
        }
        let mut dead = vec![];
        let partners = self.fungal_partners();
        let none = vec![];
        for (entity, organism) in &self.components.organisms {
            let position = &self.components.positions[entity];
            let biome = &self.components.biomes[&position.chunk];
            let climate = &self.components.climates[&position.chunk];
            let fallback = SpeciesDefinition::default();
            let def = self
                .definitions
                .get(&organism.species_id)
                .unwrap_or(&fallback);
            let partnered = partners.get(&organism.species_id).unwrap_or(&none);
            let mycorrhiza = self.fungal_partner(partnered, position.chunk, "mycorrhizal");
            let rot = self.fungal_partner(partnered, position.chunk, "parasite");
            let growth = self.components.growth.get_mut(entity).unwrap();
            growth.age += 1;
            growth.age_days += days;
            let drought = trait_value(&organism.extra, "drought_tolerance");
            let cold = trait_value(&organism.extra, "cold_resistance");
            let dry = (def.moisture_range.min - biome.moisture).max(0.0)
                * (1.5 - drought)
                * (1.0 - fungi::DROUGHT_RELIEF * mycorrhiza);
            // Standing water drowns roots that cannot take it; saturated soil stresses dryland plants.
            let wet = (biome.moisture - def.moisture_range.max).max(0.0) * 0.4
                + biome.standing_water * (1.0 - def.flood_tolerance);
            let moisture_stress = (dry + wet).min(1.0);
            let chill =
                (def.temperature_range.min - climate.temperature - cold * 5.0).max(0.0) / 20.0;
            let heat = (climate.temperature - def.temperature_range.max).max(0.0) / 20.0;
            let temperature_stress = chill + heat;
            // Soil outside the species' pH range, in pH units.
            let soil_ph =
                (def.ph_range.min - biome.ph).max(0.0) + (biome.ph - def.ph_range.max).max(0.0);
            // Trees shade everything below them; shrubs shade the ground layer beneath them as well.
            let understorey = matches!(def.category.as_str(), "grass" | "herb" | "fern" | "moss");
            let shade = (biome.canopy + if understorey { biome.shrub_cover } else { 0.0 }).min(0.9);
            let ground_light = climate.light * (1.0 - shade * (1.0 - def.shade_tolerance_max));
            let light_stress = (def.light_requirement - ground_light).max(0.0);
            let density =
                populations[&position.chunk] as f64 / self.config.max_population_per_chunk as f64;
            // Dormant plants (winter, or a spring ephemeral's summer bulb) shelter below ground: they
            // neither grow nor feel most of the weather.
            let dormant = self.components.reproduction[entity].stage == "dormant";
            let stress = (moisture_stress * 0.8
                + temperature_stress * 0.7
                + biome.pollution * 0.7
                + light_stress * 0.4
                + soil_ph * PH_STRESS)
                * if dormant { 0.25 } else { 1.0 };
            let recovery = if biome.moisture < 0.04 { 0.0 } else { 0.006 };
            let crowding = (density - 0.8).max(0.0) * 0.025;
            // Honey Fungus in the roots finishes off a host already struggling.
            let root_rot = if growth.health < fungi::STRESSED {
                fungi::ROT * rot
            } else {
                0.0
            };
            growth.health = (growth.health
                + (recovery - stress * 0.06 - crowding - root_rot) * days)
                .clamp(0.0, 1.0);
            // A plant losing health is limited by whichever stress costs it most, in health per day.
            let scale = 0.06 * if dormant { 0.25 } else { 1.0 };
            let costs = [
                ("drought", dry.min(1.0) * 0.8 * scale),
                ("waterlogging", wet * 0.8 * scale),
                ("cold", chill * 0.7 * scale),
                ("heat", heat * 0.7 * scale),
                ("pollution", biome.pollution * 0.7 * scale),
                ("shade", light_stress * 0.4 * scale),
                ("soil_ph", soil_ph * PH_STRESS * scale),
                ("crowding", crowding),
                ("root_rot", root_rot),
            ];
            let (worst, cost) = costs
                .into_iter()
                .fold(("", 0.0), |a, b| if b.1 > a.1 { b } else { a });
            let limit = if growth.age_days > def.lifespan_ticks as f64 {
                Some("old_age")
            } else if stress * 0.06 + crowding + root_rot > recovery && cost > 0.0 {
                Some(worst)
            } else {
                None
            };
            if growth.limit.as_deref() != limit {
                growth.limit = limit.map(str::to_owned);
            }
            let nutrient = (0.65 + trait_value(&organism.extra, "nutrient_efficiency") * 0.7)
                * (1.0 + fungi::NUTRIENT_GAIN * mycorrhiza);
            let efficiency = 0.6 + trait_value(&organism.extra, "growth_efficiency") * 0.8;
            let suitability =
                (1.0 - stress).max(0.0) * growth.health * (0.3 + biome.soil * 0.7) * nutrient;
            let growth_rate = def.growth_rate
                * 0.025
                * efficiency
                * suitability
                * (1.0 - density * 0.8).max(0.05)
                * if dormant {
                    0.0
                } else if winter {
                    0.12
                } else {
                    1.0
                };
            growth.biomass = (growth.biomass
                + growth_rate * (1.0 - growth.biomass / def.max_biomass).max(0.0) * days)
                .clamp(0.0, def.max_biomass);
            let lifetime_days = growth.age_days;
            if lifetime_days > def.lifespan_ticks as f64 {
                growth.health = (growth.health - 0.025 * days).max(0.0);
            }
            if growth.health <= 0.0 {
                let cause = growth
                    .limit
                    .clone()
                    .unwrap_or_else(|| "environmental_stress".into());
                dead.push((
                    *entity,
                    position.chunk,
                    organism.species_id.clone(),
                    cause,
                    growth.biomass,
                    growth.age,
                ));
            }
        }
        for (entity, chunk, species, cause, biomass, age) in dead {
            self.leave_deadwood(chunk, &species);
            self.components
                .biomes
                .get_mut(&chunk)
                .unwrap()
                .apply("soil", biomass * 0.003);
            self.emit(
                "species_die",
                chunk,
                json!({"speciesId":species,"cause":cause,"biomass":biomass,"age":age}),
            );
            self.record_death(entity, chunk, &cause);
            self.despawn(entity);
        }
    }

    pub(crate) fn reproduction_system(&mut self) {
        let days = self.days();
        let season = self.season();
        let season_progress = (self.elapsed_minutes % (self.config.season_length_ticks * 1440))
            as f64
            / (self.config.season_length_ticks * 1440) as f64;
        // A species "starts flowering" (or ripens seed) in a chunk when its first plant there does.
        let stage_before: BTreeSet<(Entity, String, String)> = self
            .components
            .organisms
            .iter()
            .map(|(entity, organism)| {
                (
                    self.components.positions[entity].chunk,
                    organism.species_id.clone(),
                    self.components.reproduction[entity].stage.clone(),
                )
            })
            .collect();
        let mut announcements = BTreeSet::new();
        // In a mast year the trees fruit together, far beyond their usual crop.
        let mast = self.rare_effect("mast_year");
        let visits = self.fauna_service(|link| link.pollinates, 4.0);
        let dispersers = self.fauna_service(|link| link.disperses, 2.0);
        let mut offspring = vec![];
        for (entity, organism) in &self.components.organisms {
            let fallback = SpeciesDefinition::default();
            let def = self
                .definitions
                .get(&organism.species_id)
                .unwrap_or(&fallback);
            let growth = &self.components.growth[entity];
            let position = &self.components.positions[entity];
            let biome = &self.components.biomes[&position.chunk];
            let reproduction = self.components.reproduction.get_mut(entity).unwrap();
            let mature = growth.biomass >= def.reproduction_threshold
                && growth.health > 0.4
                && growth.age_days >= def.maturity_days;
            let stage = phenology_stage(def, season, season_progress, mature);
            if stage == "flowering" {
                // A new bloom starts unpollinated; visits while it flowers decide the later fruit.
                if reproduction.stage != "flowering" {
                    reproduction.pollinated = 0.0;
                    reproduction.pollen = None;
                }
                let visits = visits
                    .get(&(position.chunk, organism.species_id.clone()))
                    .copied()
                    .unwrap_or(0.0)
                    .min(1.0);
                reproduction.pollinated = (reproduction.pollinated + visits * 0.05 * days).min(1.0);
            }
            reproduction.stage = stage.into();
            let event = match stage {
                "flowering" => "flowering_started",
                "fruiting" => "seeds_ripe",
                _ => "",
            };
            let key = (
                position.chunk,
                organism.species_id.clone(),
                stage.to_owned(),
            );
            if !event.is_empty() && !stage_before.contains(&key) {
                announcements.insert((position.chunk, organism.species_id.clone(), event));
            }
            if stage != "fruiting" {
                continue;
            }
            let quality = (biome.soil + biome.moisture + growth.health) / 3.0;
            if quality < def.reproduction_need || biome.moisture < 0.06 {
                continue;
            }
            // Animal-pollinated plants set seed in proportion to how well their bloom was visited.
            let pollination = if def.pollination == "insect" || def.pollination == "bird" {
                0.3 + 0.7 * reproduction.pollinated
            } else {
                1.0
            };
            // seedProduction 120 is the reference rate; species scale their output from it.
            reproduction.reserve += 0.075 * def.seed_production / 120.0
                * if mast && def.category == "tree" {
                    3.0
                } else {
                    1.0
                }
                * quality
                * pollination
                * (0.5 + trait_value(&organism.extra, "reproduction_vigor"))
                * days;
            if reproduction.reserve >= 1.0 {
                reproduction.reserve -= 1.0;
                offspring.push((
                    position.chunk,
                    position.x,
                    position.y,
                    (organism.species_id.clone(), organism.id.clone()),
                    def.seed_maturity_ticks,
                    def.dispersal_range,
                    def.seed_dispersal == "water",
                    organism.extra.clone(),
                    reproduction.pollen.clone(),
                ));
            }
        }
        let coordinates: BTreeMap<_, _> = self
            .components
            .habitats
            .iter()
            .map(|(id, h)| ((h.x, h.y), *id))
            .collect();
        for (chunk, species, event) in announcements {
            self.emit(event, chunk, json!({ "speciesId": species }));
        }
        for (chunk, x, y, (mother, mother_id), maturity, dispersal, floats, extra, pollen) in
            offspring
        {
            let mut target = chunk;
            // Floating seed rides the current to where the water stops, and lodges there: a strandline.
            let drifted = floats && self.rng.sample() < FLOAT_SHARE && {
                target = *self.course(chunk).last().unwrap();
                target != chunk
            };
            // Fruit-eating birds carry seed out of the patch.
            let carried = dispersers
                .get(&(chunk, mother.clone()))
                .copied()
                .unwrap_or(0.0)
                .min(1.0);
            if !drifted && dispersal >= 1.0 && self.rng.sample() < 0.25 + 0.5 * carried {
                let offset = [(1, 0), (-1, 0), (0, 1), (0, -1)][(self.rng.sample() * 4.0) as usize];
                let h = &self.components.habitats[&chunk];
                target = coordinates
                    .get(&(h.x + offset.0, h.y + offset.1))
                    .copied()
                    .unwrap_or(chunk);
            }
            if self.components.habitats[&target].seeds.len() >= 128 {
                continue;
            }
            let (species, genetics) = self.seed_of(&mother, &mother_id, &extra, pollen.as_ref());
            self.count_seed(&mother_id);
            let mut seed_extra = BTreeMap::from([("genetics".to_owned(), genetics)]);
            if drifted {
                seed_extra.insert("drift".to_owned(), json!(true));
            }
            self.components
                .habitats
                .get_mut(&target)
                .unwrap()
                .seeds
                .push(Seed {
                    species_id: species.clone(),
                    x: (x + (self.rng.sample() - 0.5) * 0.4).clamp(0.0, 1.0),
                    y: (y + (self.rng.sample() - 0.5) * 0.4).clamp(0.0, 1.0),
                    viability: 0.85,
                    maturity_ticks: maturity.min(60),
                    extra: seed_extra,
                });
            self.emit(
                "species_reproduce",
                chunk,
                json!({"speciesId":species,"targetChunk":self.components.habitats[&target].id}),
            );
        }
    }

    pub(crate) fn germination_system(&mut self) {
        let days = self.days();
        let winter = self.season() == "winter";
        let spring_boost = if self.season() == "spring" { 2.0 } else { 1.0 }
            * if self.rare_effect("superbloom") {
                3.0
            } else {
                1.0
            };
        let mut population = BTreeMap::<Entity, usize>::new();
        let mut conspecifics = BTreeMap::<(Entity, String), usize>::new();
        for (entity, organism) in &self.components.organisms {
            let chunk = self.components.positions[entity].chunk;
            *population.entry(chunk).or_default() += 1;
            *conspecifics
                .entry((chunk, organism.species_id.clone()))
                .or_default() += 1;
        }
        let capacity = self.config.max_population_per_chunk as f64;
        let mut births = vec![];
        for (chunk, habitat) in &mut self.components.habitats {
            let biome = &self.components.biomes[chunk];
            let count = population.entry(*chunk).or_default();
            habitat.seeds.retain_mut(|seed| {
                seed.maturity_ticks = seed.maturity_ticks.saturating_sub(1);
                seed.viability *= 1.0 - 0.0008 * days;
                if seed.viability < 0.05 {
                    return false;
                }
                // A seed under water waits unless its kind roots in a flooded bed.
                let drowned = self.definitions.get(&seed.species_id).map_or(0.0, |def| {
                    biome.standing_water * (1.0 - def.flood_tolerance)
                });
                if seed.maturity_ticks > 0
                    || winter
                    || *count >= self.config.max_population_per_chunk
                    || biome.moisture < 0.08
                    || drowned > 0.3
                {
                    return true;
                }
                let density = *count as f64 / capacity;
                // Crowding by its own species limits a plant more than competition from others,
                // so no species can monopolise a patch.
                let own = conspecifics
                    .entry((*chunk, seed.species_id.clone()))
                    .or_default();
                let crowding = (1.0 - *own as f64 / capacity).max(0.0);
                if self.rng.sample()
                    < seed.viability * 0.14 * days * (1.0 - density) * crowding * spring_boost
                {
                    births.push((*chunk, seed.clone()));
                    *count += 1;
                    *own += 1;
                    return false;
                }
                true
            });
        }
        for (chunk, seed) in births {
            let id = self.spawn(chunk, &seed.species_id, seed.x, seed.y, 0.08);
            let extra = self.seed_record(seed.extra);
            self.components.organisms.get_mut(&id).unwrap().extra = extra;
            self.count_seedling(id);
            self.emit("species_spawn",chunk,json!({"speciesId":seed.species_id,"instanceId":self.components.organisms[&id].id,"source":"germination"}));
        }
    }

    /// Runners, rhizomes and bulbs: established, growing plants add a genetically identical shoot beside
    /// themselves, crowded out like seedlings.
    pub(crate) fn clonal_system(&mut self) {
        let days = self.days();
        let capacity = self.config.max_population_per_chunk as f64;
        let mut population = BTreeMap::<Entity, usize>::new();
        let mut conspecifics = BTreeMap::<(Entity, String), usize>::new();
        for (entity, organism) in &self.components.organisms {
            let chunk = self.components.positions[entity].chunk;
            *population.entry(chunk).or_default() += 1;
            *conspecifics
                .entry((chunk, organism.species_id.clone()))
                .or_default() += 1;
        }
        let mut shoots = vec![];
        for (entity, organism) in &self.components.organisms {
            let Some(def) = self.definitions.get(&organism.species_id) else {
                continue;
            };
            let growth = &self.components.growth[entity];
            if def.clonal_rate <= 0.0
                || self.components.reproduction[entity].stage == "dormant"
                || growth.health < 0.5
                || growth.age_days < def.maturity_days
            {
                continue;
            }
            let position = &self.components.positions[entity];
            let count = population.entry(position.chunk).or_default();
            let own = conspecifics
                .entry((position.chunk, organism.species_id.clone()))
                .or_default();
            let room =
                (1.0 - *count as f64 / capacity).max(0.0) * (1.0 - *own as f64 / capacity).max(0.0);
            if *count < self.config.max_population_per_chunk
                && self.rng.sample() < def.clonal_rate * days * room
            {
                *count += 1;
                *own += 1;
                let x = (position.x + (self.rng.sample() - 0.5) * 0.1).clamp(0.0, 1.0);
                let y = (position.y + (self.rng.sample() - 0.5) * 0.1).clamp(0.0, 1.0);
                shoots.push((
                    position.chunk,
                    organism.species_id.clone(),
                    x,
                    y,
                    organism.extra.clone(),
                ));
            }
        }
        for (chunk, species, x, y, extra) in shoots {
            let id = self.spawn(chunk, &species, x, y, 0.08);
            // A clone carries its parent's genes unchanged.
            self.components.organisms.get_mut(&id).unwrap().extra = extra;
            self.emit(
                "species_spawn",
                chunk,
                json!({"speciesId":species,"instanceId":self.components.organisms[&id].id,"source":"clonal"}),
            );
        }
    }
}

/// Phenology stage this tick. Catalogue species flower and fruit in their listed seasons (a season listed for
/// both flowers first, then fruits); others use `reproduction_seasons` for a flower-then-fruit cycle.
fn phenology_stage(
    def: &SpeciesDefinition,
    season: &str,
    season_progress: f64,
    mature: bool,
) -> &'static str {
    let listed = |seasons: &[String]| seasons.iter().any(|s| s == season);
    let (flowers, fruits) = match &def.ecology {
        Some(e) if !e.flowering_seasons.is_empty() || !e.fruiting_seasons.is_empty() => {
            (listed(&e.flowering_seasons), listed(&e.fruiting_seasons))
        }
        _ => {
            let active = (def.reproduction_seasons.is_empty() && season != "winter")
                || listed(&def.reproduction_seasons);
            (active, active)
        }
    };
    if !(flowers || fruits) {
        let dormant = season == "winter"
            || def
                .ecology
                .as_ref()
                .is_some_and(|e| listed(&e.dormant_seasons));
        return if dormant { "dormant" } else { "vegetative" };
    }
    if !mature {
        "vegetative"
    } else if flowers && (!fruits || season_progress < 0.4) {
        "flowering"
    } else {
        "fruiting"
    }
}
