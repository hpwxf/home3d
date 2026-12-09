//! The user's storeys aligned with those below (journal/D-009, R13, R-new-squaring): the walls each storey has
//! within reach of the one below lined up on it, the others nearly square squared (none falling back to lining up
//! only), one edit per storey, nothing left to align afterwards, the farthest move the project's own (no rule bounds
//! it: a squared wall's ends turn with its length, its neighbours carried along). Skips without `projects/`; its
//! counts live in `projects/expectations.toml`, under `[squaring]`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_core::align::{WallAligned, squared_with_below, wall_with_below, with_below};
use h3d_core::edit::{Edit, History};
use h3d_lh3d::{Lh3dFile, import};

#[derive(Debug, serde::Deserialize)]
struct Counts {
    /// The walls each storey above the lowest lines up or squares, upwards, the storeys below aligned first.
    walls_moved: Vec<usize>,
    /// Then, of each storey's walls, those that line up when chosen one by one, from farther.
    walls_chosen: Vec<usize>,
    /// The farthest a wall's end moves on each storey, millimetres, to a tenth.
    farthest_moved_mm: Vec<f64>,
}

#[derive(Debug, serde::Deserialize)]
struct Expectations {
    squaring: Counts,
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
    let mut farthest_mm = Vec::new();
    for index in 1..project.storeys.len() {
        let before = project.storeys[index].level.clone();
        let mut copy = before.clone();
        let aligned = squared_with_below(&mut copy, &project.storeys[index - 1].level);
        assert!(
            aligned.squared,
            "storey {index} squared, not fallen back to lining up"
        );
        moved.push(aligned.moved);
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
        // The walls turned, squared or lined up on a wall below at an angle, and the largest turn.
        let turns: Vec<f64> = before
            .walls
            .iter()
            .zip(&after.walls)
            .map(|(a, b)| {
                a.direction()
                    .perp_dot(b.direction())
                    .abs()
                    .asin()
                    .to_degrees()
            })
            .filter(|&turn| turn > 1e-6)
            .collect();
        eprintln!(
            "storey {index}: {} walls aligned, the farthest end moved {:.1} mm; {} walls turned, by {:.2}° at most",
            moved[index - 1],
            farthest * 1000.0,
            turns.len(),
            turns.iter().copied().fold(0.0, f64::max)
        );
        farthest_mm.push((farthest * 10_000.0).round() / 10.0);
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
    assert_eq!(moved, expected.squaring.walls_moved);
    assert_eq!(chosen, expected.squaring.walls_chosen);
    assert_eq!(farthest_mm, expected.squaring.farthest_moved_mm);
    while history.undo(&mut project).is_some() {}
    assert_eq!(project, imported.bundle.project);
}
