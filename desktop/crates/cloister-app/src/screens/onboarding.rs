//! First run, full screen, in three stages (Learn · Set up · Try it; design:
//! `docs/design/52-onboarding-learn.md`):
//! - Learn: "What pulls you away?" (the opener), then four illustrated two-pane steps.
//! - Set up (design: `docs/design/53-onboarding-set-up.md`): sign-in, installing the Service
//!   with one administrator prompt, Workdays and times, naming your Cat (the one you can skip).
//!   Two panes like Learn, the right one a live mirror of what you set. The Service step
//!   watches for the Service and moves on by itself with a ✓ once it runs.
//! - Try it (design: `docs/design/54-onboarding-try-it.md`): a real 1-minute Block. One of
//!   the sites you ticked opens in the browser once the Service confirms it is filtered, with a
//!   ✓; when the Block ends, "Well done!", the Cat wakes, and "Open Today" ends onboarding on
//!   Today. The first Day Plan is written from Today's "Plan today".
//!
//! What to show and what is allowed comes from `cloister_app_model::Onboarding`; this file only
//! draws it and runs the slow parts (email, the admin prompt) in the background.
//!
//! The window covers the primary display as the ritual's does, without the kiosk lock: Quit
//! leaves, and every finished step is written to the `OnboardingJournal`, so reopening resumes.
//! Shown instead of the main window until it is finished once (`OnboardingMarker`).
//! `CLOISTER_ONBOARDING=always` shows it again from the start; `=off` skips it. Development aid:
//! `CLOISTER_ONBOARDING_STEP=opener|learn-1..4|sign-in|service|workdays|cat-name|try-it` opens
//! on that step.

mod controls;
mod mirrors;
mod scenes;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cloister_app_model::{
    cat_view, day_name, install_service_command, open_account, posed_cat_view, AccountRules,
    CatArt, CatCompanion, CatEvent, CatMoment, CatNameForm, CatScene, Enforcer, Glance, Notice,
    NoticeKind, Onboarding, OnboardingJournal, OnboardingMarker, OnboardingStep, OpenerForm,
    Progress, ServiceStatus, ServiceWatch, SettingsForm, SignInForm, SocketEnforcer, Stage,
    StageState, TryIt, TryItPhase, WorkdaysForm, LEARN,
};
use cloister_enforcer::ipc::{Request, Response};
use cloister_sync::{Device, LoopbackRedirect, Pkce};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::state::{Cloister, CloisterHandle};
use crate::theme::{depth, radius, space, Palette, PaletteExt, Type, SANS};
use crate::ui;

/// How long a sign-in link stays worth waiting for.
const LINK_WAIT: Duration = Duration::from_secs(15 * 60);

/// How long the Service's ✓ stays before the walk moves on, so it is seen.
const TICK_HOLD: Duration = Duration::from_millis(900);

/// Set once onboarding finishes in this run, so `CLOISTER_ONBOARDING=always` doesn't open it
/// again in place of the main window.
static FINISHED: AtomicBool = AtomicBool::new(false);

/// Whether onboarding should open instead of the main window.
pub fn wanted() -> bool {
    if FINISHED.load(Ordering::Relaxed) {
        return false;
    }
    match std::env::var("CLOISTER_ONBOARDING").as_deref() {
        Ok("off") => false,
        Ok("always") => true,
        _ => !OnboardingMarker::from_env().is_done(),
    }
}

/// Open onboarding over the whole primary display.
pub fn open(cx: &mut App) {
    let Some(display) = cx
        .primary_display()
        .or_else(|| cx.displays().into_iter().next())
    else {
        eprintln!("cloister-app: no display to open onboarding on");
        return;
    };
    let options = WindowOptions {
        // Not a pop-up and no kiosk lock: you can leave, and come back to the same step.
        kind: WindowKind::Normal,
        focus: true,
        ..crate::ritual::covering(display.as_ref())
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        // Where the OS has no way to place a window over everything (Linux), ask once.
        if cfg!(target_os = "linux") && !window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        cx.new(|cx| OnboardingView::new(window, cx))
    });
    if let Err(e) = opened {
        eprintln!("cloister-app: opening onboarding failed: {e}");
    }
    cx.activate(true);
}

pub struct OnboardingView {
    flow: Onboarding,
    /// Finished steps and the opener's answers, kept across quitting.
    journal: OnboardingJournal,
    opener: OpenerForm,
    /// This Device's account (None without a configured backend).
    device: Option<Device>,
    sign_in: SignInForm,
    sent: bool,
    workdays: WorkdaysForm,
    /// The Service, watched while its step shows.
    service: ServiceWatch,
    notice: Option<Notice>,
    email: Entity<InputState>,
    code: Entity<InputState>,
    start: Entity<InputState>,
    shutdown: Entity<InputState>,
    /// Your Cat's name (optional).
    cat: CatNameForm,
    cat_name: Entity<InputState>,
    /// The Cat on the naming step: it perks up when you reach for Continue (#51).
    companion: CatCompanion,
    /// Try it's 1-minute Block.
    try_it: TryIt,
    /// The 1-minute Block is being started.
    starting: bool,
    _task: Option<Task<()>>,
    _link: Option<Task<()>>,
    _watch: Option<Task<()>>,
    _watch_try_it: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl OnboardingView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| InputState::new(window, cx).placeholder("you@example.com"));
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("123456"));
        let workdays = WorkdaysForm::local();
        let start = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("09:00");
            s.set_value(workdays.workday_start.clone(), window, cx);
            s
        });
        let shutdown = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("17:00");
            s.set_value(workdays.shutdown_time.clone(), window, cx);
            s
        });
        let cat_name = cx.new(|cx| InputState::new(window, cx).placeholder("Pumpkin"));
        let subscriptions = vec![
            cx.subscribe_in(&cat_name, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    this.cat.name = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&email, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    this.sign_in.email = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&code, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    this.sign_in.code = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&start, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    this.workdays.workday_start = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&shutdown, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    this.workdays.shutdown_time = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
        ];
        // `always` is for looking at onboarding again: from the start, journal untouched.
        let fresh = std::env::var("CLOISTER_ONBOARDING").as_deref() == Ok("always");
        let journal = if fresh {
            OnboardingJournal::default()
        } else {
            OnboardingJournal::load(&OnboardingJournal::path_from_env())
        };
        let try_it = TryIt::resume(
            OpenerForm::from_journal(&journal).example_site(),
            journal.try_block.clone(),
        );
        let mut this = OnboardingView {
            flow: Onboarding::new(),
            opener: OpenerForm::from_journal(&journal),
            journal,
            device: open_account(),
            sign_in: SignInForm::default(),
            sent: false,
            workdays,
            service: ServiceWatch::new(service_running()),
            notice: None,
            email,
            code,
            start,
            shutdown,
            cat: CatNameForm::open(&cloister_sync::Cat::default()),
            cat_name,
            companion: CatCompanion::new(CatArt::Waking),
            try_it,
            starting: false,
            _task: None,
            _link: None,
            _watch: None,
            _watch_try_it: None,
            _subscriptions: subscriptions,
        };
        this.flow = Onboarding::resume(&this.progress());
        if let Ok(wanted) = std::env::var("CLOISTER_ONBOARDING_STEP") {
            let name = |s: OnboardingStep| match s {
                OnboardingStep::Opener => "opener".to_string(),
                OnboardingStep::Learn(n) => format!("learn-{}", n + 1),
                OnboardingStep::SignIn => "sign-in".into(),
                OnboardingStep::Service => "service".into(),
                OnboardingStep::Workdays => "workdays".into(),
                OnboardingStep::CatName => "cat-name".into(),
                OnboardingStep::TryIt => "try-it".into(),
            };
            let mut flow = Onboarding::new();
            while name(flow.step()) != wanted {
                if flow.next(&Progress::default()).is_none() {
                    flow = Onboarding::new();
                    break;
                }
            }
            this.flow = flow;
        }
        if this.flow.step() == OnboardingStep::TryIt && this.try_it.block_id().is_some() {
            // Reopened mid-minute (or after it): carry on with the same Block.
            this.watch_try_it(cx);
        }
        this.apply_pulls();
        this._watch = Some(Self::watch_service(cx));
        this
    }

    fn progress(&self) -> Progress {
        let signed_in = self.device.as_ref().is_some_and(Device::is_signed_in);
        Progress {
            signed_in,
            service_running: self.service.is_running(),
            settings_set: signed_in
                && self
                    .device
                    .as_ref()
                    .and_then(|d| d.state().ok())
                    .is_some_and(|s| s.settings_since.is_some()),
            finished: self.journal.finished.clone(),
            no_backend: self.device.is_none(),
        }
    }

    fn save_journal(&self) {
        if std::env::var("CLOISTER_ONBOARDING").as_deref() == Ok("always") {
            return;
        }
        if let Err(e) = self.journal.save(&OnboardingJournal::path_from_env()) {
            eprintln!("cloister-app: remembering onboarding's progress failed: {e}");
        }
    }

    /// Send the opener's answers to the account once signed in (they wait in the journal till
    /// then). Not sent yet stays in the journal and is tried again at the next step, and after
    /// onboarding by the main window (`state::send_pending_pulls`).
    fn apply_pulls(&mut self) {
        if !self.journal.has_pending_pulls() {
            return;
        }
        let Some(device) = self.device.clone().filter(Device::is_signed_in) else {
            return;
        };
        match self.journal.send_pulls(&AccountRules(device)) {
            Ok(_) => self.save_journal(),
            Err(notice) => self.notice = Some(notice),
        }
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        self.service.seen(service_running());
        if !self.flow.can_continue(&self.progress()) {
            // No skip: sign-in and the Service move on by themselves once done.
            return;
        }
        if self.flow.step() == OnboardingStep::Opener {
            if !self.opener.can_continue() {
                return;
            }
            if self.journal.pulls.as_ref() != Some(self.opener.ticked()) {
                self.journal.pulls = Some(self.opener.ticked().clone());
                self.journal.pulls_applied = false;
            }
        }
        if self.flow.step() == OnboardingStep::Workdays && !self.save_settings() {
            cx.notify();
            return;
        }
        if self.flow.step() == OnboardingStep::CatName && !self.save_cat_name() {
            cx.notify();
            return;
        }
        if self.flow.step() == OnboardingStep::TryIt
            && self.try_it.phase(chrono::Utc::now()) != TryItPhase::WellDone
        {
            // Try it ends only once its Block has: "Open Today".
            return;
        }
        self.journal.finish(self.flow.step());
        self.save_journal();
        if self.flow.next(&self.progress()).is_none() {
            return self.finish(window, cx);
        }
        self.apply_pulls();
        cx.notify();
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if self.flow.step() == OnboardingStep::TryIt && !self.try_it.can_go_back(chrono::Utc::now())
        {
            // A Block can't be cancelled: no way back once it has started.
            return;
        }
        self.notice = None;
        self.flow.back();
        cx.notify();
    }

    /// Send the Workdays settings to the account, through the Settings screen's form (so the
    /// weekly Deep Hours target starts at its default too). Whether onboarding may go on.
    fn save_settings(&mut self) -> bool {
        // Checked here first so the notice speaks to this screen's fields.
        if let Err(notice) = self.workdays.command() {
            self.notice = Some(notice);
            return false;
        }
        let Some(device) = self.device.as_ref().filter(|d| d.is_signed_in()) else {
            // Nothing to save to: go on, settings can be set once signed in.
            return true;
        };
        let mut form = SettingsForm::open(device);
        form.set_time_zone(&self.workdays.time_zone);
        for day in 1..=7 {
            if form.is_workday(day) != self.workdays.workdays.contains(&day) {
                form.toggle_workday(day);
            }
        }
        form.set_workday_start(&self.workdays.workday_start);
        form.set_shutdown_time(&self.workdays.shutdown_time);
        let notice = form.save(device);
        let saved = notice.kind == NoticeKind::Recorded;
        if !saved {
            self.notice = Some(notice);
        }
        saved
    }

    /// Name the Cat, if a name was typed (skipping leaves it unnamed). Whether onboarding may
    /// go on: a refusal stays on this step; without an account or a backend it goes on, and
    /// the Cat can be named later on the Cat & Garden page.
    fn save_cat_name(&mut self) -> bool {
        if self.cat.name.trim().is_empty() {
            return true;
        }
        let Some(device) = self.device.as_ref().filter(|d| d.is_signed_in()) else {
            return true;
        };
        let notice = self.cat.save(device);
        let too_long =
            notice.kind == NoticeKind::WhatIsSo && notice.text.starts_with("A Cat's name");
        if too_long {
            self.notice = Some(notice);
        }
        !too_long
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_pulls();
        if let Err(e) = OnboardingMarker::from_env().mark_done() {
            eprintln!("cloister-app: remembering onboarding failed: {e}");
        }
        FINISHED.store(true, Ordering::Relaxed);
        // The account may be new since the app started: start again from it.
        let cloister = cx.new(Cloister::new);
        cx.set_global(CloisterHandle(cloister));
        // Out of full screen and into the ordinary main window.
        window.remove_window();
        cx.defer(super::open_main_window);
    }

    fn quit(&mut self, cx: &mut Context<Self>) {
        self.save_journal();
        cx.quit();
    }

    fn send_link(&mut self, cx: &mut Context<Self>) {
        let Some(device) = self.device.clone() else {
            return;
        };
        let email = self.sign_in.email().to_string();
        let backend = device_backend();
        self.notice = None;
        self._link = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let backend = backend.ok_or("no backend")?;
                    let pkce = Pkce::new();
                    let redirect = LoopbackRedirect::bind().map_err(|e| e.to_string())?;
                    backend
                        .send_magic_link(&email, &redirect.url(), &pkce)
                        .map_err(|e| e.to_string())?;
                    Ok::<_, String>((backend, pkce, redirect))
                })
                .await;
            let (backend, pkce, redirect) = match result {
                Ok(r) => r,
                Err(_) => {
                    let _ = this.update(cx, |this, cx| {
                        this.notice = Some(Notice::what_is_so(
                            "The email didn't go out. Check the connection and try again.",
                        ));
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.sent = true;
                this.notice = Some(Notice::what_is_so(
                    "The email has a link and a 6-digit code. Either signs you in.",
                ));
                cx.notify();
            });
            // The link, clicked in the browser, comes back to the loopback address.
            let signed_in = cx
                .background_executor()
                .spawn(async move {
                    let code = redirect.wait_for_code(LINK_WAIT).ok()?;
                    let session = backend.exchange_code(&code, &pkce).ok()?;
                    device.sign_in(session).ok()
                })
                .await;
            if signed_in.is_some() {
                let _ = this.update_in(cx, |this, window, cx| this.signed_in(window, cx));
            }
        }));
        cx.notify();
    }

    fn verify_code(&mut self, cx: &mut Context<Self>) {
        let (Some(device), Some(backend)) = (self.device.clone(), device_backend()) else {
            return;
        };
        let email = self.sign_in.email().to_string();
        let code = self.sign_in.code.trim().to_string();
        self._task = Some(cx.spawn(async move |this, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move {
                    let session = backend.verify_email_code(&email, &code).ok()?;
                    device.sign_in(session).ok()
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match ok {
                Some(()) => this.signed_in(window, cx),
                None => {
                    this.notice = Some(Notice::what_is_so(
                        "That code didn't sign you in. Codes last one hour.",
                    ));
                    cx.notify();
                }
            });
        }));
    }

    fn signed_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.flow.step() == OnboardingStep::SignIn {
            self._link = None;
            self.next(window, cx);
        }
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        let command = match install_service_command() {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(Notice::what_is_so(format!(
                    "The service can't be installed from here: {e}."
                )));
                cx.notify();
                return;
            }
        };
        self.service.installing();
        self.notice = None;
        self._task = Some(cx.spawn(async move |this, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move {
                    let (program, args) = command;
                    std::process::Command::new(program)
                        .args(args)
                        .status()
                        .is_ok_and(|s| s.success())
                })
                .await;
            // Whether it is running is the watch's to see: the Service takes a moment to answer.
            let _ = this.update(cx, |this, cx| {
                this.notice = this.service.install_ended(ok);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Ask the Service whether it is running every [`ServiceWatch::EVERY`] while its step
    /// shows. The moment it answers, the step shows its ✓, holds it, and moves on.
    fn watch_service(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(ServiceWatch::EVERY).await;
            let Ok(watching) =
                this.update(cx, |this, _| this.flow.step() == OnboardingStep::Service)
            else {
                break;
            };
            if !watching {
                continue;
            }
            let running = cx
                .background_executor()
                .spawn(async { service_running() })
                .await;
            let Ok(ticked) = this.update(cx, |this, cx| {
                let ticked = this.service.seen(running);
                if ticked {
                    this.notice = None;
                    cx.notify();
                }
                ticked
            }) else {
                break;
            };
            if ticked {
                cx.background_executor().timer(TICK_HOLD).await;
                let _ = this.update_in(cx, |this, window, cx| this.service_ticked(window, cx));
            }
        })
    }

    /// The Service step's ✓ has been seen: on to the next step.
    fn service_ticked(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.flow.step() != OnboardingStep::Service {
            return;
        }
        self.journal.finish(OnboardingStep::Service);
        self.save_journal();
        self.flow.advance_when_done(&self.progress());
        self.apply_pulls();
        cx.notify();
    }
}

impl OnboardingView {
    /// Start Try it's 1-minute Block: through the account when signed in (every Device gets
    /// it) and on this Device's Service. Off the main thread: both may be slow.
    fn start_try_it(&mut self, cx: &mut Context<Self>) {
        if self.starting || self.try_it.block_id().is_some() {
            return;
        }
        // The site as ticked now (the opener may have been answered again since).
        let mut try_it = TryIt::new(self.opener.example_site());
        let account = self.device.clone().filter(Device::is_signed_in);
        self.notice = None;
        self.starting = true;
        self._task = Some(cx.spawn(async move |this, cx| {
            let (try_it, started) = cx
                .background_executor()
                .spawn(async move {
                    if let Some(devices) = account.as_ref().and_then(|d| d.devices().ok()) {
                        try_it.set_devices(&devices);
                    }
                    let enforcer = SocketEnforcer::from_env();
                    let started = try_it.start(account.map(AccountRules).as_ref(), &enforcer);
                    (try_it, started)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.starting = false;
                match started {
                    Ok(()) => {
                        this.journal.try_block = try_it.block_id().map(String::from);
                        this.try_it = try_it;
                        this.save_journal();
                        this.watch_try_it(cx);
                    }
                    Err(notice) => this.notice = Some(notice),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Ask the Service how the Block stands every [`TryIt::EVERY`]: the moment it confirms the
    /// site is filtered, the ✓ shows and the site opens in the browser; when the Block ends,
    /// "Well done!" and the Cat wakes.
    fn watch_try_it(&mut self, cx: &mut Context<Self>) {
        let account = self.device.clone().filter(Device::is_signed_in);
        self._watch_try_it = Some(cx.spawn(async move |this, cx| loop {
            let Ok(try_it) = this.update(cx, |this, _| this.try_it.clone()) else {
                break;
            };
            let account = account.clone();
            let (try_it, ticked) = cx
                .background_executor()
                .spawn(async move {
                    let mut try_it = try_it;
                    // Reopened: the account knows when the Block ends, even if this Device's
                    // service never had it.
                    if !try_it.knows_end() {
                        try_it.recall(account.map(AccountRules).as_ref(), chrono::Utc::now());
                    }
                    let ticked = try_it.check(&SocketEnforcer::from_env(), chrono::Utc::now());
                    (try_it, ticked)
                })
                .await;
            let done = try_it.phase(chrono::Utc::now()) == TryItPhase::WellDone;
            let alive = this.update(cx, |this, cx| {
                if ticked {
                    cx.open_url(&try_it.url());
                }
                this.try_it = try_it;
                if done {
                    // The waking reaction (#51): it wakes, stretches, then settles.
                    this.companion
                        .react(CatEvent::DeepSessionEnded, cat_moment(), Instant::now());
                }
                cx.notify();
            });
            if alive.is_err() || done {
                break;
            }
            cx.background_executor().timer(TryIt::EVERY).await;
        }));
    }

    /// Try it: the words and the one button on the left; the live browser, then the Cat, on
    /// the right.
    fn render_try_it(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let now = chrono::Utc::now();
        let phase = self.try_it.phase(now);
        let words = self.try_it.words(now);
        let left = self::words(p, None, &words.title, &words.body)
            .children(
                words
                    .others
                    .map(|others| Type::Body.apply(div()).text_color(p.ink_2).child(others)),
            )
            .children(
                words
                    .status
                    .map(|status| Type::Label.apply(div()).text_color(p.ink_2).child(status)),
            );
        let right = match phase {
            TryItPhase::WellDone => {
                let mut cat = cloister_sync::Cat::default();
                let typed = self.cat.name.trim();
                if !typed.is_empty() {
                    cat.name = Some(typed.to_string());
                }
                self.companion
                    .set_resting(cat_view(CatScene::Ended, &cat).art);
                let frame = self.companion.frame(cat_moment(), Instant::now());
                let view = posed_cat_view(&cat, frame.art);
                // The name under it only when it has one: no "Unnamed" at the reward.
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::S6)
                    .child(crate::cat::companion(
                        p,
                        &view,
                        frame,
                        160.,
                        "onboarding-well-done",
                    ))
                    .when(!typed.is_empty(), |d| {
                        d.child(Type::Title.apply(div()).child(typed.to_string()))
                    })
            }
            TryItPhase::Ready => div().child(scenes::try_it_browser(
                p,
                &self.opener.example_site(),
                false,
                false,
                1.,
            )),
            TryItPhase::Blocking { confirmed, .. } => div().child(scenes::try_it_browser(
                p,
                self.try_it.site(),
                true,
                confirmed,
                self.try_it.left(now),
            )),
        };
        // The words fade in again at each change of phase; the countdown redraws in place.
        let key = match phase {
            TryItPhase::Ready => "try-it-ready",
            TryItPhase::Blocking {
                confirmed: false, ..
            } => "try-it-waiting",
            TryItPhase::Blocking {
                confirmed: true, ..
            } => "try-it-blocked",
            TryItPhase::WellDone => "try-it-well-done",
        };
        self.two_panes(key, left, right, p, cx)
    }
}

fn cat_moment() -> CatMoment {
    CatMoment {
        deep_session: false,
        reduce_motion: crate::cat::reduce_motion(),
    }
}

fn service_running() -> bool {
    matches!(
        SocketEnforcer::from_env().send(&Request::Status),
        Ok(Response::Status { .. })
    )
}

fn device_backend() -> Option<cloister_sync::Backend> {
    cloister_sync::Backend::from_env()
}

fn field(p: &Palette, label: &str, input: &Entity<InputState>, width: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::S1)
        .child(
            Type::Label
                .apply(div())
                .text_color(p.ink_2)
                .child(label.to_string()),
        )
        .child(
            div().w(px(width)).border_b_1().border_color(p.ink).child(
                Type::Body.apply(
                    Input::new(input)
                        .appearance(false)
                        .bordered(false)
                        .h(px(40.))
                        .px_0(),
                ),
            ),
        )
}

/// A step's words: "n of m" where the stage is a sequence, the title in the serif, the body in
/// `ink_2`. The step's controls follow it, `S6` apart.
fn words(p: &Palette, number: Option<(usize, usize)>, title: &str, body: &str) -> Div {
    let text = div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .children(number.map(|(n, of)| {
            Type::Label
                .apply(div())
                .text_color(p.ink_2)
                .child(format!("{n} of {of}"))
        }))
        .child(Type::Display.apply(div()).child(title.to_string()))
        .when(!body.is_empty(), |d| {
            d.child(
                Type::Body
                    .apply(div())
                    .text_color(p.ink_2)
                    .child(body.to_string()),
            )
        });
    div().flex().flex_col().gap(space::S6).child(text)
}

impl Render for OnboardingView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.palette();
        let step = self.flow.step();
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.ground)
            .text_color(p.ink)
            .font_family(SANS)
            .child(self.top_bar(&p, cx));
        if step == OnboardingStep::TryIt {
            return root.child(self.render_try_it(&p, cx));
        }
        if let OnboardingStep::Learn(n) = step {
            return root.child(self.render_learn(n, &p, cx));
        }
        if step.stage() == Stage::SetUp {
            return root.child(self.render_set_up(step, &p, cx));
        }

        // The opener: one column, a question.
        let content = self.render_opener(&p, cx);
        root.child(
            div().flex_1().min_h_0().flex().justify_center().child(
                div()
                    .id("onboarding")
                    .overflow_y_scroll()
                    .w_full()
                    .max_w(px(720.))
                    .px(space::S12)
                    .py(space::S16)
                    .flex()
                    .flex_col()
                    .gap(px(36.))
                    .child(ui::fade_in(
                        SharedString::from(format!("{step:?}")),
                        content,
                    ))
                    .children(self.notice.as_ref().map(|n| ui::notice(&p, n)))
                    .child(self.nav(&p, cx)),
            ),
        )
    }
}

impl OnboardingView {
    /// The wordmark, the stage strip and Quit. No skip.
    fn top_bar(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let stages = self.flow.stages();
        let strip = stages.iter().enumerate().fold(
            div().flex().items_center().gap(space::S3),
            |strip, (i, (stage, state))| {
                let strip = if i > 0 {
                    strip.child(div().w(space::S8).h(px(1.)).bg(p.line))
                } else {
                    strip
                };
                strip.child(stage_label(p, *stage, *state))
            },
        );
        div()
            .flex_none()
            .px(space::S8)
            .py(space::S6)
            .flex()
            .items_center()
            .justify_between()
            .child(div().flex_1().child(ui::wordmark(p, 22.)))
            .child(strip)
            .child(div().flex_1().flex().justify_end().child(controls::quiet(
                p,
                "quit",
                "Quit",
                cx,
                cx.listener(|this, _, _, cx| this.quit(cx)),
            )))
    }

    /// What Continue may pass, without reading the account's settings (drawn every frame).
    fn gate(&self) -> Progress {
        Progress {
            signed_in: self.device.as_ref().is_some_and(Device::is_signed_in),
            service_running: self.service.is_running(),
            no_backend: self.device.is_none(),
            ..Progress::default()
        }
    }

    /// Back and Continue (or Skip, for the Cat's name). Sign-in and the Service have no
    /// Continue until they are done: they move on by themselves.
    fn nav(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let step = self.flow.step();
        if step == OnboardingStep::TryIt {
            return self.try_it_nav(p, cx);
        }
        let show_continue = !step.ticks_itself() || self.flow.can_continue(&self.gate());
        let enabled = step != OnboardingStep::Opener || self.opener.can_continue();
        let label = match step {
            OnboardingStep::CatName if self.cat.name.trim().is_empty() => "Skip",
            _ => "Continue",
        };
        div()
            .flex()
            .justify_between()
            .items_center()
            .child(if step == OnboardingStep::Opener {
                div()
            } else {
                div().child(controls::quiet(
                    p,
                    "back",
                    "Back",
                    cx,
                    cx.listener(|this, _, _, cx| this.back(cx)),
                ))
            })
            .when(show_continue, |d| {
                d.child(
                    controls::primary(
                        p,
                        "continue",
                        label,
                        enabled,
                        cx,
                        cx.listener(|this, _, window, cx| this.next(window, cx)),
                    )
                    // The Cat is in the right pane: it looks left, toward Continue (#51).
                    .button(|b| {
                        b.on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                            let event = if *hovered {
                                CatEvent::HoverMainButton(Glance::Left)
                            } else {
                                CatEvent::Idle
                            };
                            if this.companion.react(event, cat_moment(), Instant::now()) {
                                cx.notify();
                            }
                        }))
                    }),
                )
            })
    }

    /// Try it's one way on: "Start a 1-minute Block" (with Back) before the Block, nothing
    /// during it (it can't be cancelled), "Open Today" once it has ended.
    fn try_it_nav(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let starting = self.starting;
        let row = div().flex().justify_between().items_center();
        match self.try_it.phase(chrono::Utc::now()) {
            TryItPhase::Ready => row
                .child(controls::quiet(
                    p,
                    "back",
                    "Back",
                    cx,
                    cx.listener(|this, _, _, cx| this.back(cx)),
                ))
                .child(controls::primary(
                    p,
                    "start-try-it",
                    if starting {
                        "Starting"
                    } else {
                        "Start a 1-minute Block"
                    },
                    !starting,
                    cx,
                    cx.listener(|this, _, _, cx| this.start_try_it(cx)),
                )),
            TryItPhase::Blocking { .. } => row,
            TryItPhase::WellDone => row.child(div()).child(controls::primary(
                p,
                "open-today",
                "Open Today",
                true,
                cx,
                cx.listener(|this, _, window, cx| this.next(window, cx)),
            )),
        }
    }

    /// "What pulls you away?": tick the Distraction Lists that do.
    fn render_opener(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let rows = self.opener.categories().iter().map(|category| {
            let on = self.opener.is_ticked(&category.id);
            let id = category.id.clone();
            // The whole row is gpui-kit's Checkbox (it takes the click and the keyboard), its
            // tick themed from the palette; the title and examples are its children.
            Checkbox::new(SharedString::from(format!("pull-{}", category.id)))
                .checked(on)
                .accessibility_label(category.title.clone())
                .min_h(px(64.))
                .px(space::S3)
                .items_center()
                .gap(space::S4)
                .rounded(radius::CONTROL)
                .border_b_1()
                .border_color(p.line)
                .cursor_pointer()
                .when(on, |d| d.bg(depth(1)))
                .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                    if this.opener.is_ticked(&id) != *checked {
                        this.opener.toggle(&id);
                    }
                    cx.notify();
                }))
                .child(
                    Type::Body
                        .apply(div())
                        .text_color(p.ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(category.title.clone()),
                )
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(format!("{} and more", category.examples.join(", "))),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(space::S6)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(Type::Display.apply(div()).child("What pulls you away?"))
                    .child(Type::Body.apply(div()).text_color(p.ink_2).child(
                        "Tick what you reach for when work gets hard. They stay \
                                 blocked in every Deep Session.",
                    )),
            )
            .child(div().flex().flex_col().children(rows))
            .children(
                self.opener
                    .switched_off_note()
                    .map(|note| Type::Label.apply(div()).text_color(p.ink_2).child(note)),
            )
    }

    /// Two panes: the words, any notice and Back/Continue on the left; a picture on the right
    /// (a Learn scene, or a Set up step's mirror). `key` fades the words in when the step
    /// changes; the right pane redraws in place.
    fn two_panes(
        &self,
        key: &str,
        left: Div,
        right: Div,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                div()
                    .w(relative(0.44))
                    .h_full()
                    .px(space::S16)
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(440.))
                            .flex()
                            .flex_col()
                            .gap(px(36.))
                            .child(ui::fade_in(
                                SharedString::from(format!("words-{key}")),
                                left,
                            ))
                            .children(self.notice.as_ref().map(|notice| ui::notice(p, notice)))
                            .child(self.nav(p, cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .bg(p.sunk)
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(space::S8)
                    .child(ui::fade_in(
                        SharedString::from(format!("picture-{key}")),
                        right,
                    )),
            )
    }

    /// A Learn step: its words on the left, its scene on the right.
    fn render_learn(&self, n: usize, p: &Palette, cx: &mut Context<Self>) -> Div {
        let step = LEARN[n];
        let left = words(p, OnboardingStep::Learn(n).number(), step.title, step.body);
        let right = div().child(scenes::scene(p, step.scene, &self.opener.example_site()));
        self.two_panes(&format!("learn-{n}"), left, right, p, cx)
    }

    /// A Set up step: its words and controls on the left, its live mirror on the right.
    fn render_set_up(&mut self, step: OnboardingStep, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (left, right) = match step {
            OnboardingStep::SignIn => (self.render_sign_in(p, cx), mirrors::devices(p)),
            OnboardingStep::Service => (
                self.render_service(p, cx),
                mirrors::service(p, self.service.status()),
            ),
            OnboardingStep::Workdays => (
                self.render_workdays(p, cx),
                mirrors::week(p, &self.workdays),
            ),
            _ => (self.render_cat_name(p), self.cat_mirror(p)),
        };
        self.two_panes(&format!("{step:?}"), left, right, p, cx)
    }

    fn render_sign_in(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut column = words(
            p,
            OnboardingStep::SignIn.number(),
            "One account, every Device.",
            "A Block started here reaches your other Devices in seconds. No password: we email \
             you a link and a code.",
        );
        if self.device.is_none() {
            return column.child(ui::notice(
                p,
                &Notice::what_is_so(
                    "This build has no backend configured (CLOISTER_API_URL, CLOISTER_ANON_KEY). \
                     Cloister works on this computer alone until it has one.",
                ),
            ));
        }
        column = column.child(field(p, "Email", &self.email, 360.)).child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S3)
                .child(controls::primary(
                    p,
                    "send-link",
                    if self.sent {
                        "Send another email"
                    } else {
                        "Send sign-in email"
                    },
                    self.sign_in.can_send(),
                    cx,
                    cx.listener(|this, _, _, cx| this.send_link(cx)),
                ))
                .child(controls::quiet(
                    p,
                    "google",
                    "Continue with Google",
                    cx,
                    cx.listener(|this, _, _, cx| this.google(cx)),
                )),
        );
        if self.sent {
            column = column.child(
                div()
                    .flex()
                    .items_end()
                    .gap(space::S4)
                    .child(field(p, "6-digit code", &self.code, 160.))
                    .child(controls::primary(
                        p,
                        "verify",
                        "Sign in",
                        self.sign_in.can_verify(),
                        cx,
                        cx.listener(|this, _, _, cx| this.verify_code(cx)),
                    )),
            );
        }
        column
    }

    /// Google sign-in: opens the browser; the answer comes back to a loopback address, as
    /// the email link does.
    fn google(&mut self, cx: &mut Context<Self>) {
        let (Some(device), Some(backend)) = (self.device.clone(), device_backend()) else {
            return;
        };
        let pkce = Pkce::new();
        let Ok(redirect) = LoopbackRedirect::bind() else {
            self.notice = Some(Notice::what_is_so("Google sign-in couldn't start."));
            cx.notify();
            return;
        };
        cx.open_url(&backend.google_sign_in_url(&redirect.url(), &pkce));
        self._link = Some(cx.spawn(async move |this, cx| {
            let signed_in = cx
                .background_executor()
                .spawn(async move {
                    let code = redirect.wait_for_code(LINK_WAIT).ok()?;
                    let session = backend.exchange_code(&code, &pkce).ok()?;
                    device.sign_in(session).ok()
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match signed_in {
                Some(()) => this.signed_in(window, cx),
                None => {
                    this.notice = Some(Notice::what_is_so("Google sign-in didn't complete."));
                    cx.notify();
                }
            });
        }));
    }

    /// The Service: one button, and no Continue: the mirror ticks and the walk moves on.
    fn render_service(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let what = match std::env::consts::OS {
            "macos" => "macOS asks for your password once",
            "windows" => "Windows asks once (User Account Control)",
            _ => "Your system asks for your password once",
        };
        let status = self.service.status();
        words(
            p,
            OnboardingStep::Service.number(),
            "Blocks hold when the app is closed.",
            &format!(
                "A small background Service enforces Blocks, Evening Lockdown and the Shutdown \
                 Ritual, even after quitting the app or restarting. Installing it needs an \
                 administrator: {what}. This step moves on by itself once it runs."
            ),
        )
        .when(status != ServiceStatus::Running, |d| {
            d.child(div().flex().child(controls::primary(
                p,
                "install",
                if status == ServiceStatus::Installing {
                    "Installing"
                } else {
                    "Install the Service"
                },
                self.service.can_install(),
                cx,
                cx.listener(|this, _, _, cx| this.install(cx)),
            )))
        })
    }

    fn render_workdays(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let days = (1..=7u8).map(|day| {
            controls::toggle(
                p,
                SharedString::from(format!("day-{day}")),
                day_name(day),
                self.workdays.workdays.contains(&day),
                cx,
                cx.listener(move |this, _, _, cx| {
                    this.workdays.toggle(day);
                    cx.notify();
                }),
            )
        });
        words(
            p,
            OnboardingStep::Workdays.number(),
            "When work happens, and when it stops.",
            "At Shutdown Time the Shutdown Ritual begins and Evening Lockdown closes work tools \
             until Workday Start. Days that aren't Workdays are Rest Days.",
        )
        .child(div().flex().flex_wrap().gap(space::S2).children(days))
        .child(
            div()
                .flex()
                .gap(space::S8)
                .child(field(p, "Workday Start", &self.start, 120.))
                .child(field(p, "Shutdown Time", &self.shutdown, 120.)),
        )
        .child(Type::Label.apply(div()).text_color(p.ink_2).child(format!(
            "{} Times are in {}. Later, anything looser takes effect the next day.",
            self.workdays.summary(),
            self.workdays.time_zone
        )))
    }

    /// The Cat called what you typed, posed by its companion: it perks up when you reach for
    /// Continue (#51).
    fn cat_mirror(&mut self, p: &Palette) -> Div {
        let mut cat = cloister_sync::Cat::default();
        let typed = self.cat.name.trim();
        if !typed.is_empty() {
            cat.name = Some(typed.to_string());
        }
        self.companion
            .set_resting(cat_view(CatScene::Ended, &cat).art);
        let frame = self.companion.frame(cat_moment(), Instant::now());
        let view = posed_cat_view(&cat, frame.art);
        mirrors::cat(
            p,
            crate::cat::companion(p, &view, frame, 160., "onboarding"),
            typed,
        )
    }

    /// Your Cat's name: optional, so Continue reads "Skip" while it is empty.
    fn render_cat_name(&self, p: &Palette) -> Div {
        words(
            p,
            OnboardingStep::CatName.number(),
            "Name your Cat.",
            "Your Cat lives in your Garden, which grows with every Deep Hour. It keeps you \
             company, and it never minds a bad day. You can skip this and name it later.",
        )
        .child(field(p, "Its name", &self.cat_name, 360.))
    }
}

/// One stage in the strip: done (ticked), current (underlined) or ahead (quiet).
fn stage_label(p: &Palette, stage: Stage, state: StageState) -> Div {
    let label = Type::Label.apply(div()).child(stage.label());
    let label = match state {
        StageState::Done => label.text_color(p.ink_2),
        StageState::Current => label
            .text_color(p.ink)
            .font_weight(FontWeight::SEMIBOLD)
            .border_b_2()
            .border_color(depth(4)),
        StageState::Ahead => label.text_color(p.ink_3),
    };
    div()
        .flex()
        .items_center()
        .gap(space::S2)
        .when(state == StageState::Done, |d| {
            d.child(ui::check_square(p, true))
        })
        .child(label)
}
