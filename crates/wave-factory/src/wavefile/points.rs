//! The points of factory/SPEC.md that the lanes of a wave build.

use super::WaveFile;
use super::args::PointArgs;
use crate::notes::{Spec, number};
use crate::shapes::SPEC;
use std::fmt::{self, Display};

/// A point that a lane would build although the owner has not decided it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undecided {
    pub id: String,
    pub text: String,
    /// The lanes that would build it.
    pub lanes: Vec<String>,
}

impl Display for Undecided {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (word, verb) = match self.lanes.len() {
            1 => ("lane", "builds"),
            _ => ("the lanes", "build"),
        };
        // One error is one line.
        let text: Vec<&str> = self.text.split_whitespace().collect();
        write!(
            f,
            "{word} {} {verb} {}, which is open: {:?}. The owner decides it, in the chat or in the viewer",
            self.lanes.join(" and "),
            self.id,
            text.join(" ")
        )
    }
}

#[derive(Debug, Default)]
pub struct Found {
    pub open: Vec<Undecided>,
    pub problems: Vec<String>,
    /// One entry for each lane of the file.
    pub of_lanes: Vec<Vec<PointArgs>>,
}

/// `spec` is None when the project has no such file.
pub fn find(wave: &WaveFile, spec: Option<&Spec>) -> Found {
    let mut found = Found::default();
    for lane in &wave.lanes {
        let id = &lane.id;
        let mut points = Vec::new();
        for (i, name) in lane.spec.iter().enumerate() {
            let Some(number) = number(name) else {
                found.problems.push(format!(
                    "lane {id} builds the point {name:?}: want S and a number, like S7"
                ));
                continue;
            };
            if lane.spec[..i].contains(name) {
                found
                    .problems
                    .push(format!("lane {id} names the point {name} twice"));
                continue;
            }
            let Some(spec) = spec else {
                found
                    .problems
                    .push(format!("lane {id} builds {name}, but there is no {SPEC}"));
                continue;
            };
            let Some(point) = spec.points.iter().find(|p| p.number == number) else {
                // The check of the form names one that is there in another form.
                if !spec.unread.contains(&number) {
                    let why = match spec.gone.contains(&number) {
                        true => format!("was taken out of {SPEC}"),
                        false => format!("{SPEC} does not have"),
                    };
                    let problem = format!("lane {id} builds {name}, which {why}");
                    found.problems.push(problem);
                }
                continue;
            };
            if !point.fixed && !lane.off {
                match found.open.iter_mut().find(|open| open.id == *name) {
                    Some(open) => open.lanes.push(id.clone()),
                    None => found.open.push(Undecided {
                        id: name.clone(),
                        text: point.text.clone(),
                        lanes: vec![id.clone()],
                    }),
                }
            }
            points.push(PointArgs {
                id: name.clone(),
                text: point.whole(),
            });
        }
        found.of_lanes.push(points);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes;

    /// The viewer shows the open points by themselves, each once, with the lanes that wait for it.
    #[test]
    fn an_open_point_is_told_apart_from_what_is_wrong() {
        let spec = notes::spec(
            "Gone: S8\n\n## A\n- S1 [open] Größe?\n  Now?\n- S2 [fixed, built] Two.\n- S3 [odd] Three.\n",
        );
        let lane = |id: &str, off: bool, spec: &str| {
            format!(
                r#"{{"id":"{id}","title":"t","areas":[],"owned":[],"text":"x","off":{off},"spec":{spec}}}"#
            )
        };
        let lanes = [
            lane("PA", false, r#"["S1","S2"]"#),
            lane("PB", false, r#"["S1"]"#),
            lane("PC", true, r#"["S1","S9","S8"]"#),
            lane("PD", false, r#"["S3","s2","S2","S2"]"#),
        ];
        let text = format!(
            r#"{{"wave":"a","goal":"g","base":"main","lanes":[{}]}}"#,
            lanes.join(",")
        );
        let found = find(&WaveFile::parse(&text).unwrap(), Some(&spec));
        let [open] = &found.open[..] else {
            panic!("{found:?}");
        };
        assert_eq!(
            (open.id.as_str(), open.lanes.as_slice()),
            ("S1", &["PA".to_string(), "PB".into()][..])
        );
        assert_eq!(
            open.to_string(),
            "the lanes PA and PB build S1, which is open: \"Größe? Now?\". The owner decides it, in the chat or in the viewer"
        );
        // Of S3 the check of the form tells; it is not unknown.
        assert_eq!(
            found.problems,
            [
                "lane PC builds S9, which factory/SPEC.md does not have",
                "lane PC builds S8, which was taken out of factory/SPEC.md",
                "lane PD builds the point \"s2\": want S and a number, like S7",
                "lane PD names the point S2 twice",
            ]
        );
        let ids: Vec<usize> = found.of_lanes.iter().map(Vec::len).collect();
        assert_eq!(ids, [2, 1, 1, 1]);
    }
}
