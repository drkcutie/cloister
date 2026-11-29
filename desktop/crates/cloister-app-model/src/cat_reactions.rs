//! The Cat's small motion and its reactions (#51, ADR 0006; design in
//! `docs/design/51-cat-motion-and-reactions.md`). The model decides which reaction an event
//! plays ([`cat_reaction`]), which idle loops run ([`idle_motion`]), and, for a Cat that stays on
//! screen, what to draw now ([`CatCompanion::frame`]). The app only draws: it tweens the layered
//! parts from [`CatTween::from`] to [`CatFrame::art`] and runs the idle loops it is told to.
//!
//! The rules: during a Deep Session it stays asleep and reacts to nothing; a Fell Off day or a
//! Breach gets no reaction at all; under reduce-motion it holds a still pose.
//!
//! **For other screens (#54's "Well done!")**: keep a [`CatCompanion`], call
//! [`CatCompanion::react`] with [`CatEvent::DeepSessionEnded`] when the moment starts (that is
//! the waking reaction: it wakes and stretches, and comes back to its resting pose after
//! [`CAT_REACTION_HOLD`]), and draw `cat::companion(p, &view, &companion.frame(moment, now),
//! size, id)` in the app. A one-off figure can also be drawn with a fresh companion created in
//! the asleep pose.

use std::time::{Duration, Instant};

use crate::cat::CatArt;

/// How long the waking pose holds before the Cat goes back to its resting pose.
pub const CAT_REACTION_HOLD: Duration = Duration::from_secs(8);

/// Which way the Cat looks: toward the button you're about to press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glance {
    Left,
    Right,
}

/// Something that happened that the Cat might answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatEvent {
    /// Nothing in particular: the pointer left a main button. Back to its idle motion.
    Idle,
    /// The pointer is over a main button (Begin, Save, Continue), on this side of the Cat.
    HoverMainButton(Glance),
    /// Begin was pressed and a Block began.
    BeginPressed,
    /// A Deep Session ended (its Garden piece is arriving).
    DeepSessionEnded,
    /// The Shutdown Ritual completed.
    ShutdownComplete,
    /// A Fell Off day.
    FellOff,
    /// A Breach.
    Breach,
}

/// What is going on around the Cat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CatMoment {
    /// A Deep Session is running.
    pub deep_session: bool,
    /// The system asks for reduced motion.
    pub reduce_motion: bool,
}

/// What the Cat does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatReaction {
    /// No reaction: it carries on exactly as it was.
    None,
    /// Back to its idle motion (it stops looking at a button).
    Idle,
    /// It perks up and looks toward a button.
    PerkUp(Glance),
    /// It settles down to sleep.
    SettleToSleep,
    /// It wakes and stretches.
    WakeAndStretch,
    /// It curls up for the night.
    CurlUp,
}

impl CatReaction {
    /// The pose it ends in, if it changes pose.
    pub fn pose(self) -> Option<CatArt> {
        match self {
            CatReaction::SettleToSleep => Some(CatArt::AsleepInCorner),
            CatReaction::WakeAndStretch => Some(CatArt::Waking),
            CatReaction::CurlUp => Some(CatArt::CurledUp),
            CatReaction::None | CatReaction::Idle | CatReaction::PerkUp(_) => None,
        }
    }
}

/// The reaction `event` plays in `moment`.
pub fn cat_reaction(event: CatEvent, moment: CatMoment) -> CatReaction {
    if moment.deep_session {
        return CatReaction::None;
    }
    match event {
        CatEvent::Idle => CatReaction::Idle,
        // A pose flicking back and forth under the pointer is motion too.
        CatEvent::HoverMainButton(_) if moment.reduce_motion => CatReaction::None,
        CatEvent::HoverMainButton(glance) => CatReaction::PerkUp(glance),
        CatEvent::BeginPressed => CatReaction::SettleToSleep,
        CatEvent::DeepSessionEnded => CatReaction::WakeAndStretch,
        CatEvent::ShutdownComplete => CatReaction::CurlUp,
        CatEvent::FellOff | CatEvent::Breach => CatReaction::None,
    }
}

/// The small loops that never stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleMotion {
    pub breathe: bool,
    pub blink: bool,
    pub flick_tail: bool,
}

impl IdleMotion {
    /// A still pose.
    pub const STILL: IdleMotion = IdleMotion {
        breathe: false,
        blink: false,
        flick_tail: false,
    };
    /// Asleep: breathing only.
    pub const BREATHING: IdleMotion = IdleMotion {
        breathe: true,
        blink: false,
        flick_tail: false,
    };
    /// Awake: breathing, an occasional blink, a tail flick.
    pub const ALIVE: IdleMotion = IdleMotion {
        breathe: true,
        blink: true,
        flick_tail: true,
    };

    pub fn any(self) -> bool {
        self != IdleMotion::STILL
    }
}

/// Which idle loops run for `art` in `moment`.
pub fn idle_motion(art: CatArt, moment: CatMoment) -> IdleMotion {
    if moment.reduce_motion || art == CatArt::Away {
        IdleMotion::STILL
    } else if moment.deep_session || asleep(art) {
        IdleMotion::BREATHING
    } else {
        IdleMotion::ALIVE
    }
}

fn asleep(art: CatArt) -> bool {
    art.breathing()
}

/// A glide from one pose to another, started at `started`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatTween {
    pub reaction: CatReaction,
    pub from: CatArt,
    pub started: Instant,
}

/// What to draw now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatFrame {
    /// The pose (where a tween ends).
    pub art: CatArt,
    /// A reaction gliding into `art`, if one is playing (the app knows how long each takes).
    pub tween: Option<CatTween>,
    /// Perked up, looking this way, and since when (the app eases it in).
    pub perked: Option<Glance>,
    pub perked_since: Option<Instant>,
    pub idle: IdleMotion,
}

/// A Cat that stays on screen and answers events: the sidebar's, the running Deep Session's
/// and the celebration's share one, so Begin settles it and the session's end wakes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatCompanion {
    /// The pose the backend worked out, which it comes back to.
    resting: CatArt,
    /// The pose a reaction left it in, and the reaction, since when, and from which pose.
    reacted: Option<(CatArt, CatTween)>,
    perked: Option<(Glance, Instant)>,
    /// Reduce-motion when it last reacted: the change shows without a tween.
    still: bool,
}

impl CatCompanion {
    pub fn new(resting: CatArt) -> Self {
        CatCompanion {
            resting,
            reacted: None,
            perked: None,
            still: false,
        }
    }

    /// The backend's pose for it, which it shows whenever no reaction holds it.
    pub fn set_resting(&mut self, art: CatArt) {
        self.resting = art;
    }

    /// The pose it shows at `now`, not counting a Deep Session.
    fn pose(&self, now: Instant) -> CatArt {
        match self.reacted {
            Some((art, tween)) if !self.lapsed(tween, now) => art,
            _ => self.resting,
        }
    }

    /// Whether a reaction's pose has given way to the resting pose.
    fn lapsed(&self, tween: CatTween, now: Instant) -> bool {
        tween.reaction == CatReaction::WakeAndStretch
            && now.saturating_duration_since(tween.started) >= CAT_REACTION_HOLD
    }

    /// Answer `event`. Returns whether anything changed.
    pub fn react(&mut self, event: CatEvent, moment: CatMoment, now: Instant) -> bool {
        let reaction = cat_reaction(event, moment);
        match reaction {
            CatReaction::None => false,
            CatReaction::Idle => self.perked.take().is_some(),
            CatReaction::PerkUp(glance) => {
                let changed = self.perked.map(|(g, _)| g) != Some(glance);
                if changed {
                    self.perked = Some((glance, now));
                }
                changed
            }
            CatReaction::SettleToSleep | CatReaction::WakeAndStretch | CatReaction::CurlUp => {
                let from = self.pose(now);
                let art = reaction.pose().expect("these change pose");
                self.reacted = Some((
                    art,
                    CatTween {
                        reaction,
                        from,
                        started: now,
                    },
                ));
                self.perked = None;
                self.still = moment.reduce_motion;
                true
            }
        }
    }

    /// What to draw at `now`.
    pub fn frame(&self, moment: CatMoment, now: Instant) -> CatFrame {
        let mut tween = self.reacted.map(|(_, t)| t);
        let mut art = self.pose(now);
        if let Some(t) = tween.filter(|t| self.lapsed(*t, now)) {
            // Back to its resting pose, gliding from the reaction's.
            tween = Some(CatTween {
                reaction: CatReaction::Idle,
                from: CatReaction::WakeAndStretch.pose().expect("a pose"),
                started: t.started + CAT_REACTION_HOLD,
            });
        }
        let mut perked = self.perked.filter(|_| !asleep(art) && art != CatArt::Away);
        if moment.deep_session {
            // Asleep, whatever happened; only a settle already under way finishes.
            art = CatArt::AsleepInCorner;
            tween = tween.filter(|t| t.reaction == CatReaction::SettleToSleep);
            perked = None;
        }
        if moment.reduce_motion || self.still {
            tween = None;
        }
        if moment.reduce_motion {
            perked = None;
        }
        CatFrame {
            art,
            tween,
            perked: perked.map(|(g, _)| g),
            perked_since: perked.map(|(_, at)| at),
            idle: idle_motion(art, moment),
        }
    }
}
