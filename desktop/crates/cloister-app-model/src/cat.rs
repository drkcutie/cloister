//! Your Cat (GLOSSARY "Reward", ADR 0006): the companion who lives in your Garth. It responds
//! to what you did and never to what you didn't: no pose is negative, and after a Fell Off day
//! or a Breach it is simply asleep or away. The backend works out its pose (`public.garth`);
//! some screens have a pose of their own. The skin draws placeholder art from [`CatArt::key`],
//! so the commissioned art can drop in by the same keys.

use cloister_sync::{Cat, CatPose, Device};

use crate::notice::Notice;

/// The longest name the backend keeps.
pub const CAT_NAME_MAX: usize = 40;

/// Where the Cat is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatScene {
    /// A Deep Session is running.
    DeepSession,
    /// A Block has just ended.
    Ended,
    /// The Garth screen.
    Garth,
    /// The ritual kiosk at "Shutdown complete".
    Kiosk,
}

/// The art to draw, keyed for the placeholder and the commissioned art alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatArt {
    /// Asleep in a corner, breathing slowly.
    AsleepInCorner,
    /// Waking and coming over.
    Waking,
    /// Curling up for the night.
    CurledUp,
    Asleep,
    Calm,
    /// Out of view.
    Away,
    Idle,
}

impl CatArt {
    pub fn key(self) -> &'static str {
        match self {
            CatArt::AsleepInCorner => "asleep_in_corner",
            CatArt::Waking => "waking",
            CatArt::CurledUp => "curled_up",
            CatArt::Asleep => "asleep",
            CatArt::Calm => "calm",
            CatArt::Away => "away",
            CatArt::Idle => "idle",
        }
    }

    /// Whether it breathes in a slow loop (sleeping poses).
    pub fn breathing(self) -> bool {
        matches!(
            self,
            CatArt::AsleepInCorner | CatArt::Asleep | CatArt::CurledUp
        )
    }
}

/// The Cat as a screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatView {
    /// Its name, or "Your Cat".
    pub name: String,
    pub art: CatArt,
    /// What a screen reader says: "Pumpkin is asleep in the corner."
    pub description: String,
}

/// The Cat on `scene`, from the backend's `cat`.
pub fn cat_view(scene: CatScene, cat: &Cat) -> CatView {
    let art = match (scene, cat.pose) {
        (CatScene::DeepSession, _) => CatArt::AsleepInCorner,
        (CatScene::Ended, _) => CatArt::Waking,
        (CatScene::Kiosk, _) => CatArt::CurledUp,
        (CatScene::Garth, CatPose::Deep) => CatArt::AsleepInCorner,
        (CatScene::Garth, CatPose::Asleep) => CatArt::Asleep,
        (CatScene::Garth, CatPose::Calm) => CatArt::Calm,
        (CatScene::Garth, CatPose::Away) => CatArt::Away,
        (CatScene::Garth, CatPose::Idle) => CatArt::Idle,
    };
    let name = cat
        .name
        .clone()
        .unwrap_or_else(|| "Your Cat".to_string());
    let doing = match art {
        CatArt::AsleepInCorner => "is asleep in the corner",
        CatArt::Waking => "wakes and comes over",
        CatArt::CurledUp => "curls up for the night",
        CatArt::Asleep => "is asleep",
        CatArt::Calm => "is settled and calm",
        CatArt::Away => "is out exploring",
        CatArt::Idle => "is wandering the Garth",
    };
    CatView {
        description: format!("{name} {doing}."),
        name,
        art,
    }
}

/// The account the Cat's name is kept in (the signed-in [`Device`]; a fake in tests).
/// `Ok(Some(code))` is a refusal; `Err` means the backend couldn't be reached.
pub trait CatAccount {
    fn set_cat_name(&self, name: Option<&str>) -> Result<Option<String>, String>;
}

impl CatAccount for Device {
    fn set_cat_name(&self, name: Option<&str>) -> Result<Option<String>, String> {
        match Device::set_cat_name(self, name) {
            Ok(cloister_sync::CommandOutcome::Accepted) => Ok(None),
            Ok(cloister_sync::CommandOutcome::Rejected { reason }) => Ok(Some(reason)),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Naming the Cat, in onboarding (a step you can skip) and on the Cat & Garth page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatNameForm {
    /// What is typed.
    pub name: String,
    opened: String,
}

impl CatNameForm {
    pub fn open(cat: &Cat) -> Self {
        let name = cat.name.clone().unwrap_or_default();
        CatNameForm {
            opened: name.clone(),
            name,
        }
    }

    pub fn is_changed(&self) -> bool {
        self.name.trim() != self.opened.trim()
    }

    /// Send the name (blank clears it). Returns what was recorded, or what is so.
    pub fn save(&mut self, account: &impl CatAccount) -> Notice {
        let name = self.name.trim().to_string();
        let too_long = || Notice::what_is_so("A Cat's name is at most 40 characters.");
        if name.chars().count() > CAT_NAME_MAX {
            return too_long();
        }
        let sent = (!name.is_empty()).then_some(name.as_str());
        match account.set_cat_name(sent) {
            Ok(None) => {
                self.opened = name.clone();
                self.name = name.clone();
                Notice::recorded(match sent {
                    Some(name) => format!("Your Cat is called {name}."),
                    None => "Your Cat has no name for now.".into(),
                })
            }
            Ok(Some(code)) if code == "invalid_cat_name" => too_long(),
            Ok(Some(code)) => Notice::refused(&code, &cloister_core::Details::default()),
            Err(_) => Notice::what_is_so(
                "The backend can't be reached. Your Cat's name stays as it was.",
            ),
        }
    }
}
