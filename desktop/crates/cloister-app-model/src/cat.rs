//! Each Friend appears in the cloister as their Cat, in the pose the backend worked out
//! (`fixtures/receipts/poses.json`). The art is placeholder for now, keyed by pose, so the
//! designed Cat can be dropped in without changing any logic. The Cat responds to what a Friend
//! did and never to what they didn't: after a Fell Off day it is simply out of view.

use cloister_sync::Pose;

/// A Friend's Cat as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatRow {
    pub pose: Pose,
    /// The art's key: `cat-deep`, `cat-belled`, `cat-asleep`, `cat-calm`, `cat-away`, `cat-idle`.
    pub art: &'static str,
    /// "Ada's Cat: in a Deep Session"
    pub caption: String,
}

/// What a pose says, in a few words. `Deep` says nothing more about the session.
pub fn pose_words(pose: Pose) -> &'static str {
    match pose {
        Pose::Deep => "in a Deep Session",
        Pose::Belled => "ears up, someone rang the Bell",
        Pose::Asleep => "asleep",
        Pose::Calm => "calm, the day is closed",
        Pose::Away => "out of view",
        Pose::Idle => "around",
    }
}

pub fn cat(name: &str, pose: Pose) -> CatRow {
    CatRow {
        pose,
        art: match pose {
            Pose::Deep => "cat-deep",
            Pose::Belled => "cat-belled",
            Pose::Asleep => "cat-asleep",
            Pose::Calm => "cat-calm",
            Pose::Away => "cat-away",
            Pose::Idle => "cat-idle",
        },
        caption: format!("{name}'s Cat: {}", pose_words(pose)),
    }
}
