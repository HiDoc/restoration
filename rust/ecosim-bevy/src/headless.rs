use ecosim_restoration::{Session, Tool};

pub fn headless_smoke() -> Result<(), String> {
    let mut session = Session::new()?;
    let initial_tiles = session.snapshot();
    if initial_tiles.len() != 61 {
        return Err(format!(
            "Expected a 61-hex sandbox, received {} tiles",
            initial_tiles.len()
        ));
    }
    let center_id = initial_tiles
        .iter()
        .find(|tile| tile.q == 0 && tile.r == 0)
        .or_else(|| initial_tiles.first())
        .map(|tile| tile.id.clone())
        .ok_or("Restoration sandbox contains no tiles")?;
    for tool in Tool::ALL {
        session.apply_intervention(&center_id, tool)?;
    }
    session.advance(10)?;
    let save = session.save()?;
    let restored = Session::load(&save)?;
    if restored.tick() != session.tick() {
        return Err(format!(
            "Save round trip changed tick from {} to {}",
            session.tick(),
            restored.tick()
        ));
    }
    if restored.save()? != save {
        return Err("Save round trip changed the full serialized state".to_owned());
    }
    session.advance(5)?;
    let mut continued = restored;
    continued.advance(5)?;
    if continued.save()? != session.save()? {
        return Err("Restored simulation diverged after continued ticks".to_owned());
    }

    let metrics = continued.metrics();
    if metrics != session.metrics() {
        return Err("Save round trip changed the ecological metrics".to_owned());
    }
    if !metrics.mean_vitality.is_finite()
        || !metrics.mean_pollution.is_finite()
        || !metrics.sim_day.is_finite()
    {
        return Err("Simulation returned a non-finite metric".to_owned());
    }
    println!(
        "Headless restoration smoke passed at tick {}",
        continued.tick()
    );
    println!("Metrics: {metrics:?}");
    Ok(())
}
