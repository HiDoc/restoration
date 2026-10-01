mod common;

use common::*;
use ecosim_core::world::World;
use serde_json::json;

#[test]
fn only_flowering_plants_of_one_genus_cross() {
    let (mut patch, hex) = bluebell_patch(5);
    assert!(
        cross(&mut patch, &hex, "native", "spanish").is_err(),
        "not yet in flower"
    );
    patch.step(10).unwrap();
    assert!(
        cross(&mut patch, &hex, "native", "clover").is_err(),
        "different genera"
    );
    cross(&mut patch, &hex, "native", "spanish").unwrap();
    assert_eq!(pollinated(&patch), ["native"]);
    assert!(
        cross(&mut patch, &hex, "spanish", "spanish").is_ok(),
        "two plants of one species cross too"
    );
    assert!(patch.events.iter().any(|e| e.kind == "cross_pollinated"));
}

#[test]
fn a_hand_pollinated_bloom_sets_seed_of_a_blended_hybrid() {
    let (mut patch, hex) = bluebell_patch(5);
    patch.step(10).unwrap();
    cross(&mut patch, &hex, "native", "spanish").unwrap();
    let mut replay: World = serde_json::from_str(&serde_json::to_string(&patch).unwrap()).unwrap();
    patch.step(110).unwrap();
    replay.step(110).unwrap();
    assert_eq!(
        state(&patch),
        state(&replay),
        "pollen and crossing survive save/load deterministically"
    );

    let hybrid = &patch.definitions["hybrid_native__spanish"];
    assert_eq!(hybrid.hybrid_of, ["native", "spanish"]);
    assert_eq!(hybrid.genus, "Hyacinthoides");
    assert!(
        (hybrid.max_biomass - 0.6).abs() < 1e-9,
        "traits sit between the parents"
    );
    let hybrid_seed = patch
        .events
        .iter()
        .filter(|e| {
            e.kind == "species_reproduce" && e.data["speciesId"] == "hybrid_native__spanish"
        })
        .count();
    assert!(hybrid_seed > 0, "the pollinated plant drops hybrid seed");
    assert!(pollinated(&patch).len() <= 1);
}

#[test]
fn a_backcross_stays_in_the_hybrid_taxon() {
    let (mut patch, hex) = bluebell_patch(9);
    patch.step(10).unwrap();
    cross(&mut patch, &hex, "native", "spanish").unwrap();
    patch.step(110).unwrap();
    let chunk = *patch.components.habitats.keys().next().unwrap();
    for _ in 0..2 {
        patch.spawn(chunk, "hybrid_native__spanish", 0.5, 0.5, 1.0);
    }
    patch.step(270).unwrap(); // the next spring
    cross(&mut patch, &hex, "hybrid_native__spanish", "native").unwrap();
    patch.events.clear();
    patch.step(100).unwrap();
    assert_eq!(patch.definitions.len(), 4, "no new taxon");
    assert!(patch
        .events
        .iter()
        .any(|e| e.kind == "species_reproduce" && e.data["speciesId"] == "hybrid_native__spanish"));
}

#[test]
fn insects_can_cross_congeners_on_their_own() {
    let (mut patch, hex_id) = bluebell_patch(5);
    patch.step(10).unwrap();
    assert!(
        patch.trigger_rare_event("spontaneous_hybrid").is_err(),
        "no insects yet"
    );
    let chunk = *patch.components.habitats.keys().next().unwrap();
    patch
        .set_fauna_definitions(vec![animal("bee", "native", &[], false)])
        .unwrap();
    patch
        .components
        .fauna
        .insert(chunk, [("bee".to_owned(), 5.0)].into());
    patch.trigger_rare_event("spontaneous_hybrid").unwrap();
    assert_eq!(pollinated(&patch).len(), 1);
    assert_eq!(patch.events.last().unwrap().chunk_id, hex_id);
}

#[test]
fn a_crossed_seedling_is_tagged_as_a_hybrid() {
    let (mut patch, hex) = bluebell_patch(5);
    patch.step(10).unwrap();
    cross(&mut patch, &hex, "native", "spanish").unwrap();
    patch.step(110).unwrap();
    assert!(patch
        .tags
        .values()
        .any(|t| t.reason == "hybrid" && t.species_id == "hybrid_native__spanish"));
}

#[test]
fn the_notebook_keeps_a_cross_its_prediction_and_its_seedlings() {
    let (mut patch, hex) = bluebell_patch(5);
    patch.step(10).unwrap();
    cross_with(
        &mut patch,
        &hex,
        "native",
        "native",
        json!({"drought_tolerance": "between", "cold_resistance": "sideways", "made_up": "lower"}),
    )
    .unwrap();
    let cross = patch.crosses[0].clone();
    assert_eq!(cross.mother_species, "native");
    assert_eq!(
        cross.prediction,
        [("drought_tolerance".to_owned(), "between".to_owned())].into(),
        "only real traits and the three answers are kept"
    );
    assert_eq!(
        cross.parents[0].len(),
        5,
        "the parents' traits as they were"
    );

    patch.step(360).unwrap();
    let seedlings = &patch.crosses[0].seedlings;
    assert!(!seedlings.is_empty(), "the crossed seed came up");
    for seedling in seedlings {
        let plant = patch
            .components
            .organisms
            .values()
            .find(|o| o.id == seedling.id);
        if let Some(plant) = plant {
            assert_eq!(
                plant.species_id, "native",
                "a cross within a species is no hybrid"
            );
            assert_eq!(plant.extra["genetics"]["father"], cross.father.as_str());
        }
        assert_eq!(patch.tags[&seedling.id].reason, "crossed");
    }
}

#[test]
fn a_crossed_seed_collected_and_sown_joins_its_cross() {
    let (mut patch, hex) = bluebell_patch(5);
    patch.step(10).unwrap();
    cross(&mut patch, &hex, "native", "native").unwrap();
    let mother = patch.crosses[0].mother.clone();
    let collect = json!({"type":"collect","chunkId":hex,"data":{"instanceIds":[mother]}});
    let mut collected = false;
    for _ in 0..200 {
        patch.step(1).unwrap();
        if patch.submit(command(collect.clone())).is_ok() {
            collected = true;
            break;
        }
    }
    assert!(collected, "the crossed mother ripened");
    // One seed per mother, taken at first ripeness: make it come up, since what is tested is the bookkeeping.
    patch.inventory[0].viability = 1.0;
    let sow = json!({"type":"plant","chunkId":hex,"data":{"speciesId":"native"}});
    patch.submit(command(sow)).unwrap();
    let seedling = patch.crosses[0]
        .seedlings
        .last()
        .expect("the sown seed joined the notebook");
    assert_eq!(patch.tags[&seedling.id].reason, "crossed");
}
