//! What can be wrong with a wave before it starts. All errors come at once: the desk repairs the file in one go.

use super::INTEGRATOR;
use super::parse::{LaneEntry, WaveFile};
use crate::config::{Config, Size};
use crate::names::{inside, is_plain_name};
use crate::out;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// A lane that is off is checked as well, so that it can be taken in again; only what it would do beside the others is not.
pub fn check(wave: &WaveFile, size: Size, config: &Config) -> Vec<String> {
    let mut errors = Vec::new();
    errors.extend(wave_name(&wave.wave).err());
    if wave.goal.trim().is_empty() {
        errors.push("the goal is empty".into());
    }
    if wave.lanes.is_empty() {
        errors.push("the wave has no lane".into());
    }
    let going = wave.going().count();
    if going == 0 && !wave.lanes.is_empty() {
        errors.push("every lane of this wave is off: take one in again".into());
    }
    if size == Size::Small && going > 1 {
        errors.push(format!(
            "size small has exactly one lane, this wave has {going}: take size lean or full"
        ));
    }
    let mut ids = BTreeSet::new();
    for lane in &wave.lanes {
        errors.extend(lane_id(&lane.id).err());
        if lane.id == INTEGRATOR {
            errors.push(format!(
                "the lane id {INTEGRATOR} is the integrator's: take another"
            ));
        }
        if !ids.insert(&lane.id) {
            errors.push(format!("the lane id {} is there twice", lane.id));
        }
        errors.extend(fields(lane, config));
    }
    errors.extend(order(&wave.lanes));
    errors.extend(overlaps(&wave.lanes));
    errors
}

/// The name of a wave: part of branch names and folders.
pub fn wave_name(name: &str) -> Result<(), String> {
    if name.starts_with('-') || !is_plain_name(name) {
        return Err(format!(
            "the wave name {name:?}: want lower-case letters, digits and dashes, like 001-parser"
        ));
    }
    Ok(())
}

pub fn lane_id(id: &str) -> Result<(), String> {
    let plain = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit();
    if !(2..=4).contains(&id.len())
        || !id.starts_with(|c: char| c.is_ascii_uppercase())
        || !id.bytes().all(plain)
    {
        return Err(format!(
            "the lane id {id:?}: want 2 to 4 capitals or digits, a capital first, like PA"
        ));
    }
    Ok(())
}

fn fields(lane: &LaneEntry, config: &Config) -> Vec<String> {
    let id = &lane.id;
    let mut errors = Vec::new();
    if lane.title.trim().is_empty() {
        errors.push(format!("lane {id} has no title"));
    }
    if lane.text.trim().is_empty() {
        errors.push(format!(
            "lane {id} has no text: its agents would not know what to do"
        ));
    }
    if lane.areas.is_empty() {
        errors.push(format!("lane {id} works in no area"));
    }
    for area in &lane.areas {
        if !config.areas.contains_key(area) {
            errors.push(format!(
                "lane {id} works in the area {area:?}, which wave-factory.toml does not have (it has: {})",
                out::known(config.areas.keys().map(String::as_str))
            ));
        }
    }
    if lane.owned.is_empty() {
        errors.push(format!(
            "lane {id} owns no path: its agents could change nothing"
        ));
    }
    for path in lane.owned.iter().chain(&lane.shared) {
        errors.extend(inside(path).err().map(|e| format!("lane {id}: {e}")));
    }
    errors
}

/// `after` names another lane, and nobody waits in a circle.
fn order(lanes: &[LaneEntry]) -> Vec<String> {
    let find = |id: &str| lanes.iter().find(|l| l.id == id);
    let mut errors = Vec::new();
    let mut in_circle: BTreeSet<&str> = BTreeSet::new();
    for lane in lanes {
        let Some(after) = &lane.after else { continue };
        if *after == lane.id {
            errors.push(format!("lane {} comes after itself", lane.id));
            continue;
        }
        let Some(before) = find(after) else {
            errors.push(format!(
                "lane {} comes after {after:?}, which is no lane of this wave",
                lane.id
            ));
            continue;
        };
        if before.off && !lane.off {
            errors.push(format!(
                "lane {} comes after {after}, which is off: take both out, or both in",
                lane.id
            ));
        }
        let mut chain = vec![lane.id.as_str()];
        let mut next = lane.after.as_deref();
        while let Some(id) = next {
            if id == lane.id {
                if !in_circle.contains(id) {
                    in_circle.extend(&chain);
                    chain.push(id);
                    errors.push(format!(
                        "the lanes wait for each other in a circle: {}",
                        chain.join(" after ")
                    ));
                }
                break;
            }
            // Somebody else's circle: reported at a lane that is part of it.
            if chain.contains(&id) {
                break;
            }
            chain.push(id);
            next = find(id).and_then(|l| l.after.as_deref());
        }
    }
    errors
}

/// Two lanes that own the same file would overwrite each other. Compared by path components, so that `crates/co`
/// does not own `crates/core`.
fn overlaps(lanes: &[LaneEntry]) -> Vec<String> {
    let plain = |paths: &[String]| -> Vec<PathBuf> {
        paths.iter().filter_map(|p| inside(p).ok()).collect()
    };
    let mut errors = Vec::new();
    for (i, one) in lanes.iter().enumerate() {
        for two in &lanes[i + 1..] {
            if one.off || two.off {
                continue;
            }
            let (shared_one, shared_two) = (plain(&one.shared), plain(&two.shared));
            for a in plain(&one.owned) {
                for b in plain(&two.owned) {
                    let narrow = match (a.starts_with(&b), b.starts_with(&a)) {
                        (true, _) => &a,
                        (_, true) => &b,
                        _ => continue,
                    };
                    let lists = |shared: &[PathBuf]| shared.iter().any(|s| narrow.starts_with(s));
                    if !lists(&shared_one) || !lists(&shared_two) {
                        errors.push(format!(
                            "the lanes {} and {} both own {}: give it to one of them, or list it in `shared` of both",
                            one.id,
                            two.id,
                            narrow.display()
                        ));
                    }
                }
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(id: &str, owned: &[&str], after: Option<&str>) -> LaneEntry {
        LaneEntry {
            id: id.into(),
            title: "A title".into(),
            areas: vec!["core".into()],
            owned: owned.iter().map(|p| p.to_string()).collect(),
            text: "The task".into(),
            after: after.map(Into::into),
            shared: Vec::new(),
            spec: Vec::new(),
            off: false,
        }
    }

    #[test]
    fn paths_overlap_by_component() {
        let clash =
            |a: &str, b: &str| overlaps(&[lane("PA", &[a], None), lane("PB", &[b], None)]).len();
        assert_eq!(clash("crates/co", "crates/core/"), 0);
        assert_eq!(clash("crates/core/", "./crates/core/src/lib.rs"), 1);
        assert_eq!(clash("crates/core/src", "crates/core"), 1);
        assert_eq!(clash("src/a.rs", "src/b.rs"), 0);
    }

    #[test]
    fn a_shared_path_must_be_in_both_lists() {
        let mut lanes = [
            lane("PA", &["src/"], None),
            lane("PB", &["src/lib.rs"], None),
        ];
        lanes[0].shared = vec!["src/lib.rs".into()];
        assert_eq!(overlaps(&lanes).len(), 1);
        lanes[1].shared = vec!["./src/lib.rs".into()];
        assert!(overlaps(&lanes).is_empty());
        // The whole folder stays with its owner: only the file is shared.
        lanes[1].owned.push("src/main.rs".into());
        assert!(overlaps(&lanes)[0].contains("src/main.rs"));
    }

    #[test]
    fn a_circle_is_named_once() {
        let lanes = [
            lane("PA", &["a"], Some("PC")),
            lane("PB", &["b"], Some("PA")),
            lane("PC", &["c"], Some("PB")),
        ];
        assert_eq!(
            order(&lanes),
            ["the lanes wait for each other in a circle: PA after PC after PB after PA"]
        );
        let tail = [
            lane("PA", &["a"], Some("PB")),
            lane("PB", &["b"], Some("PC")),
            lane("PC", &["c"], Some("PB")),
        ];
        assert_eq!(
            order(&tail),
            ["the lanes wait for each other in a circle: PB after PC after PB"]
        );
        assert!(order(&[lane("PA", &["a"], None), lane("PB", &["b"], Some("PA"))]).is_empty());
    }

    #[test]
    fn names_and_ids_have_a_form() {
        for good in ["001-parser", "a"] {
            assert!(wave_name(good).is_ok());
        }
        for bad in ["", "-x", "Parser", "a/b", "a b", ".."] {
            assert!(wave_name(bad).is_err(), "{bad}");
        }
        assert!(lane_id("PA").is_ok() && lane_id("P123").is_ok());
        for bad in ["P", "PARSE", "1P", "pa", "P-A", ""] {
            assert!(lane_id(bad).is_err(), "{bad}");
        }
    }
}
