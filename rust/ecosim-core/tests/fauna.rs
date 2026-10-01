mod common;

use common::*;
use ecosim_core::world::World;

#[test]
fn bees_come_only_to_flowers_they_feed_on() {
    let bloom = || clover(&["spring", "summer"], &["summer"]);
    let mut fed = with_fauna(11, bloom(), vec![animal("bee", "clover", &[], false)]);
    let mut replay = fed.clone();
    let mut hungry = with_fauna(11, bloom(), vec![animal("bee", "hawthorn", &[], false)]);
    assert!(peak_abundance(&mut fed, "bee", 180) >= 1.0);
    assert!(fed.events.iter().any(|e| e.kind == "first_sighting"));
    assert!(fed.events.iter().any(|e| e.kind == "interaction_observed"));
    assert_eq!(peak_abundance(&mut hungry, "bee", 180), 0.0);
    replay.step(180).unwrap();
    assert_eq!(state(&fed), state(&replay));
}

#[test]
fn butterflies_settle_only_where_their_larval_host_grows() {
    let bloom = || clover(&["spring", "summer"], &["summer"]);
    let mut without_host = with_fauna(
        12,
        bloom(),
        vec![animal("blue", "clover", &["vetch"], true)],
    );
    let mut with_host = with_fauna(
        12,
        bloom(),
        vec![animal("blue", "clover", &["clover"], true)],
    );
    let lonely = peak_abundance(&mut without_host, "blue", 180);
    let settled = peak_abundance(&mut with_host, "blue", 180);
    assert!(lonely < 1.0, "{lonely}");
    assert!(settled >= 1.0, "{settled}");
}

#[test]
fn bees_visiting_spring_blooms_raise_the_autumn_seed_crop() {
    // Flowers in spring, fruits in autumn: seed set depends on visits months earlier.
    let orchard = || clover(&["spring"], &["autumn"]);
    let mut visited = with_fauna(13, orchard(), vec![animal("bee", "clover", &[], false)]);
    let mut unvisited = with_fauna(13, orchard(), vec![]);
    visited.step(270).unwrap();
    unvisited.step(270).unwrap();
    let seeds = |w: &World| {
        w.events
            .iter()
            .filter(|e| e.kind == "species_reproduce")
            .count()
    };
    assert!(
        seeds(&visited) > seeds(&unvisited),
        "{} vs {}",
        seeds(&visited),
        seeds(&unvisited)
    );
}

#[test]
fn animals_feed_on_hybrids_as_on_their_parents() {
    let (mut patch, hex) = bluebell_patch(5);
    let bee = || vec![animal("bee", "native", &["spanish"], false)];
    patch.set_fauna_definitions(bee()).unwrap();
    patch.step(10).unwrap();
    cross(&mut patch, &hex, "native", "spanish").unwrap();
    patch.step(110).unwrap();
    let links = |w: &World| {
        let bee = &w.fauna_definitions["bee"];
        (
            bee.forage
                .iter()
                .any(|l| l.plant == "hybrid_native__spanish"),
            bee.hosts.iter().any(|h| h == "hybrid_native__spanish"),
        )
    };
    assert_eq!(links(&patch), (true, true));
    // The host resends its catalogue definitions; hybrids keep their links.
    patch.set_fauna_definitions(bee()).unwrap();
    assert_eq!(links(&patch), (true, true));
}

#[test]
fn a_cut_off_patch_is_found_only_by_animals_that_can_cross_the_gap() {
    let island = [(2, 2)];
    let butterfly = || ranging(animal("blue", "clover", &["clover"], true), 1);
    let bee = || ranging(animal("bee", "clover", &[], false), 3);
    assert_eq!(
        peak_abundance(
            &mut clover_islands(3, &island, vec![butterfly()]),
            "blue",
            180
        ),
        0.0
    );
    assert!(peak_abundance(&mut clover_islands(3, &island, vec![bee()]), "bee", 180) >= 1.0);

    // A corridor of clover out to the edge lets the butterfly in.
    let corridor = [(0, 2), (1, 2), (2, 2)];
    assert!(
        peak_abundance(
            &mut clover_islands(3, &corridor, vec![butterfly()]),
            "blue",
            180
        ) >= 1.0
    );
}

#[test]
fn a_planted_hex_that_joins_two_patches_is_reported_as_a_corridor() {
    let mut split = clover_islands(3, &[(0, 2), (1, 2), (3, 2), (4, 2)], vec![]);
    split.step(1).unwrap();
    assert!(!split.events.iter().any(|e| e.kind == "corridor_formed"));
    let gap = *split
        .components
        .habitats
        .iter()
        .find(|(_, h)| (h.x, h.y) == (2, 2))
        .unwrap()
        .0;
    split.spawn(gap, "clover", 0.5, 0.5, 1.0);
    split.step(1).unwrap();
    let corridor: Vec<_> = split
        .events
        .iter()
        .filter(|e| e.kind == "corridor_formed")
        .collect();
    assert_eq!(corridor.len(), 1);
    assert_eq!(corridor[0].chunk_id, "chunk_2_2");
    assert_eq!(corridor[0].data["patches"], 2);
}
