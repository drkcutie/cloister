//! What the Cloister desktop app shows and does, independent of any UI toolkit.
//!
//! The GPUI app is a thin skin over this crate: [`Today`] talks to the enforcement service
//! over IPC and answers "what should the screen show now?" as a [`View`]; [`BeginForm`] holds
//! the Begin screen's choices; [`Hold`] is the two-second hold-to-commit; [`Notice`] turns
//! refusals into calm copy.

mod begin;
mod blocklists;
mod cat;
mod cat_reactions;
mod celebrations;
mod clock_setting;
mod cloister;
mod daily_target;
mod day_plan;
mod device_setting;
mod devices;
mod enforcer;
pub mod format;
mod garden;
mod garden_sharing;
mod graph_setting;
mod hold;
mod installed_apps;
mod navigation;
mod notice;
pub use cloister_enforcer::notify;
mod onboarding;
mod receipts;
mod ritual;
mod schedule;
mod scoreboard;
mod settings;
mod single_instance;
mod sound;
mod today;
mod try_it;

pub use begin::{BeginForm, Length, Missing};
pub use blocklists::{
    site_input, takes_effect, title, AppChoice, Blocklists, BlocklistsView, EntryView, ListView,
    PendingChange, Rules, ServiceRules, Suggestion, SUGGESTIONS,
};
pub use cat::{
    cat, cat_view, named_cat, pose_words, posed_cat_view, CatAccount, CatArt, CatNameForm, CatRow,
    CatScene, CatView, CAT_NAME_MAX,
};
pub use cat_reactions::{
    cat_reaction, idle_motion, CatCompanion, CatEvent, CatFrame, CatMoment, CatReaction, CatTween,
    Glance, IdleMotion, CAT_REACTION_HOLD,
};
pub use celebrations::{Celebration, CelebrationKind, Celebrations, Moment, Motion, RevealedPiece};
pub use clock_setting::ClockSetting;
pub use cloister::{
    cloister_refusal, parse_invite, BellLog, CloisterAccount, CloisterPage, CloisterScreen,
    FriendRow, InviteHold, InviteRow, CLOISTER_SIZE, FRIENDS_SEE, NEVER_SHARED,
};
pub use daily_target::{DailyTarget, DAILY_TARGET_HOURS};
pub use day_plan::{DayPlanEditor, EditorSlot, PlanBackend, DEFAULT_WORKDAY, STEP_MINUTES};
pub use devices::{data_dir, devices_view, open_account, AccountRules, DeviceRow, DevicesView};
pub use enforcer::{Enforcer, SocketEnforcer};
pub use format::Zone;
pub use garden::{
    piece_kind, week_growth, GardenAccount, GardenPage, GardenScreen, PieceTile, WeekGrowth,
};
pub use garden_sharing::{CloisterSettings, FriendGarden, GardenSharingAccount};
pub use graph_setting::GraphSetting;
pub use hold::Hold;
pub use installed_apps::{InstalledApp, InstalledApps, SystemApps};
pub use navigation::{Icon, IconWeight, Navigation, Screen, SettingsTab, SidebarEntry};
pub use notice::{Notice, NoticeKind};
pub use onboarding::{
    day_name, distraction_list, install_service_command, Category, LearnStep, Onboarding,
    OnboardingJournal, OnboardingMarker, OnboardingStep, OpenerForm, Progress, Scene,
    ServiceStatus, ServiceWatch, SignInForm, Stage, StageState, WorkdaysForm, LEARN,
};
pub use receipts::{
    receipt_row, week_row, BellState, ReceiptRow, ReceiptVerdict, VerdictLine, WeekRow,
};
pub use ritual::{
    deep_hours_this_week, shutdown_delay, shutdown_warning, use_shutdown_delay, warning_text,
    DelayView, Review, ReviewSession, RitualFlow, RitualStep, ShutdownWarning,
    DEFAULT_WEEKLY_TARGET,
};
pub use schedule::{ScheduleChange, ScheduleDay, ScheduleForm, WeekSlot, SCHEDULE_IDS};
pub use scoreboard::{deep_hours_figure, scoreboard, DayBar, Record, RecordKind, Scoreboard};
pub use settings::{
    loosening_note, pending_changes, weekday_names, SettingsField, SettingsForm, SettingsSection,
};
pub use single_instance::SingleInstance;
pub use sound::{Sound, SoundOutput, Sounds};
pub use today::{
    AccountStatus, ActiveSession, BiscuitClick, BiscuitClicks, BiscuitMood, BiscuitTile,
    BiscuitVoice, CloisterGlance, DeepHoursTile, EmptyPlan, GraphCell, GraphPeriod, GraphRow,
    GraphTile, GraphView, HourMark, HourSegment, Info, PlanView, RatingPrompt, RitualLink, Shade,
    ShutdownCountdown, SlotProgress, SlotRow, StreakLine, Summary, Today, TodayGraph, TodayPage,
    UpNext, View, Warning, WarningKind, WorkdayEnded, BISCUIT_CALMS_WITHIN,
};
pub use today::{
    Arrive, Figure, FigureFrame, Fold, LooseEndLine, LooseEndRow, LooseEndsTile, TodayMotion,
};
pub use try_it::{TryIt, TryItPhase, TryItWords};
