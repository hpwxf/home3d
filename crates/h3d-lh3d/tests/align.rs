//! The user's storeys aligned with those below (journal/D-009, R-new-plumb): the walls each storey has within reach
//! of the one below lined up on it, one edit per storey, nothing left to align afterwards, nothing moved farther than
//! the reach twice over (a wall carried by two neighbours). Skips without `projects/`; its counts live in
//! `projects/expectations.toml`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_core::align::{REACH, WallAligned, wall_with_below, with_below};
use h3d_core::edit::{Edit, History};
use h3d_lh3d::{Lh3dFile, import};

#[derive(Debug, serde::Deserialize)]
struct Counts {
    /// The walls each storey above the lowest lines up, upwards, the storeys below aligned first.
    walls_moved: Vec<usize>,
    /// Then, of each storey's walls, those that line up when chosen one by one, from farther.
    walls_chosen: Vec<usize>,
}

#[derive(Debug, serde::Deserialize)]
struct Expectations {
    align: Counts,
}

#[test]
fn the_user_s_storeys_line_up_on_those_below() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no .lhzd in projects/");
        return;
    };
    let Ok(text) = std::fs::read_to_string(path.with_file_name("expectations.toml")) else {
        eprintln!("skipped: no projects/expectations.toml");
        return;
    };
    let imported = import(&Lh3dFile::read(&std::fs::read(&path).unwrap()).unwrap()).unwrap();
    let mut project = imported.bundle.project.clone();
    let mut history = History::default();
    let mut moved = Vec::new();
    let mut chosen = Vec::new();
    for index in 1..project.storeys.len() {
        let before = project.storeys[index].level.clone();
        let mut copy = before.clone();
        moved.push(with_below(&mut copy, &project.storeys[index - 1].level));
        let storey = project.storeys[index].id;
        history
            .apply(&mut project, &Edit::AlignWithBelow { storey })
            .unwrap();
        let after = &project.storeys[index].level;
        assert_eq!(*after, copy, "the edit is the alignment");
        let farthest = before
            .walls
            .iter()
            .zip(&after.walls)
            .flat_map(|(a, b)| [a.start.distance(b.start), a.end.distance(b.end)])
            .fold(0.0, f64::max);
        eprintln!(
            "storey {index}: {} walls aligned, the farthest end moved {:.1} mm",
            moved[index - 1],
            farthest * 1000.0
        );
        assert!(farthest <= 2.0 * REACH + 1e-9);
        let mut again = after.clone();
        assert_eq!(with_below(&mut again, &project.storeys[index - 1].level), 0);
        // One wall at a time, from farther: each a copy of the storey aligned.
        let below = &project.storeys[index - 1].level;
        chosen.push(
            after
                .walls
                .iter()
                .filter(|wall| {
                    let mut copy = after.clone();
                    matches!(
                        wall_with_below(&mut copy, below, wall.id),
                        WallAligned::Moved(n) if n > 0
                    )
                })
                .count(),
        );
    }
    let expected: Expectations = toml::from_str(&text).unwrap();
    eprintln!("walls chosen that line up: {chosen:?}");
    assert_eq!(moved, expected.align.walls_moved);
    assert_eq!(chosen, expected.align.walls_chosen);
    while history.undo(&mut project).is_some() {}
    assert_eq!(project, imported.bundle.project);
}
