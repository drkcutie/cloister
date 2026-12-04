//! Navigation: which screen the main window shows, and which Settings tab.
//!
//! The sidebar lists [`Screen::ALL`], each with a Phosphor [`Icon`]: Regular normally, Fill
//! for the selected entry. Settings is one entry; its sections ([`SettingsSection::ALL`]) are
//! tabs on one screen, and Settings reopens on the tab you left.
//!
//! **Adding a sidebar screen** (Schedule, say):
//! 1. Add a [`Screen`] variant and put it in [`Screen::ALL`] where it belongs in the sidebar.
//! 2. Give it a label in [`Screen::label`], an icon in [`Screen::icon`] and a name in
//!    [`Navigation::opening`] (for `CLOISTER_SCREEN`).
//! 3. Vendor its Phosphor icon (both weights) into
//!    `desktop/crates/cloister-app/assets/icons/phosphor/{regular,fill}/`, add an [`Icon`]
//!    variant and its file name in [`Icon::name`], and list the file in that folder's
//!    `ORIGIN.txt`. The app's asset source (`cloister-app/src/icons.rs`) embeds every [`Icon`].
//! 4. In `cloister-app/src/screens/mod.rs`, draw it in `MainView::render`'s match.
//!
//! Removing one is the reverse (the Day Plan went this way: Today shows the plan, #48).
//!
//! **Adding a Settings tab**: add a [`SettingsSection`] (in `settings.rs`) to
//! [`SettingsSection::ALL`] with its title, line and fields; the tab row follows it. Draw it
//! in `MainView::render`'s Settings match.

use crate::settings::SettingsSection;

/// A screen in the sidebar. A running Deep Session takes over Today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    Today,
    /// Your repeating week.
    Schedule,
    WeeklyReview,
    Garden,
    Cloister,
    /// One screen; its sections are tabs ([`Navigation::tab`]).
    Settings,
}

impl Screen {
    /// The sidebar's entries, in order.
    pub const ALL: [Screen; 6] = [
        Screen::Today,
        Screen::Schedule,
        Screen::WeeklyReview,
        Screen::Garden,
        Screen::Cloister,
        Screen::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Screen::Today => "Today",
            Screen::Schedule => "Schedule",
            Screen::WeeklyReview => "Weekly Review",
            Screen::Garden => "Garden",
            Screen::Cloister => "Cloister",
            Screen::Settings => "Settings",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Screen::Today => Icon::Sun,
            Screen::Schedule => Icon::CalendarDots,
            Screen::WeeklyReview => Icon::ChartBar,
            Screen::Garden => Icon::Plant,
            Screen::Cloister => Icon::UsersThree,
            Screen::Settings => Icon::GearSix,
        }
    }
}

/// A vendored Phosphor icon (MIT; `cloister-app/assets/icons/phosphor/ORIGIN.txt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Sun,
    CalendarDots,
    ChartBar,
    Plant,
    UsersThree,
    GearSix,
    /// The ⓘ beside a term whose meaning shows on hover.
    Info,
    /// Adding something: "Capture a Loose End".
    Plus,
    /// The return key: what captures a Loose End, as Enter does.
    ArrowElbowDownLeft,
    /// Closing something without keeping it: Cancel.
    X,
}

/// Phosphor's weights in use: Regular normally, Fill for what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconWeight {
    Regular,
    Fill,
}

impl Icon {
    pub const ALL: [Icon; 10] = [
        Icon::Sun,
        Icon::CalendarDots,
        Icon::ChartBar,
        Icon::Plant,
        Icon::UsersThree,
        Icon::GearSix,
        Icon::Info,
        Icon::Plus,
        Icon::ArrowElbowDownLeft,
        Icon::X,
    ];

    /// Phosphor's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Sun => "sun",
            Icon::CalendarDots => "calendar-dots",
            Icon::ChartBar => "chart-bar",
            Icon::Plant => "plant",
            Icon::UsersThree => "users-three",
            Icon::GearSix => "gear-six",
            Icon::Info => "info",
            Icon::Plus => "plus",
            Icon::ArrowElbowDownLeft => "arrow-elbow-down-left",
            Icon::X => "x",
        }
    }

    /// The asset path of its SVG in `weight` (Phosphor's own file names).
    pub fn path(self, weight: IconWeight) -> String {
        match weight {
            IconWeight::Regular => format!("icons/phosphor/regular/{}.svg", self.name()),
            IconWeight::Fill => format!("icons/phosphor/fill/{}-fill.svg", self.name()),
        }
    }
}

/// One sidebar row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarEntry {
    pub screen: Screen,
    pub label: &'static str,
    pub icon: Icon,
    pub selected: bool,
}

impl SidebarEntry {
    /// Filled when selected.
    pub fn weight(&self) -> IconWeight {
        if self.selected {
            IconWeight::Fill
        } else {
            IconWeight::Regular
        }
    }
}

/// One tab on the Settings screen: the section's title and its one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsTab {
    pub section: SettingsSection,
    pub title: &'static str,
    pub line: &'static str,
    pub selected: bool,
}

/// Where the main window is: a screen and, kept while you're elsewhere, the Settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Navigation {
    screen: Screen,
    tab: SettingsSection,
}

impl Default for Navigation {
    /// Today, with Settings on its first tab.
    fn default() -> Self {
        Navigation {
            screen: Screen::Today,
            tab: SettingsSection::ALL[0],
        }
    }
}

impl Navigation {
    /// Open on a screen or tab named as in `CLOISTER_SCREEN` (for screenshots and manual
    /// checks); Today for anything else.
    pub fn opening(name: &str) -> Self {
        let mut nav = Navigation::default();
        match name {
            "schedule" => nav.show(Screen::Schedule),
            "weekly-review" => nav.show(Screen::WeeklyReview),
            "garden" => nav.show(Screen::Garden),
            "cloister" => nav.show(Screen::Cloister),
            "settings" | "workday" => nav.show_tab(SettingsSection::Workday),
            "blocking" | "blocklists" => nav.show_tab(SettingsSection::Blocking),
            "cloister-settings" => nav.show_tab(SettingsSection::Cloister),
            "cat-garden" => nav.show_tab(SettingsSection::CatAndGarden),
            "devices" => nav.show_tab(SettingsSection::DevicesAndAccount),
            _ => {}
        }
        nav
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The Settings tab, shown or last shown.
    pub fn tab(&self) -> SettingsSection {
        self.tab
    }

    /// The Settings tab showing, while Settings is the screen.
    pub fn settings_tab(&self) -> Option<SettingsSection> {
        (self.screen == Screen::Settings).then_some(self.tab)
    }

    /// Show a screen; Settings opens on the tab you left.
    pub fn show(&mut self, screen: Screen) {
        self.screen = screen;
    }

    /// Show Settings on `section`.
    pub fn show_tab(&mut self, section: SettingsSection) {
        self.screen = Screen::Settings;
        self.tab = section;
    }

    pub fn sidebar(&self) -> Vec<SidebarEntry> {
        Screen::ALL
            .iter()
            .map(|&screen| SidebarEntry {
                screen,
                label: screen.label(),
                icon: screen.icon(),
                selected: screen == self.screen,
            })
            .collect()
    }

    pub fn tabs(&self) -> Vec<SettingsTab> {
        SettingsSection::ALL
            .iter()
            .map(|&section| SettingsTab {
                section,
                title: section.title(),
                line: section.line(),
                selected: section == self.tab,
            })
            .collect()
    }
}
