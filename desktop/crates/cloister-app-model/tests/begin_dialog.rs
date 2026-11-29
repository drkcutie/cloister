//! The Begin dialog over Today: the Begin form's choices as the dialog shows them.

use cloister_app_model::{BeginForm, Length, Missing};
use cloister_core::EntryKind;

#[test]
fn other_asks_for_a_custom_length_until_one_is_typed() {
    let mut form = BeginForm {
        intent: "Draft the methods section.".into(),
        ..BeginForm::default()
    };
    form.choose_other();
    assert!(form.is_other());
    assert_eq!(form.missing(), Some(Missing::Length));
    form.length = Length::Custom("75".into());
    assert_eq!(form.minutes(), Some(75));

    // Choosing Other again keeps what was typed.
    form.choose_other();
    assert_eq!(form.minutes(), Some(75));

    form.length = Length::Preset(60);
    assert!(!form.is_other());
}

#[test]
fn closing_the_dialog_keeps_the_choices_but_not_the_long_block_confirmation() {
    let mut form = BeginForm {
        intent: "Write the grant.".into(),
        length: Length::Custom("300".into()),
        long_confirmed: true,
        ..BeginForm::default()
    };
    assert!(form.add_extra(EntryKind::Domain, "https://news.example.com/today"));
    form.dismiss();
    assert_eq!(form.intent, "Write the grant.");
    assert_eq!(form.minutes(), Some(300));
    assert_eq!(form.extra_domains, vec!["news.example.com".to_string()]);
    assert!(
        !form.long_confirmed,
        "a confirmation never carries to the next opening"
    );
    assert_eq!(form.missing(), Some(Missing::LongConfirmation));
}

#[test]
fn more_says_what_it_holds_while_closed() {
    let mut form = BeginForm::default();
    assert_eq!(form.extras_summary(), None);
    form.add_extra(EntryKind::Domain, "example.com");
    assert_eq!(form.extras_summary().as_deref(), Some("1 site"));
    form.add_extra(EntryKind::Domain, "news.example.org");
    form.add_extra(EntryKind::App, "Steam");
    assert_eq!(form.extras_summary().as_deref(), Some("2 sites, 1 app"));
    form.remove_extra(EntryKind::Domain, "example.com");
    form.remove_extra(EntryKind::Domain, "news.example.org");
    assert_eq!(form.extras_summary().as_deref(), Some("1 app"));
}
