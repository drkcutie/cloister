//! The app's one piece of shared state: [`Cloister`], an entity wrapping the model's
//! [`Today`]. The main window and the menu-bar item both read it; only the enforcement
//! service (over IPC) can change what is enforced.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use chrono::Utc;
use cloister_app_model::{
    devices_view, open_account, shutdown_delay, AccountRules, AppChoice, BeginForm, BellLog,
    Blocklists, BlocklistsView, DelayView, DevicesView, Enforcer, Notice, OnboardingJournal, Rules,
    ServiceRules, SocketEnforcer, Suggestion, SystemApps, Today, TodayPage, View,
};
use cloister_core::EntryKind;
use cloister_sync::{
    CloisterView, Device, DeviceSummary, SyncEvent, SyncHandle, SyncOptions, SyncStatus,
};
use gpui_kit::*;

/// How often the app asks the service for its Blocks. The countdown redraws every second
/// from the server-time offset in between.
const REFRESH: Duration = Duration::from_secs(5);

/// How often the Devices list is re-read from the backend.
const DEVICES_EVERY: Duration = Duration::from_secs(15);

/// How often the cloister view is re-read without a Realtime signal: what changes by the clock
/// alone (a Missed Ritual's Receipt at the next Workday Start, a planned deep Slot, a Bell's
/// window ending) isn't signalled.
const CLOISTER_EVERY: Duration = Duration::from_secs(60);

pub struct Cloister {
    today: Today<SocketEnforcer>,
    /// The last notice to show (a refusal, or what was recorded).
    pub notice: Option<Notice>,
    blocklists: Blocklists<Box<dyn Rules>>,
    /// The last notice from the Blocklists screen.
    pub blocklists_notice: Option<Notice>,
    /// Whether sending onboarding's waiting answers has failed here already (said once; it is
    /// still tried again with every Devices read).
    pulls_noticed: bool,
    /// This Device's account, when the backend is configured and it is signed in.
    account: Option<Device>,
    devices: Vec<DeviceSummary>,
    /// The account's cloister as last read, and how many times it has been read (so a window
    /// can tell it changed). Kept here, not in a window, so a Bell is notified with every
    /// window closed.
    cloister: Option<(u64, CloisterView)>,
    /// The Bells this Device has notified, across restarts.
    bell_log: BellLog,
    sync_events: Option<Receiver<SyncEvent>>,
    _sync: Option<SyncHandle>,
    _ticker: Task<()>,
    /// Whether the app wears Night (Evening Lockdown, Rest Days), and the settle under way.
    night: bool,
    _settle: Option<Task<()>>,
}

/// Send the opener's answers still waiting in onboarding's journal to the account (the model
/// decides whether any wait). The notice when they couldn't be sent; they wait for next time.
fn send_pending_pulls(device: Device) -> Option<Notice> {
    let path = OnboardingJournal::path_from_env();
    let mut journal = OnboardingJournal::load(&path);
    match journal.send_pulls(&AccountRules(device)) {
        Ok(false) => None,
        Ok(true) => {
            if let Err(e) = journal.save(&path) {
                eprintln!("cloister-app: remembering the Distraction Lists were set failed: {e}");
            }
            None
        }
        Err(notice) => Some(notice),
    }
}

/// `CLOISTER_NIGHT=on` wears Night whatever the hour, for screenshots and manual checks.
fn night_forced() -> bool {
    std::env::var("CLOISTER_NIGHT").as_deref() == Ok("on")
}

/// Global handle so the tray and any window can reach the one [`Cloister`].
pub struct CloisterHandle(pub Entity<Cloister>);
impl Global for CloisterHandle {}

impl Cloister {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut today = Today::new(SocketEnforcer::from_env())
            .with_daily_target(cloister_app_model::DailyTarget::from_env().hours());
        today.refresh(Utc::now());
        // Opened at night: already Night, no settle.
        let night = today.view(Utc::now()).night() || night_forced();
        if night {
            crate::theme::use_palette(cx, crate::theme::Palette::night());
        }
        let account = open_account().filter(Device::is_signed_in);
        // Blocklist edits go to the account when signed in (it decides; loosening waits
        // until tomorrow), else to the local service, which only takes tightening edits.
        let rules: Box<dyn Rules> = match &account {
            Some(device) => Box::new(AccountRules(device.clone())),
            None => Box::new(ServiceRules(SocketEnforcer::from_env())),
        };
        let mut blocklists = Blocklists::new(rules).with_installed_apps(Box::new(SystemApps));
        blocklists.refresh();
        let sync_events = account.as_ref().map(Device::events);
        let sync = account
            .as_ref()
            .map(|device| device.start_sync(SyncOptions::default()));
        let ticker = cx.spawn(async move |this, cx| {
            let mut since_refresh = Duration::ZERO;
            let mut since_devices = DEVICES_EVERY;
            let mut since_cloister = CLOISTER_EVERY;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                since_refresh += Duration::from_secs(1);
                let refresh = since_refresh >= REFRESH;
                if refresh {
                    since_refresh = Duration::ZERO;
                }
                since_devices += Duration::from_secs(1);
                if since_devices >= DEVICES_EVERY {
                    since_devices = Duration::ZERO;
                    let account = this.update(cx, |this, _| this.account.clone());
                    if let Ok(Some(device)) = account {
                        // The opener's answers onboarding couldn't send before it closed.
                        let pending = device.clone();
                        let unsent = cx
                            .background_spawn(async move { send_pending_pulls(pending) })
                            .await;
                        if let Some(notice) = unsent {
                            let _ = this.update(cx, |this, cx| {
                                if !this.pulls_noticed {
                                    this.pulls_noticed = true;
                                    this.blocklists_notice = Some(notice);
                                    cx.notify();
                                }
                            });
                        }
                        let listed = cx.background_spawn(async move { device.devices() }).await;
                        if let Ok(devices) = listed {
                            let _ = this.update(cx, |this, cx| {
                                this.devices = devices;
                                cx.notify();
                            });
                        }
                    }
                }
                since_cloister += Duration::from_secs(1);
                let account = this.update(cx, |this, _| {
                    let pushed = this.cloister_signalled();
                    (pushed || since_cloister >= CLOISTER_EVERY)
                        .then(|| this.account.clone())
                        .flatten()
                });
                if let Ok(Some(device)) = account {
                    since_cloister = Duration::ZERO;
                    let read = cx.background_spawn(async move { device.cloister() }).await;
                    if let Ok(view) = read {
                        let _ = this.update(cx, |this, cx| {
                            this.adopt_cloister(view);
                            cx.notify();
                        });
                    }
                }
                let alive = this.update(cx, |this, cx| {
                    let now = Utc::now();
                    let before = this.today.view(now);
                    // A Block that just ended needs the service's word (and the Depth
                    // Rating prompt) straight away, not up to five seconds later.
                    let ended = before
                        .active
                        .as_ref()
                        .is_some_and(|a| a.ends_at <= this.today.server_now(now));
                    if refresh || ended || !before.reachable {
                        this.today.refresh(now);
                        this.hand_off_to_service();
                        this.blocklists.refresh();
                    }
                    // Shutdown Time and Workday Start: settle into Night or back to Day.
                    let night = this.today.view(now).night() || night_forced();
                    if night != this.night {
                        this.night = night;
                        this._settle = Some(crate::theme::settle(cx, night));
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Cloister {
            today,
            notice: None,
            blocklists,
            blocklists_notice: None,
            pulls_noticed: false,
            account,
            devices: Vec::new(),
            cloister: None,
            bell_log: BellLog::from_env(),
            sync_events,
            _sync: sync,
            _ticker: ticker,
            night,
            _settle: None,
        }
    }

    /// Whether Realtime said the cloister changed since last asked.
    fn cloister_signalled(&self) -> bool {
        self.sync_events.as_ref().is_some_and(|events| {
            events
                .try_iter()
                .filter(|e| *e == SyncEvent::CloisterChanged)
                .count()
                > 0
        })
    }

    /// A freshly read cloister view: notify each Bell rung on your Receipts that this Device
    /// hasn't notified yet (also those rung while the app wasn't running), and keep it for the
    /// windows.
    fn adopt_cloister(&mut self, view: CloisterView) {
        let seq = self.cloister.take().map_or(0, |(seq, _)| seq);
        for text in self.bell_log.notifications(&view) {
            notify(&text);
        }
        self.cloister = Some((seq + 1, view));
    }

    /// The cloister as last read, with its read count, when it is newer than `seen`.
    pub fn cloister_since(&self, seen: u64) -> Option<(u64, &CloisterView)> {
        self.cloister
            .as_ref()
            .filter(|(seq, _)| *seq > seen)
            .map(|(seq, view)| (*seq, view))
    }

    pub fn view(&self) -> View {
        self.today.view(Utc::now())
    }

    /// The Today page now: the service's view with the account's Day Plans and settings (as
    /// last synced), whether this Device is online, your Streak, your own Receipts and your
    /// Friends' once the cloister view has said them, and your Dachshund (`cat`) as the Garden
    /// last said, with their length.
    pub fn today_page(&self, cat: cloister_sync::Cat, length: cloister_core::Length) -> TodayPage {
        let state = self
            .account
            .as_ref()
            .and_then(|device| device.state().ok())
            .unwrap_or_default();
        let streak = self.cloister.as_ref().and_then(|(_, view)| {
            view.cloister
                .as_ref()?
                .friends
                .iter()
                .find(|f| f.you)
                .map(|f| f.streak)
        });
        let account = cloister_app_model::AccountStatus {
            online: self.sync_status().map(|s| s == SyncStatus::Online),
            streak,
            cloister: self.cloister.as_ref().map(|(_, view)| view.clone()),
            cat,
            length,
        };
        self.today.page(&state, Utc::now(), &account)
    }

    /// Whether the app wears Night (Evening Lockdown, Rest Days).
    pub fn night(&self) -> bool {
        self.night
    }

    pub fn today(&self) -> &Today<SocketEnforcer> {
        &self.today
    }

    /// Settings ▸ Workday: aim for `hours` a day on this Device (ADR 0012), at once.
    pub fn set_daily_target(&mut self, hours: u8, cx: &mut Context<Self>) {
        let mut target = cloister_app_model::DailyTarget::from_env();
        target.set(hours);
        self.today.set_daily_target(target.hours());
        cx.notify();
    }

    pub fn begin(&mut self, form: &BeginForm, cx: &mut Context<Self>) -> bool {
        let result = self.today.begin(form, Utc::now());
        self.notice = result.as_ref().err().cloned();
        cx.notify();
        result.is_ok()
    }

    pub fn rate(&mut self, block_id: &str, rating: u8, cx: &mut Context<Self>) {
        self.notice = match self.today.rate(block_id, rating, Utc::now()) {
            Ok(()) => Some(Notice::recorded(format!(
                "Depth Rating recorded: {rating}."
            ))),
            Err(notice) => Some(notice),
        };
        cx.notify();
    }

    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.blocklists_notice = None;
        cx.notify();
    }

    /// Hand what the account knows to the enforcement service (tighten-only on its side),
    /// and tell the account whether this Device is enforcing.
    fn hand_off_to_service(&mut self) {
        let Some(device) = &self.account else { return };
        let Ok(request) = device.enforcer_sync() else {
            return;
        };
        let reached = SocketEnforcer::from_env().send(&request).is_ok();
        let device = device.clone();
        // A network call: off the main thread.
        std::thread::spawn(move || {
            let _ = device.report_enforcing(reached);
        });
    }

    /// Shutdown Delays left this week, when signed in (a delay goes through the account).
    pub fn shutdown_delay(&self) -> Option<DelayView> {
        let device = self.account.as_ref()?;
        Some(shutdown_delay(&device.state().ok()?, device.server_time()))
    }

    /// Use this week's Shutdown Delay (from the menu bar).
    pub fn use_shutdown_delay(&mut self, cx: &mut Context<Self>) {
        let Some(device) = &self.account else { return };
        let notice = cloister_app_model::use_shutdown_delay(device, &self.today.zone());
        notify(&notice.text);
        self.notice = Some(notice);
        self.hand_off_to_service();
        cx.notify();
    }

    pub fn blocklists(&self) -> BlocklistsView {
        self.blocklists.view()
    }

    /// When removals and switching a category off would take effect.
    pub fn blocklists_loosening(&self) -> Option<String> {
        self.blocklists.loosening_note()
    }

    /// This Device, while it is signed in to an account.
    pub fn signed_in_device(&self) -> Option<&Device> {
        self.account.as_ref()
    }

    pub fn signed_in(&self) -> bool {
        self.account.is_some()
    }

    pub fn devices(&self) -> Option<DevicesView> {
        let device = self.account.as_ref()?;
        Some(devices_view(
            &self.devices,
            device.sync_status(),
            device.server_time(),
            &self.today.zone(),
        ))
    }

    pub fn sync_status(&self) -> Option<SyncStatus> {
        self.account.as_ref().map(Device::sync_status)
    }

    fn blocklist_result(&mut self, result: Result<Notice, Notice>, cx: &mut Context<Self>) -> bool {
        let ok = result.is_ok();
        self.blocklists_notice = Some(result.unwrap_or_else(|n| n));
        self.today.refresh(Utc::now());
        cx.notify();
        ok
    }

    /// Add a site or app; without a list, to the default Blocklist.
    pub fn add_entry(
        &mut self,
        list: Option<&str>,
        kind: EntryKind,
        input: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let result = self.blocklists.add(list, kind, input);
        self.blocklist_result(result, cx)
    }

    pub fn add_suggestion(&mut self, suggestion: &Suggestion, cx: &mut Context<Self>) {
        let result = self.blocklists.add_suggestion(suggestion);
        self.blocklist_result(result, cx);
    }

    /// Move an entry: on `to` now, off `from` tomorrow.
    pub fn move_entry(
        &mut self,
        from: &str,
        to: &str,
        kind: EntryKind,
        entry: &str,
        cx: &mut Context<Self>,
    ) {
        let result = self.blocklists.move_entry(from, to, kind, entry);
        self.blocklist_result(result, cx);
    }

    /// List this Device's installed apps again, for the app picker.
    pub fn load_installed_apps(&mut self, cx: &mut Context<Self>) {
        self.blocklists.load_installed_apps();
        cx.notify();
    }

    pub fn app_choices(&self, query: &str) -> Vec<AppChoice> {
        self.blocklists.app_choices(query)
    }

    pub fn add_app(&mut self, app: &AppChoice, cx: &mut Context<Self>) {
        let result = self.blocklists.add_app(app);
        self.blocklist_result(result, cx);
    }

    pub fn remove_entry(
        &mut self,
        list: &str,
        kind: EntryKind,
        entry: &str,
        cx: &mut Context<Self>,
    ) {
        let result = self.blocklists.remove(list, kind, entry);
        self.blocklist_result(result, cx);
    }

    pub fn set_category(&mut self, list: &str, on: bool, cx: &mut Context<Self>) {
        let result = if on {
            self.blocklists.opt_in(list)
        } else {
            self.blocklists.opt_out(list)
        };
        self.blocklist_result(result, cx);
    }

    pub fn start_quit_social(&mut self, cx: &mut Context<Self>) {
        let result = self.blocklists.start_quit_social();
        self.blocklist_result(result, cx);
    }
}

/// A system notification on any desktop. (Shutdown Time warnings come from the service, so
/// they reach you with the app closed.)
fn notify(text: &str) {
    cloister_app_model::notify::notify(text);
}
