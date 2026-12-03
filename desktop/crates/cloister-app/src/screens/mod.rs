//! The main window. One view, [`MainView`], draws where the app model's [`Navigation`] is:
//! Today (the day and its plan, or after Shutdown Time the next Workday's; the running Deep
//! Session takes it over; its plan opens in the Day Plan editor, and Begin opens the Begin
//! dialog over it),
//! the Schedule (your repeating week), the Weekly Review, the Garden, the cloister (or a
//! Friend's shared Garden opened
//! from it), or Settings on one of its tabs (Workday, Blocking, Cloister, Cat & Garden,
//! Devices & Account). A celebration, when one is owed, plays over whichever is showing.
//!
//! To add a screen: add it to the model first (see `cloister_app_model::Navigation`'s docs),
//! then a module here with a `render` function taking `&mut MainView` (or a separate `Render`
//! entity if it owns inputs), drawn in `MainView::render`'s match. What a screen loads when
//! it opens goes in `MainView::navigate`. A Settings tab's content goes in the
//! `Screen::Settings` arm, wrapped by `settings::tabbed`.

mod begin;
mod blocklists;
mod cat_garden;
mod cloister;
mod cloister_settings;
pub(crate) mod day_plan;
mod devices;
mod friend_garden;
pub(crate) mod garden;
mod onboarding;
mod rating;
mod schedule;
mod session;
mod settings;
mod sidebar;
mod today;
pub(crate) mod weekly_review;

pub(crate) use begin::quiet_button;

use std::time::{Duration, Instant};

use chrono::Utc;
use cloister_app_model::{
    cat_view, posed_cat_view, BeginForm, CatArt, CatCompanion, CatEvent, CatMoment, CatNameForm,
    CatScene, Celebration, CelebrationKind, Celebrations, ClockSetting, CloisterScreen,
    CloisterSettings, FriendGarden, GardenScreen, GraphSetting, Hold, InviteHold, Length, Moment,
    Navigation, Notice, Screen, SettingsForm, SettingsSection, Sounds,
};
use cloister_core::EntryKind;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::state::{Cloister, CloisterHandle};
use crate::theme::{space, PaletteExt, SANS};
use crate::ui;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use sidebar::Align;

pub struct MainView {
    cloister: Entity<Cloister>,
    /// The screen picked in the sidebar (a running Deep Session takes over Today), and the
    /// Settings tab. The model decides.
    nav: Navigation,
    /// The site or app being added on the Blocking page (to the default Blocklist).
    entry: Entity<InputState>,
    /// The entry whose "Move to" choices are showing: (Blocklist, kind, entry).
    moving: Option<(String, EntryKind, String)>,
    /// The installed-app picker is open, and its search.
    picking_app: bool,
    app_search: Entity<InputState>,
    /// A site or app for this Block only, in the Begin dialog.
    extra: Entity<InputState>,
    /// The Quit-Social Block's "can't be undone" confirmation is showing.
    confirm_quit_social: bool,
    /// The Day Plan editor, opened from Today (kept while the window lives).
    day_plan: Option<Entity<day_plan::DayPlanView>>,
    /// Today shows the Day Plan editor instead of the day (until "Back to Today").
    editing_plan: bool,
    /// The Begin dialog is open over Today.
    beginning: bool,
    /// The Begin dialog's "More" (extras for this Block only, the Quit-Social Block) is open.
    more_open: bool,
    /// The Schedule screen while it is open (reopened each time it is shown).
    schedule: Option<(Entity<schedule::ScheduleView>, Subscription)>,
    /// The Settings form while that screen is open (reopened each time it is shown).
    settings: Option<SettingsForm>,
    settings_time_zone: Entity<InputState>,
    settings_notice: Option<Notice>,
    /// The Cloister screen: the backend's view of your cloister, and its two fields.
    cloister_screen: CloisterScreen,
    /// The read count of the shared cloister view this window last took.
    cloister_seen: u64,
    cloister_name: Entity<InputState>,
    cloister_code: Entity<InputState>,
    /// The Garden screen: the backend's last Garden (and your Cat).
    garden_screen: GardenScreen,
    /// What this Device has celebrated, and the celebration playing now.
    celebrations: Celebrations,
    celebrating: Option<Celebration>,
    celebration_focus: FocusHandle,
    /// Whether celebrations sound on this Device (the switch on the Cat & Garden page).
    sounds: Sounds,
    /// 12- or 24-hour time on this Device (the switch on the Workday page).
    clock: ClockSetting,
    /// The period Today's graph shows on this Device (its Week · Month · Year switch).
    graph_period: GraphSetting,
    /// The running Block and whether a Depth Rating was owed, as last seen: a change means a
    /// Block just ended or was rated, and a celebration may be owed.
    seen: (Option<String>, bool),
    /// The Cat & Garden page: the name field and its form.
    cat_name: Entity<InputState>,
    cat_form: Option<CatNameForm>,
    cat_notice: Option<Notice>,
    /// Your Cat as it keeps you company: the sidebar's, the running Deep Session's and the
    /// celebration's (Begin settles it, a Deep Session's end wakes it). The model decides.
    cat: CatCompanion,
    /// Biscuit's tile on Today: their line, their clicks, Begin hovered.
    biscuit: today::Biscuit,
    /// What on Today is arriving or changing (#68): counting figures, folding Loose Ends, the
    /// now tick gliding.
    today_motion: cloister_app_model::TodayMotion,
    /// The Garden sharing switch, and whose names on the Cloister screen open a Garden.
    cloister_settings: CloisterSettings,
    /// A Friend's shared Garden opened from their name; shown over the Cloister screen.
    friend_garden: Option<FriendGarden>,
    form: BeginForm,
    intent: Entity<InputState>,
    custom: Entity<InputState>,
    /// The last text the custom length field held that was allowed.
    custom_text: String,
    hold: Hold,
    hold_focus: FocusHandle,
    _hold_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl MainView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cloister = cx.global::<CloisterHandle>().0.clone();
        let intent = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Draft the methods section, start to finish.")
        });
        let custom = cx.new(|cx| InputState::new(window, cx).placeholder("75"));
        let entry = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Paste a link, or type example.com or Discord")
        });
        let app_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search your apps"));
        let extra = cx.new(|cx| InputState::new(window, cx).placeholder("example.com or Steam"));
        let settings_time_zone =
            cx.new(|cx| InputState::new(window, cx).placeholder("Europe/Paris"));
        let cloister_name = cx.new(|cx| InputState::new(window, cx).placeholder("Your name"));
        let cloister_code =
            cx.new(|cx| InputState::new(window, cx).placeholder("Invite code or link"));
        let cat_name = cx.new(|cx| InputState::new(window, cx).placeholder("Your Cat's name"));
        let subscriptions = vec![
            cx.observe_in(&cloister, window, |this, _, window, cx| {
                this.watch_for_celebrations(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&cat_name, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    let name = state.read(cx).value().to_string();
                    if let Some(form) = this.cat_form.as_mut() {
                        form.name = name;
                    }
                }
            }),
            cx.subscribe_in(&app_search, window, |_, _, event, _, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&settings_time_zone, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    let tz = state.read(cx).value().to_string();
                    if let Some(f) = this.settings.as_mut() {
                        f.set_time_zone(&tz);
                    }
                    cx.notify();
                }
            }),
            cx.subscribe_in(&intent, window, |this, state, event, _, cx| {
                if let InputEvent::Change = event {
                    this.form.intent = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&custom, window, |this, state, event, window, cx| {
                if let InputEvent::Change = event {
                    let text = state.read(cx).value().to_string();
                    if BeginForm::custom_input_allowed(&text) {
                        this.custom_text = text.clone();
                        if !text.is_empty() || matches!(this.form.length, Length::Custom(_)) {
                            this.form.length = Length::Custom(text);
                        }
                    } else {
                        // Over 24 hours (or not a number) can't be entered at all.
                        let previous = this.custom_text.clone();
                        state.update(cx, |s, cx| s.set_value(previous, window, cx));
                    }
                    cx.notify();
                }
            }),
        ];
        intent.update(cx, |s, cx| s.focus(window, cx));
        // Opening: a celebration owed by work on another Device plays now.
        cx.defer_in(window, |this, window, cx| {
            this.check_celebrations(window, cx)
        });
        MainView {
            cloister,
            // Opening on another screen helps screenshots and manual checks.
            nav: Navigation::opening(&std::env::var("CLOISTER_SCREEN").unwrap_or_default()),
            entry,
            moving: None,
            picking_app: false,
            app_search,
            extra,
            confirm_quit_social: false,
            day_plan: None,
            editing_plan: false,
            beginning: false,
            more_open: false,
            schedule: None,
            settings: None,
            settings_time_zone,
            settings_notice: None,
            cloister_screen: CloisterScreen::default(),
            cloister_seen: 0,
            cloister_name,
            cloister_code,
            garden_screen: GardenScreen::default(),
            celebrations: Celebrations::from_env(),
            celebrating: None,
            celebration_focus: cx.focus_handle(),
            sounds: Sounds::from_env(),
            clock: ClockSetting::from_env(),
            graph_period: GraphSetting::from_env(),
            seen: (None, false),
            cat_name,
            cat_form: None,
            cat_notice: None,
            cat: CatCompanion::new(CatArt::Idle),
            biscuit: today::Biscuit::default(),
            today_motion: Default::default(),
            cloister_settings: CloisterSettings::default(),
            friend_garden: None,
            form: BeginForm::default(),
            intent,
            custom,
            custom_text: String::new(),
            hold: Hold::default(),
            hold_focus: cx.focus_handle(),
            _hold_task: None,
            _subscriptions: subscriptions,
        }
    }

    fn choose_preset(&mut self, minutes: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.form.length = Length::Preset(minutes);
        self.custom_text.clear();
        self.custom.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    /// Show a sidebar screen (Settings reopens on the tab you left).
    pub(crate) fn show(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        let mut nav = self.nav;
        nav.show(screen);
        self.navigate(nav, window, cx);
    }

    /// Show Settings on `section`.
    pub(crate) fn show_tab(
        &mut self,
        section: SettingsSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut nav = self.nav;
        nav.show_tab(section);
        self.navigate(nav, window, cx);
    }

    /// Go to `nav`, loading what that screen or tab shows.
    fn navigate(&mut self, nav: Navigation, window: &mut Window, cx: &mut Context<Self>) {
        self.nav = nav;
        // A main button it was looking at may be gone.
        self.cat_event(CatEvent::Idle, cx);
        let screen = nav.screen();
        let tab = nav.settings_tab();
        self.editing_plan = false;
        self.close_begin(window, cx);
        self.schedule = None;
        if screen == Screen::Schedule {
            self.open_schedule(window, cx);
        }
        if tab == Some(SettingsSection::Workday) {
            self.settings = None;
            self.settings_notice = None;
            if let Some(device) = self.cloister.read(cx).signed_in_device() {
                let form = SettingsForm::open(device);
                let tz = form.time_zone().to_string();
                self.settings_time_zone
                    .update(cx, |s, cx| s.set_value(tz, window, cx));
                self.settings = Some(form);
            }
        }
        if tab == Some(SettingsSection::CatAndGarden) {
            self.cat_notice = None;
            if let Some(device) = self.cloister.read(cx).signed_in_device().cloned() {
                self.garden_screen.refresh(&device);
                let form = CatNameForm::open(&self.garden_screen.garden().cat);
                let name = form.name.clone();
                self.cat_name
                    .update(cx, |s, cx| s.set_value(name, window, cx));
                self.cat_form = Some(form);
            }
        }
        if matches!(screen, Screen::Garden | Screen::WeeklyReview) {
            // Refreshes the Garden; the Weekly Review's look back may be owed.
            self.check_celebrations(window, cx);
        }
        self.friend_garden = None;
        if screen == Screen::Cloister || tab == Some(SettingsSection::Cloister) {
            self.cloister_settings.notice = None;
            if let Some(device) = self.cloister.read(cx).signed_in_device().cloned() {
                self.cloister_settings.refresh(&device);
                if screen != Screen::Cloister {
                    self.cloister_screen.refresh(&device);
                }
            }
        }
        if screen == Screen::Cloister {
            self.cloister_screen.notice = None;
            if let Some(device) = self.cloister.read(cx).signed_in_device().cloned() {
                self.cloister_screen.refresh(&device);
                // An invite pasted before signing in, waiting until now.
                let hold = InviteHold::from_env();
                if let Some(token) = hold.held() {
                    if self.cloister_screen.view().cloister.is_none() {
                        self.cloister_screen.look_up(&device, &token);
                    }
                    hold.release();
                }
            }
        }
        self.confirm_quit_social = false;
        self.moving = None;
        self.picking_app = false;
        self.cloister.update(cx, |c, cx| c.dismiss_notice(cx));
    }

    /// The Schedule screen, opened on the account as last synced.
    fn open_schedule(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<schedule::ScheduleView> {
        let device = self.cloister.read(cx).signed_in_device().cloned();
        let view = cx.new(|cx| schedule::ScheduleView::new(device, window, cx));
        // Its "Settings ▸ Workday" link.
        let open_workday = cx.subscribe_in(
            &view,
            window,
            |this, _, _: &schedule::OpenWorkday, window, cx| {
                this.show_tab(SettingsSection::Workday, window, cx)
            },
        );
        self.schedule = Some((view.clone(), open_workday));
        view
    }

    /// What is going on around the Cat now.
    fn cat_moment(&self, cx: &App) -> CatMoment {
        let deep_session = self.cloister.read(cx).view().active.is_some_and(|a| a.deep);
        CatMoment {
            deep_session,
            reduce_motion: crate::cat::reduce_motion(),
        }
    }

    /// Tell the Cat what happened; it reacts as the model says.
    pub(crate) fn cat_event(&mut self, event: CatEvent, cx: &mut Context<Self>) {
        let moment = self.cat_moment(cx);
        match event {
            CatEvent::HoverMainButton(_) => self.biscuit.begin_hovered(true),
            CatEvent::Idle => self.biscuit.begin_hovered(false),
            _ => {}
        }
        if self.cat.react(event, moment, Instant::now()) {
            cx.notify();
        }
    }

    /// For a main button's `on_hover`: the Cat perks up and looks toward it while the pointer
    /// is over it. Main buttons are to the right of the sidebar's Cat.
    pub(crate) fn cat_watches(
        cx: &mut Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let view = cx.weak_entity();
        move |hovered: &bool, _: &mut Window, cx: &mut App| {
            let event = if *hovered {
                CatEvent::HoverMainButton(cloister_app_model::Glance::Right)
            } else {
                CatEvent::Idle
            };
            let _ = view.update(cx, |this, cx| this.cat_event(event, cx));
        }
    }

    /// Your Cat at `size` px, as it is now (its resting pose is the Garden's).
    pub(crate) fn cat_figure(&mut self, size: f32, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let garden_cat = self.garden_screen.garden().cat.clone();
        self.cat
            .set_resting(cat_view(CatScene::Garden, &garden_cat).art);
        let frame = self.cat.frame(self.cat_moment(cx), Instant::now());
        let view = posed_cat_view(&garden_cat, frame.art);
        crate::cat::companion(&cx.palette(), &view, frame, size, id)
    }

    fn save_cat_name(&mut self, cx: &mut Context<Self>) {
        let Some(device) = self.cloister.read(cx).signed_in_device().cloned() else {
            return;
        };
        if let Some(form) = self.cat_form.as_mut() {
            self.cat_notice = Some(form.save(&device));
            self.garden_screen.refresh(&device);
        }
        cx.notify();
    }

    /// A Block that just ended, or a Depth Rating just given, may have grown the Garden.
    fn watch_for_celebrations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.cloister.read(cx).view();
        let seen = (
            view.active.as_ref().map(|a| a.block_id.clone()),
            view.rating.is_some(),
        );
        if seen != self.seen {
            let block_ended = self.seen.0.is_some() && seen.0.is_none();
            let rated = self.seen.1 && !seen.1;
            self.seen = seen;
            if block_ended || rated {
                self.check_celebrations(window, cx);
                if self.celebrating.is_none() && block_ended {
                    // Not left asleep: with no celebration (a plain Block, or offline) it still
                    // wakes when the Block ends. A Depth Rating given later isn't an end.
                    self.cat_event_now(CatEvent::DeepSessionEnded, crate::cat::reduce_motion());
                }
            }
        }
    }

    /// Re-read the Garden and play the celebration owed now, if any (the model decides).
    fn check_celebrations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(device) = self.cloister.read(cx).signed_in_device().cloned() else {
            return;
        };
        self.garden_screen.refresh(&device);
        if self.celebrating.is_some() || self.garden_screen.notice.is_some() {
            // Offline: the Garden isn't current, so nothing is decided from it.
            return;
        }
        let view = self.cloister.read(cx).view();
        let now = Utc::now();
        // "Shutdown complete" in the last twelve hours, here or on another Device.
        let ritual_completed = device.state().ok().and_then(|state| {
            state
                .rituals
                .iter()
                .filter(|r| {
                    r.completed_at <= now && now - r.completed_at < chrono::Duration::hours(12)
                })
                .map(|r| r.date)
                .max()
        });
        let weekly_review = (self.nav.screen() == Screen::WeeklyReview).then(|| {
            use chrono::Datelike;
            let today = chrono::Local::now().date_naive();
            today - chrono::Duration::days(i64::from(today.weekday().num_days_from_monday()))
        });
        let moment = Moment {
            block_running: view.active.is_some(),
            rating_pending: view.rating.is_some(),
            ritual_completed,
            weekly_review,
            reduce_motion: crate::cat::reduce_motion(),
        };
        self.celebrating = self.celebrations.owed(&moment, self.garden_screen.garden());
        // It wakes and stretches while the piece arrives; at Shutdown complete it curls up.
        match self.celebrating.as_ref().map(|c| c.kind) {
            Some(CelebrationKind::DeepSessionEnded) => {
                self.cat_event_now(CatEvent::DeepSessionEnded, moment.reduce_motion)
            }
            Some(CelebrationKind::ShutdownComplete) => {
                self.cat_event_now(CatEvent::ShutdownComplete, moment.reduce_motion)
            }
            _ => {}
        }
        if let Some(celebration) = &self.celebrating {
            self.sounds
                .play(celebration, &moment, &crate::sound::Speakers);
            self.celebration_focus.focus(window, cx);
        }
        cx.notify();
    }

    /// One click or one key: the celebration has played on this Device. The next one owed
    /// (a Deep Session ended after a Milestone, say) follows.
    fn dismiss_celebration(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(played) = self.celebrating.take() {
            self.celebrations.played(&played);
            self.check_celebrations(window, cx);
        }
        cx.notify();
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(device) = self.cloister.read(cx).signed_in_device().cloned() else {
            return;
        };
        if let Some(form) = self.settings.as_mut() {
            self.settings_notice = Some(form.save(&device));
        }
        cx.notify();
    }

    /// Open the Day Plan editor on Today (it keeps its Today/Tomorrow switch, and the Day Plan
    /// rules).
    pub(crate) fn edit_plan(
        &mut self,
        day: day_plan::Day,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show(Screen::Today, window, cx);
        self.editing_plan = true;
        let plan = self
            .day_plan
            .get_or_insert_with(|| cx.new(|cx| day_plan::DayPlanView::new(window, cx)))
            .clone();
        plan.update(cx, |plan, cx| plan.show(day, cx));
        cx.notify();
    }

    /// Back from the editor to Today.
    pub(crate) fn back_to_today(&mut self, cx: &mut Context<Self>) {
        self.editing_plan = false;
        cx.notify();
    }

    /// "Begin a Deep Session" on Today: the Begin dialog over Today, with the Intent focused.
    /// "More" starts open when it already holds extras.
    pub(crate) fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.beginning {
            return;
        }
        self.beginning = true;
        self.more_open = self.form.extras_summary().is_some();
        self.confirm_quit_social = false;
        let view = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, cx| match view.upgrade() {
            Some(view) => view.update(cx, |this, cx| begin::dialog(this, dialog, cx)),
            None => dialog,
        });
        self.intent.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// The Begin dialog closed without starting anything (Escape, its close button, or a click
    /// outside it).
    fn begin_dismissed(&mut self, cx: &mut Context<Self>) {
        self.begin_closed(cx);
        self.cat_event(CatEvent::Idle, cx);
    }

    /// Close the Begin dialog, if it is open (a Block began, or Today is no longer showing).
    fn close_begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.beginning {
            self.begin_closed(cx);
            window.close_dialog(cx);
        }
    }

    /// The Begin dialog is closed by Cloister, not the user. Closing it in code doesn't run
    /// its `on_close`, so what a dismissal resets is reset here: the "can't be undone"
    /// confirmation is always given in the opening that begins the Block.
    fn begin_closed(&mut self, cx: &mut Context<Self>) {
        self.beginning = false;
        self.form.dismiss();
        self.confirm_quit_social = false;
        self.release_hold(cx);
    }

    /// "Other" length: the minutes field, focused.
    fn choose_other(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form.choose_other();
        self.custom.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// The way into the Shutdown Ritual from Today: its window, as the ritual launch agent
    /// opens it. It stays only while the ritual is due. Clicking again while it is open
    /// stacks nothing: the new process finds the ritual's single-instance lock held and exits.
    pub(crate) fn open_ritual(&mut self, cx: &mut Context<Self>) {
        let opened = std::env::current_exe()
            .and_then(|exe| std::process::Command::new(exe).arg("--ritual").spawn());
        if let Err(e) = opened {
            eprintln!("cloister-app: opening the Shutdown Ritual failed: {e}");
        }
        cx.notify();
    }

    /// Add what is typed or pasted on the Blocking page to the default Blocklist.
    fn add_entry(&mut self, kind: EntryKind, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.entry.read(cx).value().to_string();
        if input.trim().is_empty() {
            return;
        }
        let added = self
            .cloister
            .update(cx, |c, cx| c.add_entry(None, kind, &input, cx));
        if added {
            self.entry.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    /// Open or close the installed-app picker (opening lists the apps again).
    fn toggle_app_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picking_app = !self.picking_app;
        if self.picking_app {
            self.cloister.update(cx, |c, cx| c.load_installed_apps(cx));
            self.app_search.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// Add what is typed in the Begin dialog's extras field to this Block only.
    fn add_extra(&mut self, kind: EntryKind, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.extra.read(cx).value().to_string();
        if self.form.add_extra(kind, &input) {
            self.extra.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    fn press_hold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.missing().is_some() || self.hold.is_holding() {
            return;
        }
        self.hold.press(Instant::now());
        self._hold_task = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;
            let keep_going = this.update_in(cx, |this, window, cx| {
                let committed = this.hold.poll(Instant::now()).is_some();
                if committed {
                    this.commit(window, cx);
                }
                cx.notify();
                this.hold.is_holding()
            });
            if !matches!(keep_going, Ok(true)) {
                break;
            }
        }));
        cx.notify();
    }

    fn release_hold(&mut self, cx: &mut Context<Self>) {
        self.hold.release();
        self._hold_task = None;
        cx.notify();
    }

    /// The Cat reacts to `event`, outside a Deep Session (one has just ended, or is about to
    /// begin).
    fn cat_event_now(&mut self, event: CatEvent, reduce_motion: bool) {
        let moment = CatMoment {
            deep_session: false,
            reduce_motion,
        };
        self.cat.react(event, moment, Instant::now());
    }

    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.form.clone();
        let started = self.cloister.update(cx, |c, cx| c.begin(&form, cx));
        if started {
            // The running Deep Session takes over Today.
            self.close_begin(window, cx);
            // Begin: it settles down to sleep, before the Deep Session's no-reaction rule.
            self.cat_event_now(CatEvent::BeginPressed, crate::cat::reduce_motion());
            self.form.long_confirmed = false;
            self.form.extra_domains.clear();
            self.form.extra_apps.clear();
        }
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.palette();
        let view = self.cloister.read(cx).view();
        // A Block began some other way (a deep Slot's start), or the workday ended: the Begin
        // dialog has nothing left to begin.
        if self.beginning && (view.active.is_some() || view.ended.is_some()) {
            self.begin_closed(cx);
            window.defer(cx, |window, cx| window.close_dialog(cx));
        }
        let root = div()
            .size_full()
            .bg(p.ground)
            .text_color(p.ink)
            .font_family(SANS);
        let screen = match (self.nav.screen(), view.active.clone()) {
            // Today's plan in the editor; also reached from a running Deep Session.
            (Screen::Today, _) if self.editing_plan => {
                let plan = self
                    .day_plan
                    .get_or_insert_with(|| cx.new(|cx| day_plan::DayPlanView::new(window, cx)))
                    .clone();
                let side = sidebar::render(self, &view, cx);
                // The editor is worked in like the Schedule: centred across, from the top,
                // with "Back to Today" on its column's edge (#55).
                let back = div().px(space::S12).pt(space::S6).flex().child(ui::press(
                    Button::new("back-to-today")
                        .link()
                        .label("Back to Today")
                        .on_click(cx.listener(|this, _, _, cx| this.back_to_today(cx))),
                ));
                root.child(
                    div().size_full().flex().child(side).child(
                        div().flex_1().min_w_0().h_full().child(ui::fade_in(
                            "day-plan",
                            div()
                                .size_full()
                                .max_w(px(1120.))
                                .mx_auto()
                                .flex()
                                .flex_col()
                                .child(back)
                                .child(div().flex_1().min_h_0().child(plan)),
                        )),
                    ),
                )
            }
            // A Block running (a plain one, or a Deep Session that began before Shutdown Time)
            // is the hero until it ends.
            (Screen::Today, Some(active)) => root.child(ui::fade_in(
                SharedString::from(format!("session-{}", active.block_id)),
                session::render(self, &active, &view, window, cx),
            )),
            (Screen::Today, None) => {
                let dog = self.garden_screen.garden().cat.clone();
                let length = self.garden_screen.garden().length;
                let page = self.cloister.read(cx).today_page(dog, length);
                let key = if page.ended.is_some() {
                    "ended"
                } else {
                    "today"
                };
                root.child(today::render(self, &view, &page, key, window, cx))
            }
            (Screen::Settings, _) => {
                let tab = self.nav.tab();
                let content = match tab {
                    SettingsSection::Workday => settings::render(self, cx),
                    SettingsSection::Blocking => blocklists::render(self, window, cx),
                    SettingsSection::Cloister => cloister_settings::render(self, cx),
                    SettingsSection::CatAndGarden => cat_garden::render(self, cx),
                    SettingsSection::DevicesAndAccount => devices::render(self, cx),
                };
                let page = settings::tabbed(self, content, cx);
                root.child(sidebar::with_sidebar(
                    self,
                    &view,
                    SharedString::from(format!("settings-{}", tab.title())),
                    Align::Top,
                    page,
                    cx,
                ))
            }
            (Screen::Schedule, _) => {
                let schedule = match self.schedule.as_ref() {
                    Some((view, _)) => view.clone(),
                    None => self.open_schedule(window, cx),
                };
                root.child(sidebar::with_sidebar(
                    self,
                    &view,
                    "schedule",
                    Align::Top,
                    div().w_full().child(schedule),
                    cx,
                ))
            }
            (Screen::WeeklyReview, _) => {
                let content = weekly_review::render(self, cx);
                root.child(sidebar::with_sidebar(
                    self,
                    &view,
                    "weekly-review",
                    Align::Centre,
                    content,
                    cx,
                ))
            }
            (Screen::Garden, _) => {
                let content = garden::render(self, cx);
                root.child(sidebar::with_sidebar(
                    self,
                    &view,
                    "garden",
                    Align::Centre,
                    content,
                    cx,
                ))
            }
            (Screen::Cloister, _) if self.friend_garden.is_some() => {
                let friend = self.friend_garden.clone().expect("checked");
                let content = friend_garden::render(self, &friend, cx);
                root.child(sidebar::with_sidebar(
                    self,
                    &view,
                    "friend-garden",
                    Align::Centre,
                    content,
                    cx,
                ))
            }
            (Screen::Cloister, _) => {
                let content = cloister::render(self, cx);
                root.child(sidebar::with_sidebar(
                    self,
                    &view,
                    "cloister",
                    Align::Centre,
                    content,
                    cx,
                ))
            }
        };
        // Nothing celebrates while a Block runs (the model says so too).
        let celebrating = self.celebrating.clone().filter(|_| view.active.is_none());
        screen.relative().children(celebrating.map(|c| {
            let cat = self.cat_figure(96., "celebration", cx);
            crate::celebration::layer(&p, self.cloister.read(cx).night(), &c, cat)
                .track_focus(&self.celebration_focus)
                .on_click(cx.listener(|this, _, window, cx| this.dismiss_celebration(window, cx)))
                .on_key_down(
                    cx.listener(|this, _, window, cx| this.dismiss_celebration(window, cx)),
                )
        }))
    }
}

/// Open the main window, or bring it forward if it is already open.
pub fn open_main_window(cx: &mut App) {
    // Any window but the tray's quick add.
    let main = cx
        .windows()
        .into_iter()
        .find(|w| w.downcast::<crate::quick_add::QuickAdd>().is_none());
    if let Some(window) = main {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        cx.activate(true);
        return;
    }
    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(900.), px(640.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Cloister".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    if onboarding::wanted() {
        return onboarding::open(cx);
    }
    if let Err(e) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| {
            let mut view = MainView::new(window, cx);
            // Development aid: `CLOISTER_OPEN=weekly-review|garden|settings|...` opens
            // on that screen, loading it as a click would (names as in `Navigation::opening`).
            if let Ok(name) = std::env::var("CLOISTER_OPEN") {
                view.navigate(Navigation::opening(&name), window, cx);
            }
            view
        })
    }) {
        eprintln!("cloister-app: opening the window failed: {e}");
    }
    cx.activate(true);
}

/// Local time now, for screens that need it.
pub(crate) fn now() -> chrono::DateTime<Utc> {
    Utc::now()
}
