//! Navigation: the sidebar's screens, each with its Phosphor icon (filled when selected), and
//! Settings as one screen whose sections are tabs.

use cloister_app_model::{Icon, IconWeight, Navigation, Screen, SettingsSection};

fn labels(nav: &Navigation) -> Vec<&'static str> {
    nav.sidebar().iter().map(|e| e.label).collect()
}

#[test]
fn the_sidebar_lists_the_screens_with_settings_as_one_entry() {
    let nav = Navigation::default();
    assert_eq!(
        labels(&nav),
        [
            "Today",
            "Schedule",
            "Day Plan",
            "Weekly Review",
            "Garden",
            "Cloister",
            "Settings"
        ]
    );
    let screens: Vec<Screen> = nav.sidebar().iter().map(|e| e.screen).collect();
    assert_eq!(screens, Screen::ALL);
}

#[test]
fn each_entry_has_its_own_icon() {
    let icons: Vec<Icon> = Navigation::default()
        .sidebar()
        .iter()
        .map(|e| e.icon)
        .collect();
    assert_eq!(
        icons,
        [
            Icon::Sun,
            Icon::CalendarDots,
            Icon::CalendarCheck,
            Icon::ChartBar,
            Icon::Plant,
            Icon::UsersThree,
            Icon::GearSix,
        ]
    );
}

#[test]
fn the_app_opens_on_today_and_only_the_selected_entry_is_filled() {
    let mut nav = Navigation::default();
    assert_eq!(nav.screen(), Screen::Today);
    for screen in Screen::ALL {
        nav.show(screen);
        assert_eq!(nav.screen(), screen);
        for entry in nav.sidebar() {
            let selected = entry.screen == screen;
            assert_eq!(entry.selected, selected, "{:?} on {screen:?}", entry.screen);
            assert_eq!(
                entry.weight(),
                if selected {
                    IconWeight::Fill
                } else {
                    IconWeight::Regular
                }
            );
        }
    }
}

#[test]
fn an_icon_names_its_vendored_svg_in_either_weight() {
    assert_eq!(
        Icon::Sun.path(IconWeight::Regular),
        "icons/phosphor/regular/sun.svg"
    );
    assert_eq!(
        Icon::UsersThree.path(IconWeight::Fill),
        "icons/phosphor/fill/users-three-fill.svg"
    );
}

#[test]
fn settings_has_its_five_sections_as_tabs_in_order() {
    let mut nav = Navigation::default();
    nav.show(Screen::Settings);
    let tabs: Vec<_> = nav.tabs().iter().map(|t| (t.title, t.selected)).collect();
    assert_eq!(
        tabs,
        [
            ("Workday", true),
            ("Blocking", false),
            ("Cloister", false),
            ("Cat & Garden", false),
            ("Devices & Account", false),
        ]
    );
}

#[test]
fn each_tab_keeps_its_sections_line() {
    let nav = Navigation::default();
    for (tab, section) in nav.tabs().iter().zip(SettingsSection::ALL) {
        assert_eq!(tab.section, section);
        assert_eq!(tab.line, section.line());
    }
}

#[test]
fn choosing_a_tab_opens_settings_on_it() {
    let mut nav = Navigation::default();
    nav.show_tab(SettingsSection::Blocking);
    assert_eq!(nav.screen(), Screen::Settings);
    assert_eq!(nav.tab(), SettingsSection::Blocking);
    let selected: Vec<_> = nav
        .tabs()
        .iter()
        .filter(|t| t.selected)
        .map(|t| t.section)
        .collect();
    assert_eq!(selected, [SettingsSection::Blocking]);
    // The Settings entry is the selected one, whatever the tab.
    let entry = nav.sidebar().into_iter().find(|e| e.selected).unwrap();
    assert_eq!(entry.screen, Screen::Settings);
}

#[test]
fn settings_reopens_on_the_tab_you_left() {
    let mut nav = Navigation::default();
    nav.show_tab(SettingsSection::CatAndGarden);
    nav.show(Screen::Garden);
    assert_eq!(nav.screen(), Screen::Garden);
    nav.show(Screen::Settings);
    assert_eq!(nav.tab(), SettingsSection::CatAndGarden);
}

#[test]
fn a_tab_only_shows_while_settings_is_the_screen() {
    let mut nav = Navigation::default();
    nav.show_tab(SettingsSection::Cloister);
    assert_eq!(nav.settings_tab(), Some(SettingsSection::Cloister));
    nav.show(Screen::Cloister);
    assert_eq!(nav.settings_tab(), None);
}

#[test]
fn the_app_can_open_on_a_named_screen_or_tab() {
    let opened = |name: &str| {
        let nav = Navigation::opening(name);
        (nav.screen(), nav.settings_tab())
    };
    assert_eq!(opened("today"), (Screen::Today, None));
    assert_eq!(opened("day-plan"), (Screen::DayPlan, None));
    assert_eq!(opened("weekly-review"), (Screen::WeeklyReview, None));
    assert_eq!(opened("garden"), (Screen::Garden, None));
    assert_eq!(opened("cloister"), (Screen::Cloister, None));
    assert_eq!(
        opened("settings"),
        (Screen::Settings, Some(SettingsSection::Workday))
    );
    assert_eq!(
        opened("workday"),
        (Screen::Settings, Some(SettingsSection::Workday))
    );
    assert_eq!(
        opened("blocking"),
        (Screen::Settings, Some(SettingsSection::Blocking))
    );
    assert_eq!(
        opened("blocklists"),
        (Screen::Settings, Some(SettingsSection::Blocking))
    );
    assert_eq!(
        opened("cloister-settings"),
        (Screen::Settings, Some(SettingsSection::Cloister))
    );
    assert_eq!(
        opened("cat-garden"),
        (Screen::Settings, Some(SettingsSection::CatAndGarden))
    );
    assert_eq!(
        opened("devices"),
        (Screen::Settings, Some(SettingsSection::DevicesAndAccount))
    );
    assert_eq!(opened("nonsense"), (Screen::Today, None));
}

#[test]
fn schedule_follows_today_and_opens_by_name() {
    let nav = Navigation::opening("schedule");
    assert_eq!(nav.screen(), Screen::Schedule);
    assert_eq!(Screen::ALL[1], Screen::Schedule);
    assert_eq!(
        Screen::Schedule.icon().path(IconWeight::Fill),
        "icons/phosphor/fill/calendar-dots-fill.svg"
    );
}
