//! Slam, implemented from slam.req.md.

pub struct Rejected;

fn check(force: f32, mass: f32) -> Result<(), Rejected> {
    if (0.0..=100.0).contains(&force) && (0.5..=50.0).contains(&mass) {
        Ok(())
    } else {
        Err(Rejected)
    }
}

fn check_tiles(tiles: i64) -> Result<(), Rejected> {
    if (0..=200).contains(&tiles) { Ok(()) } else { Err(Rejected) }
}

pub fn slam_distance(force: f32, mass: f32) -> Result<i64, Rejected> {
    check(force, mass)?;
    Ok((force / mass).floor() as i64)
}

pub fn tiles_travelled(force: f32, mass: f32, gap: i64) -> Result<i64, Rejected> {
    check_tiles(gap)?;
    Ok(slam_distance(force, mass)?.min(gap))
}

pub fn impact_damage(force: f32, mass: f32, gap: i64) -> Result<i64, Rejected> {
    check_tiles(gap)?;
    if slam_distance(force, mass)? <= gap {
        return Ok(0);
    }
    let unspent = force - gap as f32 * mass;
    Ok((unspent / 4.0).floor() as i64)
}

pub fn combat_log(attacker: &str, tiles: i64) -> Result<String, Rejected> {
    check_tiles(tiles)?;
    // chars(), not len(): a Name is measured in characters, and len() counts bytes.
    if !(1..=20).contains(&attacker.chars().count()) {
        return Err(Rejected);
    }
    let unit = if tiles == 1 { "tile" } else { "tiles" };
    Ok(format!("{attacker} slams the target back {tiles} {unit}"))
}
