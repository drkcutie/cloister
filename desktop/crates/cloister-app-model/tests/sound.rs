//! Sound for celebrations (ADR 0006): each celebration plays its own sound, keyed by sound id,
//! through an audio output behind a trait (a fake here, so no test ever plays sound). Sound is
//! on by default, one switch turns it off on this Device, and nothing sounds while a Block runs.

use std::cell::RefCell;
use std::path::PathBuf;

use cloister_app_model::{
    Celebration, CelebrationKind, Moment, Motion, SettingsField, SettingsSection, Sound,
    SoundOutput, Sounds,
};

/// Records what it was asked to play instead of playing it.
#[derive(Default)]
struct FakeOutput(RefCell<Vec<&'static str>>);

impl SoundOutput for FakeOutput {
    fn play(&self, sound: Sound) {
        self.0.borrow_mut().push(sound.id());
    }
}

impl FakeOutput {
    fn played(&self) -> Vec<&'static str> {
        self.0.borrow().clone()
    }
}

/// This Device's sound setting, in a fresh directory.
struct DeviceDir(tempfile::TempDir);

impl DeviceDir {
    fn new() -> Self {
        DeviceDir(tempfile::tempdir().unwrap())
    }
    fn path(&self) -> PathBuf {
        self.0.path().join("sound.json")
    }
    fn open(&self) -> Sounds {
        Sounds::open(self.path())
    }
}

fn celebration(kind: CelebrationKind) -> Celebration {
    Celebration {
        kind,
        pieces: vec![],
        day: None,
        motion: Motion::Full,
        headline: String::new(),
        words: String::new(),
        announcement: String::new(),
    }
}

fn idle() -> Moment {
    Moment::default()
}

#[test]
fn sound_is_on_by_default_and_a_celebration_plays_its_sound() {
    let device = DeviceDir::new();
    let sounds = device.open();
    assert!(sounds.is_on());
    let output = FakeOutput::default();
    let played = sounds.play(
        &celebration(CelebrationKind::DeepSessionEnded),
        &idle(),
        &output,
    );
    assert_eq!(played, Some(Sound::StoneSettles));
    assert_eq!(output.played(), ["stone_settles"]);
}

#[test]
fn each_celebration_has_its_own_placeholder_sound() {
    let device = DeviceDir::new();
    let output = FakeOutput::default();
    for kind in [
        CelebrationKind::DeepSessionEnded,
        CelebrationKind::ShutdownComplete,
        CelebrationKind::WeeklyReview,
        CelebrationKind::MilestoneReached,
    ] {
        device.open().play(&celebration(kind), &idle(), &output);
    }
    assert_eq!(
        output.played(),
        [
            "stone_settles",
            "shutdown_bell",
            "look_back",
            "milestone_chime"
        ]
    );
    let ids: Vec<_> = Sound::ALL.iter().map(|s| s.id()).collect();
    assert_eq!(
        ids,
        [
            "stone_settles",
            "shutdown_bell",
            "look_back",
            "milestone_chime"
        ]
    );
}

#[test]
fn the_sound_switch_silences_every_celebration() {
    let device = DeviceDir::new();
    let mut sounds = device.open();
    sounds.set_on(false);
    assert!(!sounds.is_on());
    let output = FakeOutput::default();
    for kind in [
        CelebrationKind::DeepSessionEnded,
        CelebrationKind::MilestoneReached,
    ] {
        assert_eq!(sounds.play(&celebration(kind), &idle(), &output), None);
    }
    assert!(output.played().is_empty());

    sounds.set_on(true);
    sounds.play(
        &celebration(CelebrationKind::ShutdownComplete),
        &idle(),
        &output,
    );
    assert_eq!(output.played(), ["shutdown_bell"]);
}

#[test]
fn the_sound_switch_is_kept_per_device() {
    let (laptop, desktop) = (DeviceDir::new(), DeviceDir::new());
    laptop.open().set_on(false);
    // Reopening the app on the laptop keeps it off.
    assert!(!laptop.open().is_on());
    // Another Device keeps its own default.
    assert!(desktop.open().is_on());
}

#[test]
fn nothing_sounds_while_a_block_is_running() {
    let device = DeviceDir::new();
    let sounds = device.open();
    let output = FakeOutput::default();
    let running = Moment {
        block_running: true,
        ..idle()
    };
    assert_eq!(
        sounds.play(
            &celebration(CelebrationKind::MilestoneReached),
            &running,
            &output
        ),
        None
    );
    assert!(output.played().is_empty());
}

#[test]
fn an_unreadable_setting_falls_back_to_sound_on() {
    let device = DeviceDir::new();
    std::fs::write(device.path(), "not json").unwrap();
    assert!(device.open().is_on());
}

#[test]
fn the_cat_and_garden_page_holds_the_sound_switch() {
    assert_eq!(
        SettingsSection::CatAndGarden.fields(),
        [SettingsField::CatName, SettingsField::Sound]
    );
}
