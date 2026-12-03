//! First run on the desktop, full screen, in three stages:
//! - **Learn**: "What pulls you away?" (the opener, whose answers set which Distraction Lists
//!   are on), then four illustrated steps ([`LEARN`]).
//! - **Set up**: sign-in, installing the enforcement service (one administrator prompt),
//!   Workdays and times, and naming your Cat (optional). Only the Cat's name can be passed
//!   without doing it ([`Onboarding::can_continue`]); sign-in and the Service move on by
//!   themselves once done ([`Onboarding::advance_when_done`], [`ServiceWatch`]).
//! - **Try it**: a real 1-minute Block in which one of your ticked sites fails to load
//!   ([`TryIt`](crate::TryIt)), then "Well done!" and Today. The first Day Plan is written from
//!   Today's "Plan today", not here.
//!
//! There is no skip. Set-up steps already done (signed in, service running, settings set) are
//! skipped as you walk, and finished steps are kept in an [`OnboardingJournal`], so quitting and
//! reopening resumes where you left off ([`Onboarding::resume`]).

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use cloister_core::Catalog;
use cloister_core::Command;
use cloister_enforcer::install::{elevated_install, BackendConfig, Os};
use serde::{Deserialize, Serialize};

use crate::blocklists::{title, Rules};
use crate::notice::Notice;

/// The three stages shown at the top of onboarding, instead of a progress bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    Learn,
    SetUp,
    TryIt,
}

impl Stage {
    pub const ALL: [Stage; 3] = [Stage::Learn, Stage::SetUp, Stage::TryIt];

    pub fn label(self) -> &'static str {
        match self {
            Stage::Learn => "Learn",
            Stage::SetUp => "Set up",
            Stage::TryIt => "Try it",
        }
    }
}

/// How a stage shows in the strip at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageState {
    Done,
    Current,
    Ahead,
}

/// What a Learn step's illustration shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// One of your ticked sites failing to load in the browser.
    SiteBlocked,
    /// A deep Slot starting its Deep Session on its own.
    SlotStartsItself,
    /// The Shutdown Ritual closing work tools.
    RitualClosesWorkTools,
    /// Your Garden growing.
    GardenGrows,
}

/// One illustrated Learn step: words on the left, its [`Scene`] on the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LearnStep {
    pub title: &'static str,
    pub body: &'static str,
    pub scene: Scene,
}

/// The four Learn steps, in order (design: `docs/design/52-onboarding-learn.md`).
pub const LEARN: [LearnStep; 4] = [
    LearnStep {
        title: "Distractions don't load.",
        body: "During a Block your Distraction Lists are blocked on every Device. Your browser \
               says it can't reach the site. That's Cloister working.",
        scene: Scene::SiteBlocked,
    },
    LearnStep {
        title: "Deep Slots start themselves.",
        body: "Plan your day in Slots. When a deep Slot comes up, its Deep Session begins on its \
               own. Nothing to press, nothing to talk yourself out of.",
        scene: Scene::SlotStartsItself,
    },
    LearnStep {
        title: "Work ends at Shutdown Time.",
        body: "The Shutdown Ritual takes the screen: Loose Ends, tomorrow's plan, then \
               \"Shutdown complete\". Work tools stay closed until Workday Start.",
        scene: Scene::RitualClosesWorkTools,
    },
    LearnStep {
        title: "Your Garden grows.",
        body: "Every Deep Hour adds a piece to your Garden, and nothing ever takes one out. Your \
               Cat lives there, and it never minds a bad day.",
        scene: Scene::GardenGrows,
    },
];

/// Where onboarding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnboardingStep {
    /// "What pulls you away?": which Distraction Lists are on.
    Opener,
    /// Step `n` of [`LEARN`].
    Learn(usize),
    SignIn,
    /// Installing the enforcement service.
    Service,
    /// Workdays, Workday Start, Shutdown Time.
    Workdays,
    /// Naming your Cat: optional, so it can be skipped.
    CatName,
    /// Try it: a real 1-minute Block, then "Well done!". The last step. (Journals from
    /// before #54 named the last step `day-plan`.)
    #[serde(alias = "day-plan")]
    TryIt,
}

impl OnboardingStep {
    /// The walk, in order.
    pub const ORDER: [OnboardingStep; 10] = [
        OnboardingStep::Opener,
        OnboardingStep::Learn(0),
        OnboardingStep::Learn(1),
        OnboardingStep::Learn(2),
        OnboardingStep::Learn(3),
        OnboardingStep::SignIn,
        OnboardingStep::Service,
        OnboardingStep::Workdays,
        OnboardingStep::CatName,
        OnboardingStep::TryIt,
    ];

    pub fn stage(self) -> Stage {
        use OnboardingStep::*;
        match self {
            Opener | Learn(_) => Stage::Learn,
            SignIn | Service | Workdays | CatName => Stage::SetUp,
            TryIt => Stage::TryIt,
        }
    }

    /// "n of m" within its stage, for the stages that are a sequence: the four Learn steps and
    /// the four Set up steps. `None` for the opener (a question) and Try it.
    pub fn number(self) -> Option<(usize, usize)> {
        let stage = self.stage();
        if self == OnboardingStep::Opener || stage == Stage::TryIt {
            return None;
        }
        let steps = Self::ORDER
            .iter()
            .filter(|s| s.stage() == stage && **s != OnboardingStep::Opener);
        let of = steps.clone().count();
        let n = steps.take_while(|s| **s != self).count() + 1;
        Some((n, of))
    }

    /// Set-up steps that move on by themselves once done: signing in, and the Service
    /// starting to run. Nothing to press, and no "check again".
    pub fn ticks_itself(self) -> bool {
        matches!(self, OnboardingStep::SignIn | OnboardingStep::Service)
    }

    fn index(self) -> usize {
        Self::ORDER
            .iter()
            .position(|s| *s == self)
            .unwrap_or_default()
    }
}

/// What is already done: set up on this Device (seen live), and the steps finished before
/// (from the [`OnboardingJournal`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Progress {
    pub signed_in: bool,
    pub service_running: bool,
    pub settings_set: bool,
    pub finished: BTreeSet<OnboardingStep>,
    /// This build has no backend configured, so there is nothing to sign in to.
    pub no_backend: bool,
}

impl Progress {
    /// Set up already, so walking forward passes it by.
    fn set_up(&self, step: OnboardingStep) -> bool {
        match step {
            OnboardingStep::SignIn => self.signed_in,
            OnboardingStep::Service => self.service_running,
            OnboardingStep::Workdays => self.settings_set,
            _ => false,
        }
    }
}

/// The onboarding walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Onboarding {
    step: OnboardingStep,
    history: Vec<OnboardingStep>,
}

impl Default for Onboarding {
    fn default() -> Self {
        Self::new()
    }
}

impl Onboarding {
    pub fn new() -> Self {
        Onboarding {
            step: OnboardingStep::Opener,
            history: Vec::new(),
        }
    }

    /// Where a walk quit earlier picks up: the first step neither finished nor set up already.
    /// The finished steps before it stay behind Back.
    pub fn resume(progress: &Progress) -> Self {
        let mut history = Vec::new();
        for step in OnboardingStep::ORDER {
            if progress.set_up(step) {
                continue;
            }
            if !progress.finished.contains(&step) {
                return Onboarding { step, history };
            }
            history.push(step);
        }
        // Everything finished: the last step.
        let step = history.pop().unwrap_or(OnboardingStep::Opener);
        Onboarding { step, history }
    }

    pub fn step(&self) -> OnboardingStep {
        self.step
    }

    /// The stage strip: stages before the current step's are done.
    pub fn stages(&self) -> [(Stage, StageState); 3] {
        let current = self.step.stage();
        Stage::ALL.map(|stage| {
            let state = match stage.cmp(&current) {
                std::cmp::Ordering::Less => StageState::Done,
                std::cmp::Ordering::Equal => StageState::Current,
                std::cmp::Ordering::Greater => StageState::Ahead,
            };
            (stage, state)
        })
    }

    /// Move to the next step, passing by set-up steps already done. `None` once past the last
    /// step (onboarding is finished; the current step stays the last one). Nothing else is
    /// passed by: there is no skip.
    pub fn next(&mut self, progress: &Progress) -> Option<OnboardingStep> {
        let next = OnboardingStep::ORDER[self.step.index() + 1..]
            .iter()
            .copied()
            .find(|s| !progress.set_up(*s))?;
        self.history.push(self.step);
        self.step = next;
        Some(next)
    }

    /// Whether Continue may take you past this step. The Set up steps can't be skipped: sign-in
    /// needs signing in (unless the build has no backend) and the Service needs to be running.
    /// Workdays checks its own form; the Cat's name is optional.
    pub fn can_continue(&self, progress: &Progress) -> bool {
        match self.step {
            OnboardingStep::SignIn => progress.signed_in || progress.no_backend,
            OnboardingStep::Service => progress.service_running,
            _ => true,
        }
    }

    /// Move on by itself if this step [ticks itself](OnboardingStep::ticks_itself) and is now
    /// done (signed in, the Service running). `None` otherwise: the step stays.
    pub fn advance_when_done(&mut self, progress: &Progress) -> Option<OnboardingStep> {
        if !(self.step.ticks_itself() && progress.set_up(self.step)) {
            return None;
        }
        self.next(progress)
    }

    /// Back to the step shown before this one.
    pub fn back(&mut self) -> OnboardingStep {
        if let Some(previous) = self.history.pop() {
            self.step = previous;
        }
        self.step
    }
}

/// What onboarding remembers on this computer between runs: the steps finished and the
/// opener's answers (kept until they can be sent, once signed in).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OnboardingJournal {
    #[serde(default)]
    pub finished: BTreeSet<OnboardingStep>,
    /// The Distraction Lists ticked in the opener, once answered.
    #[serde(default)]
    pub pulls: Option<BTreeSet<String>>,
    /// Whether those answers have reached the account.
    #[serde(default)]
    pub pulls_applied: bool,
    /// The 1-minute Block Try it started, so reopening mid-minute resumes it rather than
    /// starting another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub try_block: Option<String>,
}

impl OnboardingJournal {
    pub fn finish(&mut self, step: OnboardingStep) {
        self.finished.insert(step);
    }

    /// The opener was answered but the answers haven't reached the account yet.
    pub fn has_pending_pulls(&self) -> bool {
        self.pulls.is_some() && !self.pulls_applied
    }

    /// Send the opener's answers to `rules` (the account) if they are still waiting: during
    /// onboarding, and from the main window afterwards, so answers that couldn't be sent
    /// before onboarding's window closed aren't lost. `Ok(true)` when sent now (save the
    /// journal), `Ok(false)` when nothing waits; on `Err` they wait for the next try.
    pub fn send_pulls(&mut self, rules: &impl Rules) -> Result<bool, Notice> {
        if !self.has_pending_pulls() {
            return Ok(false);
        }
        OpenerForm::from_journal(self).apply(rules)?;
        self.pulls_applied = true;
        Ok(true)
    }

    /// `$CLOISTER_ONBOARDING_JOURNAL`, else a file in the user's data directory.
    pub fn path_from_env() -> PathBuf {
        std::env::var_os("CLOISTER_ONBOARDING_JOURNAL")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::devices::data_dir().join("onboarding.json"))
    }

    /// The journal at `path`; a missing or unreadable one starts again.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)
    }
}

/// The opener, "What pulls you away?": tick the Distraction Lists that pull you away. Ticked
/// ones are on, the rest are switched off (from tomorrow: loosening waits, ADR 0001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenerForm {
    categories: Vec<Category>,
    ticked: BTreeSet<String>,
}

impl Default for OpenerForm {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenerForm {
    /// The five Distraction Lists, none ticked.
    pub fn new() -> Self {
        OpenerForm {
            categories: distraction_list(),
            ticked: BTreeSet::new(),
        }
    }

    /// The answers kept in `journal`, if any.
    pub fn from_journal(journal: &OnboardingJournal) -> Self {
        let mut form = Self::new();
        for id in journal.pulls.iter().flatten() {
            form.toggle(id);
        }
        form
    }

    pub fn categories(&self) -> &[Category] {
        &self.categories
    }

    pub fn ticked(&self) -> &BTreeSet<String> {
        &self.ticked
    }

    pub fn is_ticked(&self, id: &str) -> bool {
        self.ticked.contains(id)
    }

    /// Tick or untick a Distraction List; anything else is ignored.
    pub fn toggle(&mut self, id: &str) {
        if !self.categories.iter().any(|c| c.id == id) {
            return;
        }
        if !self.ticked.remove(id) {
            self.ticked.insert(id.to_string());
        }
    }

    /// No skip: at least one must be ticked.
    pub fn can_continue(&self) -> bool {
        !self.ticked.is_empty()
    }

    /// Said under the list while something is unticked.
    pub fn switched_off_note(&self) -> Option<&'static str> {
        (self.can_continue() && self.ticked.len() < self.categories.len())
            .then_some("Unticked ones switch off tomorrow.")
    }

    /// One command per Distraction List, in the list's order: ticked on, unticked off.
    pub fn commands(&self) -> Vec<Command> {
        self.categories
            .iter()
            .map(|c| {
                let blocklist = c.id.clone();
                if self.is_ticked(&c.id) {
                    Command::OptInToBlocklist { blocklist }
                } else {
                    Command::OptOutOfBlocklist { blocklist }
                }
            })
            .collect()
    }

    /// Send the answers to `rules` (the account, once signed in). The first that can't be
    /// sent or is refused stops it, as a calm notice; sending again is safe.
    pub fn apply(&self, rules: &impl Rules) -> Result<(), Notice> {
        for command in self.commands() {
            if let Err(reason) = rules.send(&command)? {
                return Err(Notice::what_is_so(format!(
                    "Your Distraction Lists weren't set ({reason}). Set them under Blocking in \
                     Settings."
                )));
            }
        }
        Ok(())
    }

    /// A site to show being blocked: one from the first ticked list (else the first list).
    pub fn example_site(&self) -> String {
        self.categories
            .iter()
            .find(|c| self.is_ticked(&c.id))
            .or(self.categories.first())
            .and_then(|c| c.examples.first().cloned())
            .unwrap_or_else(|| "youtube.com".into())
    }
}

/// The Workdays step: which days are Workdays, when work starts and when it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkdaysForm {
    /// ISO weekdays, 1 = Monday.
    pub workdays: BTreeSet<u8>,
    pub workday_start: String,
    pub shutdown_time: String,
    /// IANA time zone the times are in (this computer's).
    pub time_zone: String,
}

const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The short name of ISO weekday `day` (1 = Monday).
pub fn day_name(day: u8) -> &'static str {
    DAY_NAMES[usize::from(day.clamp(1, 7) - 1)]
}

impl WorkdaysForm {
    /// Monday to Friday, 09:00 to 17:00, in `time_zone`.
    pub fn new(time_zone: &str) -> Self {
        WorkdaysForm {
            workdays: (1..=5).collect(),
            workday_start: "09:00".into(),
            shutdown_time: "17:00".into(),
            time_zone: time_zone.into(),
        }
    }

    /// This computer's time zone, or UTC when it can't be read.
    pub fn local() -> Self {
        Self::new(&iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()))
    }

    pub fn toggle(&mut self, day: u8) {
        if !self.workdays.remove(&day) {
            self.workdays.insert(day);
        }
    }

    /// The settings command, or a calm notice saying what to fix.
    pub fn command(&self) -> Result<Command, Notice> {
        let times = "Times are written like 09:00 or 17:30.";
        let start = parse_time(&self.workday_start).ok_or_else(|| Notice::what_is_so(times))?;
        let shutdown = parse_time(&self.shutdown_time).ok_or_else(|| Notice::what_is_so(times))?;
        if self.workdays.is_empty() {
            return Err(Notice::what_is_so("Choose at least one Workday."));
        }
        if shutdown <= start {
            return Err(Notice::what_is_so(
                "Shutdown Time comes after Workday Start.",
            ));
        }
        Ok(Command::ChangeSettings {
            workdays: self.workdays.iter().copied().collect(),
            workday_start: hhmm(start),
            shutdown_time: hhmm(shutdown),
            time_zone: Some(self.time_zone.clone()),
        })
    }

    /// Workday Start and Shutdown Time in minutes after midnight, while both read as times and
    /// Shutdown Time comes after Workday Start (what the Set up mirror draws as you type).
    pub fn times(&self) -> Option<(u32, u32)> {
        let start = parse_time(&self.workday_start)?;
        let shutdown = parse_time(&self.shutdown_time)?;
        (shutdown > start).then_some((start, shutdown))
    }

    /// One line saying what the settings mean, e.g. "Mon to Fri, 9:00 AM to 5:00 PM. Evening
    /// Lockdown starts at 5:00 PM." (as this Device writes times)
    pub fn summary(&self) -> String {
        let days: Vec<u8> = self.workdays.iter().copied().collect();
        let consecutive = days.windows(2).all(|w| w[1] == w[0] + 1);
        let days = if days.len() >= 3 && consecutive {
            format!(
                "{} to {}",
                day_name(days[0]),
                day_name(*days.last().unwrap())
            )
        } else {
            days.iter()
                .map(|d| day_name(*d))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let shown = |m: u32| crate::format::time_of_day(i64::from(m), crate::format::hour_cycle());
        let start = parse_time(&self.workday_start).map(shown);
        let end = parse_time(&self.shutdown_time).map(shown);
        match (start, end) {
            (Some(s), Some(e)) => format!("{days}, {s} to {e}. Evening Lockdown starts at {e}."),
            _ => days,
        }
    }
}

/// "9:00", "09:00" -> minutes after midnight.
fn parse_time(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60 && m.to_string().len() <= 2 && s.trim().len() <= 5).then_some(h * 60 + m)
}

fn hhmm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// One Distraction List category, as onboarding shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    pub title: String,
    /// A few of its sites.
    pub examples: Vec<String>,
}

/// The Distraction List, on by default for every Deep Session.
pub fn distraction_list() -> Vec<Category> {
    let catalog = Catalog::builtin();
    catalog
        .distraction_ids()
        .filter_map(|id| catalog.get(&id))
        .map(|list| {
            // The best-known sites first: those with mirrors in the related-domain map.
            let mut domains: Vec<&String> = list.domains.iter().collect();
            domains.sort_by_key(|d| !catalog.related_domains.contains_key(d.as_str()));
            Category {
                id: list.id.clone(),
                title: title(&list.id),
                examples: domains.into_iter().take(4).cloned().collect(),
            }
        })
        .collect()
}

/// The sign-in step: an email, then the 6-digit code from the email (or its link).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignInForm {
    pub email: String,
    pub code: String,
}

impl SignInForm {
    pub fn email(&self) -> &str {
        self.email.trim()
    }

    pub fn can_send(&self) -> bool {
        let email = self.email();
        email.len() >= 3 && email.contains('@') && !email.contains(char::is_whitespace)
    }

    pub fn can_verify(&self) -> bool {
        self.code.len() == 6 && self.code.bytes().all(|b| b.is_ascii_digit())
    }
}

/// How the Service step shows the Service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceStatus {
    /// Not answering yet: watched every [`ServiceWatch::EVERY`].
    Waiting,
    /// The administrator prompt is open.
    Installing,
    /// Answering: the step shows its ✓ and moves on.
    Running,
}

/// The Service step watches for the Service and ticks itself the moment it runs, however it
/// was installed (the button, a terminal, an earlier install). There is no "check again".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceWatch {
    running: bool,
    installing: bool,
}

impl ServiceWatch {
    /// How often the Service is asked whether it is running.
    pub const EVERY: std::time::Duration = std::time::Duration::from_millis(750);

    pub fn new(running: bool) -> Self {
        ServiceWatch {
            running,
            installing: false,
        }
    }

    pub fn status(&self) -> ServiceStatus {
        if self.running {
            ServiceStatus::Running
        } else if self.installing {
            ServiceStatus::Installing
        } else {
            ServiceStatus::Waiting
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Whether "Install the Service" can be pressed.
    pub fn can_install(&self) -> bool {
        self.status() == ServiceStatus::Waiting
    }

    /// The administrator prompt has opened.
    pub fn installing(&mut self) {
        self.installing = true;
    }

    /// The install command ended (`ok`: it succeeded). Watching goes on either way, since the
    /// Service takes a moment to answer; a refusal is a calm notice.
    pub fn install_ended(&mut self, ok: bool) -> Option<Notice> {
        self.installing = false;
        (!ok && !self.running).then(|| {
            Notice::what_is_so(
                "The Service wasn't installed: the administrator prompt was closed or refused. \
                 Install it to go on.",
            )
        })
    }

    /// What one look found. True the moment the Service starts answering (once): show the ✓.
    pub fn seen(&mut self, running: bool) -> bool {
        let ticked = running && !self.running;
        self.running = running;
        if running {
            self.installing = false;
        }
        ticked
    }
}

/// The command that installs the enforcement service with one administrator prompt:
/// `cloisterd` next to this app (in the app bundle, install dir or build dir), told the app's
/// backend.
pub fn install_service_command() -> io::Result<(String, Vec<String>)> {
    let app = std::env::current_exe()?;
    let dir = app
        .parent()
        .ok_or_else(|| io::Error::other("the app has no directory"))?;
    let daemon = dir.join(if cfg!(windows) {
        "cloisterd.exe"
    } else {
        "cloisterd"
    });
    if !daemon.exists() {
        return Err(io::Error::other(format!(
            "cloisterd isn't next to the app ({})",
            daemon.display()
        )));
    }
    // The service fetches its account from the same backend the app signs in to.
    let backend =
        cloister_sync::Backend::from_env().map(|b| BackendConfig::new(b.url(), b.anon_key()));
    Ok(elevated_install(
        Os::current(),
        &daemon.to_string_lossy(),
        &app.to_string_lossy(),
        backend.as_ref(),
    ))
}

/// Remembers that onboarding finished on this computer.
#[derive(Debug, Clone)]
pub struct OnboardingMarker(PathBuf);

impl OnboardingMarker {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        OnboardingMarker(path.into())
    }

    /// `$CLOISTER_ONBOARDED`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        Self::new(
            std::env::var_os("CLOISTER_ONBOARDED")
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::devices::data_dir().join("onboarded")),
        )
    }

    pub fn is_done(&self) -> bool {
        self.0.exists()
    }

    pub fn mark_done(&self) -> io::Result<()> {
        if let Some(dir) = self.0.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&self.0, b"")
    }
}
