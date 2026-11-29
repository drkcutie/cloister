//! The shared celebration scenarios in `fixtures/celebrations` (fixtures/README.md), run
//! against the app model's [`Celebrations`], as the Kotlin core runs them: which celebration is
//! owed on each Device at each step, and its copy.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use cloister_app_model::{Celebration, CelebrationKind, Celebrations, Moment, Motion};
use cloister_sync::Garden;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    #[allow(dead_code)]
    description: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    #[serde(default = "this_device")]
    device: String,
    #[serde(default)]
    reopen: bool,
    #[serde(default)]
    moment: FixtureMoment,
    // The shared fixtures still spell this step key the old way: Android's
    // CelebrationFixturesTest reads it too, and its switch-over renames both.
    #[serde(rename = "garden")]
    garden: Option<Value>,
    owed: Option<Owed>,
    #[serde(default = "yes")]
    play: bool,
}

fn this_device() -> String {
    "this".into()
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FixtureMoment {
    #[serde(default)]
    block_running: bool,
    #[serde(default)]
    rating_pending: bool,
    ritual_completed: Option<NaiveDate>,
    weekly_review: Option<NaiveDate>,
    #[serde(default)]
    reduce_motion: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Owed {
    kind: String,
    pieces: Vec<String>,
    /// Checked when present (null included).
    #[serde(default, deserialize_with = "present")]
    day: Option<Option<NaiveDate>>,
    motion: Option<String>,
    headline: Option<String>,
    words: Option<String>,
    announcement: Option<String>,
}

fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<NaiveDate>>, D::Error> {
    Option::<NaiveDate>::deserialize(d).map(Some)
}

fn kind_name(kind: CelebrationKind) -> &'static str {
    match kind {
        CelebrationKind::DeepSessionEnded => "deep_session_ended",
        CelebrationKind::ShutdownComplete => "shutdown_complete",
        CelebrationKind::WeeklyReview => "weekly_review",
        CelebrationKind::MilestoneReached => "milestone_reached",
    }
}

fn check(got: &Celebration, want: &Owed) -> Result<(), String> {
    let ids: Vec<&str> = got.pieces.iter().map(|p| p.id.as_str()).collect();
    let motion = match got.motion {
        Motion::Full => "full",
        Motion::Fade => "fade",
    };
    let mismatch = |key: &str, want: &dyn std::fmt::Debug, got: &dyn std::fmt::Debug| {
        Err(format!("{key}: want {want:?}, got {got:?}"))
    };
    if kind_name(got.kind) != want.kind {
        return mismatch("kind", &want.kind, &kind_name(got.kind));
    }
    if ids != want.pieces {
        return mismatch("pieces", &want.pieces, &ids);
    }
    if let Some(day) = &want.day {
        if *day != got.day {
            return mismatch("day", day, &got.day);
        }
    }
    for (key, want, got) in [
        ("motion", &want.motion, motion),
        ("headline", &want.headline, got.headline.as_str()),
        ("words", &want.words, got.words.as_str()),
        (
            "announcement",
            &want.announcement,
            got.announcement.as_str(),
        ),
    ] {
        if let Some(want) = want {
            if want != got {
                return mismatch(key, want, &got);
            }
        }
    }
    Ok(())
}

fn run(path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let scenario: Scenario = serde_json::from_str(&text).map_err(|e| format!("parse: {e}"))?;
    let dir = tempfile::tempdir().unwrap();
    let mut devices: BTreeMap<String, Celebrations> = BTreeMap::new();
    let mut garden: Option<Garden> = None;
    for (i, step) in scenario.steps.iter().enumerate() {
        let at = |msg: String| format!("{} step {i}: {msg}", scenario.name);
        if let Some(g) = &step.garden {
            garden =
                Some(serde_json::from_value(g.clone()).map_err(|e| at(format!("garden: {e}")))?);
        }
        let garden = garden
            .as_ref()
            .ok_or_else(|| at("no Garden read yet".into()))?;
        let file = dir.path().join(format!("{}.json", step.device));
        if step.reopen {
            devices.remove(&step.device);
        }
        let device = devices
            .entry(step.device.clone())
            .or_insert_with(|| Celebrations::open(&file));
        let m = &step.moment;
        let moment = Moment {
            block_running: m.block_running,
            rating_pending: m.rating_pending,
            ritual_completed: m.ritual_completed,
            weekly_review: m.weekly_review,
            reduce_motion: m.reduce_motion,
        };
        let got = device.owed(&moment, garden);
        match (&step.owed, &got) {
            (None, None) => {}
            (None, Some(got)) => return Err(at(format!("want nothing, got {got:?}"))),
            (Some(want), None) => return Err(at(format!("want {}, got nothing", want.kind))),
            (Some(want), Some(got)) => check(got, want).map_err(at)?,
        }
        if let (Some(got), true) = (got, step.play) {
            device.played(&got);
        }
    }
    Ok(())
}

#[test]
fn every_celebration_scenario_passes() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/celebrations");
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("fixtures/celebrations exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no celebration fixtures found");
    let failures: Vec<String> = paths.iter().filter_map(|p| run(p).err()).collect();
    assert!(
        failures.is_empty(),
        "{} celebration scenario(s) failed:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
