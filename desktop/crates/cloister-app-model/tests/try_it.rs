//! Onboarding's Try it: a real 1-minute Block, a ✓ once the enforcer confirms the site is
//! filtered, the copy, and "Well done!" when the Block ends. The enforcer is a fake behind the
//! app model's `Enforcer` seam, so the ✓ comes only from what it says.

use std::cell::RefCell;
use std::io;

use chrono::{DateTime, Duration, Utc};
use cloister_app_model::{
    Enforcer, Notice, Onboarding, OnboardingJournal, OnboardingStep as Step, Progress, Rules,
    Stage, TryIt, TryItPhase,
};
use cloister_core::{decide, Command, Enforcement, Outcome, State};
use cloister_enforcer::ipc::{Request, Response};
use cloister_sync::{DeviceStatus, DeviceSummary, Platform};

fn at(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

const START: &str = "2026-11-30T10:00:00Z";

/// The enforcement service: the rules engine for commands, and a filter the test switches on,
/// standing in for the moment the service has the domain filtered.
struct FakeEnforcer {
    state: RefCell<State>,
    now: RefCell<DateTime<Utc>>,
    filtering: RefCell<Vec<String>>,
    reachable: bool,
    sent: RefCell<Vec<Command>>,
}

impl FakeEnforcer {
    fn new() -> Self {
        FakeEnforcer {
            state: RefCell::new(State::default()),
            now: RefCell::new(at(START)),
            filtering: RefCell::new(vec![]),
            reachable: true,
            sent: RefCell::new(vec![]),
        }
    }

    fn filters(&self, domain: &str) {
        self.filtering.borrow_mut().push(domain.into());
    }

    fn advance(&self, d: Duration) {
        *self.now.borrow_mut() += d;
    }
}

impl Enforcer for FakeEnforcer {
    fn send(&self, request: &Request) -> io::Result<Response> {
        if !self.reachable {
            return Err(io::Error::other("no socket"));
        }
        match request {
            Request::Command { command } => {
                self.sent.borrow_mut().push(command.clone());
                let decision = decide(&self.state.borrow(), command, *self.now.borrow());
                Ok(match decision.outcome {
                    Outcome::Accepted => {
                        *self.state.borrow_mut() = decision.state;
                        Response::Accepted {
                            enforcement: Enforcement::default(),
                        }
                    }
                    Outcome::Rejected { reason } => Response::Rejected {
                        reason: reason.code().into(),
                    },
                })
            }
            Request::Status => Ok(Response::Status {
                server_time: *self.now.borrow(),
                blocks: self.state.borrow().blocks.clone(),
                enforcement: Enforcement {
                    blocked_domains: self.filtering.borrow().clone(),
                    ..Enforcement::default()
                },
                blocklists: Default::default(),
                lockdown: None,
                next_workday_start: None,
                settings: None,
                ritual_due_at: None,
                shutdown_delays_left: 0,
            }),
            Request::Sync { .. } => Err(io::Error::other("not used")),
        }
    }
}

/// The account's backend: the rules engine, as in the onboarding tests.
struct Account {
    state: RefCell<State>,
    now: DateTime<Utc>,
    sent: RefCell<Vec<Command>>,
}

impl Account {
    fn new() -> Self {
        Account {
            state: RefCell::new(State::default()),
            now: at(START),
            sent: RefCell::new(vec![]),
        }
    }
}

impl Rules for Account {
    fn state(&self) -> Result<(State, DateTime<Utc>), Notice> {
        Ok((self.state.borrow().clone(), self.now))
    }

    fn send(&self, command: &Command) -> Result<Result<(), String>, Notice> {
        self.sent.borrow_mut().push(command.clone());
        let decision = decide(&self.state.borrow(), command, self.now);
        match decision.outcome {
            Outcome::Accepted => {
                *self.state.borrow_mut() = decision.state;
                Ok(Ok(()))
            }
            Outcome::Rejected { reason } => Ok(Err(reason.code().to_string())),
        }
    }
}

fn device(name: &str, this_device: bool) -> DeviceSummary {
    DeviceSummary {
        id: name.to_lowercase(),
        name: name.into(),
        platform: Platform::Android,
        status: DeviceStatus::Enforcing,
        last_seen_at: at(START),
        this_device,
        hardcore: false,
    }
}

#[test]
fn try_it_is_the_last_step_and_the_day_plan_step_is_gone() {
    let mut o = Onboarding::new();
    let mut seen = vec![o.step()];
    while let Some(step) = o.next(&Progress::default()) {
        seen.push(step);
    }
    assert_eq!(seen.last(), Some(&Step::TryIt));
    assert_eq!(Step::TryIt.stage(), Stage::TryIt);
    assert_eq!(seen.iter().filter(|s| s.stage() == Stage::TryIt).count(), 1);
}

#[test]
fn a_journal_from_before_reads_its_day_plan_step_as_try_it() {
    let journal: OnboardingJournal =
        serde_json::from_str(r#"{"finished": ["opener", "day-plan"]}"#).unwrap();
    assert!(journal.finished.contains(&Step::TryIt));
}

#[test]
fn starting_sends_an_ordinary_one_minute_block_through_the_account_and_the_service() {
    let enforcer = FakeEnforcer::new();
    let account = Account::new();
    let mut try_it = TryIt::new("x.com");
    assert_eq!(try_it.phase(at(START)), TryItPhase::Ready);
    try_it.start(Some(&account), &enforcer).unwrap();

    let sent = account.sent.borrow();
    let [Command::StartBlock {
        block_id,
        minutes,
        deep,
        ..
    }] = sent.as_slice()
    else {
        panic!("one StartBlock to the account, got {sent:?}")
    };
    assert_eq!((*minutes, *deep), (1, false), "1 minute, not deep");
    assert_eq!(try_it.block_id(), Some(block_id.as_str()));
    // The same Block (same id) goes to this Device's service, so it holds here at once.
    assert_eq!(enforcer.sent.borrow().as_slice(), sent.as_slice());
    assert_eq!(enforcer.state.borrow().blocks.len(), 1);
}

#[test]
fn without_a_backend_the_block_goes_to_the_service_alone() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    assert_eq!(enforcer.state.borrow().blocks.len(), 1);
    assert!(!enforcer.state.borrow().blocks[0].deep);
}

#[test]
fn the_block_cant_be_cancelled_or_left() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    assert!(try_it.can_go_back(at(START)));
    try_it.start(None::<&Account>, &enforcer).unwrap();
    assert!(!try_it.can_go_back(at(START)));
    // Starting again doesn't start a second Block.
    try_it.start(None::<&Account>, &enforcer).unwrap();
    assert_eq!(enforcer.state.borrow().blocks.len(), 1);
    // And the rules refuse to cancel it.
    let id = try_it.block_id().unwrap().to_string();
    let cancel = Request::Command {
        command: Command::CancelBlock { block_id: id },
    };
    assert!(matches!(
        enforcer.send(&cancel).unwrap(),
        Response::Rejected { .. }
    ));
}

#[test]
fn the_tick_comes_only_once_the_enforcer_confirms_the_domain_is_filtered() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    let now = at(START);

    assert!(!try_it.check(&enforcer, now), "not filtered yet: no ✓");
    assert_eq!(
        try_it.phase(now),
        TryItPhase::Blocking {
            confirmed: false,
            remaining: Duration::minutes(1)
        }
    );

    enforcer.filters("x.com");
    assert!(
        try_it.check(&enforcer, now),
        "confirmed: open the site, show ✓"
    );
    assert!(!try_it.check(&enforcer, now), "true only the first time");
    assert!(matches!(
        try_it.phase(now),
        TryItPhase::Blocking {
            confirmed: true,
            ..
        }
    ));
}

#[test]
fn a_parent_domain_being_filtered_confirms_the_site() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("www.x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    enforcer.filters("x.com");
    assert!(try_it.check(&enforcer, at(START)));
}

#[test]
fn another_domain_being_filtered_is_no_tick() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    enforcer.filters("youtube.com");
    assert!(!try_it.check(&enforcer, at(START)));
}

#[test]
fn an_unreachable_service_is_no_tick() {
    let mut enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    enforcer.filters("x.com");
    enforcer.reachable = false;
    assert!(!try_it.check(&enforcer, at(START)));
}

#[test]
fn when_the_block_ends_it_is_well_done() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    enforcer.filters("x.com");
    try_it.check(&enforcer, at(START));

    enforcer.advance(Duration::seconds(42));
    try_it.check(&enforcer, at(START) + Duration::seconds(42));
    assert_eq!(
        try_it.phase(at(START) + Duration::seconds(42)),
        TryItPhase::Blocking {
            confirmed: true,
            remaining: Duration::seconds(18)
        }
    );
    assert_eq!(
        try_it
            .words(at(START) + Duration::seconds(42))
            .status
            .as_deref(),
        Some("The Block ends in 0:18.")
    );

    enforcer.advance(Duration::seconds(18));
    try_it.check(&enforcer, at(START) + Duration::seconds(60));
    assert_eq!(
        try_it.phase(at(START) + Duration::seconds(60)),
        TryItPhase::WellDone
    );
    assert_eq!(
        try_it.words(at(START) + Duration::seconds(60)).title,
        "Well done!"
    );
    assert!(!try_it.can_go_back(at(START) + Duration::seconds(60)));
}

#[test]
fn the_end_is_judged_on_the_services_clock() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    // This computer's clock is 5 minutes fast.
    let local = at(START) + Duration::minutes(5);
    try_it.check(&enforcer, local);
    assert!(matches!(try_it.phase(local), TryItPhase::Blocking { .. }));
}

#[test]
fn the_copy_names_the_site_and_says_its_cloister() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    enforcer.filters("x.com");
    try_it.check(&enforcer, at(START));
    let words = try_it.words(at(START));
    assert_eq!(words.title, "x.com is blocked.");
    assert_eq!(
        words.body,
        "Your browser says it can't reach x.com. That's Cloister."
    );
    assert_eq!(words.others, None, "alone: no word about other Devices");
}

#[test]
fn before_the_tick_the_copy_waits_for_cloister() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    try_it.check(&enforcer, at(START));
    assert_eq!(
        try_it.words(at(START)).status.as_deref(),
        Some("Waiting for Cloister to block x.com.")
    );
}

#[test]
fn another_signed_in_device_is_named_in_the_copy() {
    let enforcer = FakeEnforcer::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(None::<&Account>, &enforcer).unwrap();
    try_it.set_devices(&[device("This Mac", true), device("Pixel", false)]);
    assert_eq!(
        try_it.words(at(START)).others.as_deref(),
        Some("It's blocked on Pixel for the minute too.")
    );
    try_it.set_devices(&[
        device("This Mac", true),
        device("Pixel", false),
        device("Laptop", false),
    ]);
    assert_eq!(
        try_it.words(at(START)).others.as_deref(),
        Some("It's blocked on your other Devices for the minute too.")
    );
    try_it.set_devices(&[device("This Mac", true)]);
    assert_eq!(try_it.words(at(START)).others, None);
}

#[test]
fn a_refused_start_is_a_calm_notice_and_stays_ready() {
    let mut enforcer = FakeEnforcer::new();
    enforcer.reachable = false;
    let mut try_it = TryIt::new("x.com");
    let notice = try_it.start(None::<&Account>, &enforcer).unwrap_err();
    assert_eq!(notice, Notice::unreachable());
    assert_eq!(try_it.phase(at(START)), TryItPhase::Ready);
}

#[test]
fn a_block_the_account_took_but_the_service_missed_is_handed_over_at_the_next_check() {
    let mut enforcer = FakeEnforcer::new();
    let account = Account::new();
    enforcer.reachable = false;
    let mut try_it = TryIt::new("x.com");
    // Started on the account (every other Device has it): no second Block on retry.
    try_it.start(Some(&account), &enforcer).unwrap();
    assert!(!try_it.can_go_back(at(START)));
    enforcer.reachable = true;
    try_it.check(&enforcer, at(START));
    assert_eq!(enforcer.state.borrow().blocks.len(), 1);
    assert_eq!(account.state.borrow().blocks.len(), 1);
}

#[test]
fn a_block_already_synced_to_the_service_is_not_a_refusal() {
    let enforcer = FakeEnforcer::new();
    let account = Account::new();
    let mut try_it = TryIt::new("x.com");
    try_it.start(Some(&account), &enforcer).unwrap();
    // The service had it already (from the account); a duplicate is fine.
    let mut again = TryIt::resume("x.com", try_it.block_id().map(String::from));
    again.check(&enforcer, at(START));
    assert!(matches!(
        again.phase(at(START)),
        TryItPhase::Blocking { .. }
    ));
}

#[test]
fn reopening_mid_block_resumes_it_without_starting_another() {
    let enforcer = FakeEnforcer::new();
    let mut first = TryIt::new("x.com");
    first.start(None::<&Account>, &enforcer).unwrap();
    let id = first.block_id().map(String::from);

    let journal = OnboardingJournal {
        try_block: id.clone(),
        ..OnboardingJournal::default()
    };
    let json = serde_json::to_string(&journal).unwrap();
    let journal: OnboardingJournal = serde_json::from_str(&json).unwrap();

    let mut resumed = TryIt::resume("x.com", journal.try_block);
    assert!(!resumed.can_go_back(at(START)));
    resumed.start(None::<&Account>, &enforcer).unwrap();
    assert_eq!(enforcer.state.borrow().blocks.len(), 1);
    enforcer.advance(Duration::minutes(2));
    resumed.check(&enforcer, at(START) + Duration::minutes(2));
    assert_eq!(
        resumed.phase(at(START) + Duration::minutes(2)),
        TryItPhase::WellDone
    );
}

/// A Block started through the account while this Device's service was out of reach.
fn started_on_the_account_only(account: &Account) -> Option<String> {
    let mut enforcer = FakeEnforcer::new();
    enforcer.reachable = false;
    let mut first = TryIt::new("x.com");
    first.start(Some(account), &enforcer).unwrap();
    first.block_id().map(String::from)
}

#[test]
fn reopened_after_the_block_ended_it_is_well_done_without_handing_it_over_again() {
    let mut account = Account::new();
    let id = started_on_the_account_only(&account);
    account.now = at(START) + Duration::minutes(5);
    let later = at(START) + Duration::minutes(5);

    // A fresh service that never had the Block: handing it over now would start a new one.
    let enforcer = FakeEnforcer::new();
    enforcer.advance(Duration::minutes(5));
    let mut resumed = TryIt::resume("x.com", id);
    resumed.recall(Some(&account), later);
    assert_eq!(resumed.phase(later), TryItPhase::WellDone);
    resumed.check(&enforcer, later);
    assert_eq!(resumed.phase(later), TryItPhase::WellDone);
    assert!(enforcer.sent.borrow().is_empty(), "no second Block");
    assert!(enforcer.state.borrow().blocks.is_empty());
}

#[test]
fn reopened_mid_block_the_end_comes_from_the_account_and_the_service_gets_the_same_block() {
    let mut account = Account::new();
    let id = started_on_the_account_only(&account);
    account.now = at(START) + Duration::seconds(20);
    // This computer's clock is a minute slow: the account's clock decides.
    let local = at(START) - Duration::seconds(40);

    let mut resumed = TryIt::resume("x.com", id.clone());
    resumed.recall(Some(&account), local);
    assert_eq!(
        resumed.phase(local),
        TryItPhase::Blocking {
            confirmed: false,
            remaining: Duration::seconds(40)
        }
    );
    let enforcer = FakeEnforcer::new();
    enforcer.advance(Duration::seconds(20));
    resumed.check(&enforcer, local);
    let blocks = enforcer.state.borrow().blocks.clone();
    assert_eq!(blocks.len(), 1);
    assert_eq!(
        Some(blocks[0].id.clone()),
        id,
        "the same Block, not a second"
    );
    assert_eq!(account.state.borrow().blocks.len(), 1);
}

#[test]
fn a_resumed_block_is_never_started_again_when_no_one_knows_its_end() {
    let account = Account::new();
    let id = started_on_the_account_only(&account);
    // Reopened with no account to ask and a service that doesn't know the Block.
    let enforcer = FakeEnforcer::new();
    let mut resumed = TryIt::resume("x.com", id);
    resumed.recall(None::<&Account>, at(START));
    resumed.start(Some(&account), &enforcer).unwrap();
    resumed.check(&enforcer, at(START));
    assert!(enforcer.sent.borrow().is_empty());
    assert_eq!(account.sent.borrow().len(), 1, "only the first start");
}
