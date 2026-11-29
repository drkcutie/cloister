//! The Shutdown Ritual's kiosk is one of a kind: a second launch (the launch agent again, or
//! another click on "Begin the Shutdown Ritual") finds the first holding the lock and doesn't
//! stack another kiosk on it.

use cloister_app_model::SingleInstance;

fn lock_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir()
        .join(format!("cloister-single-instance-{}", std::process::id()))
        .join(name)
}

#[test]
fn a_second_instance_is_turned_away_while_the_first_holds_the_lock() {
    let path = lock_path("held.lock");
    let first = SingleInstance::acquire(&path).expect("the first is the one");
    assert!(SingleInstance::acquire(&path).is_none(), "no second kiosk");
    drop(first);
    assert!(
        SingleInstance::acquire(&path).is_some(),
        "once the first is gone, the next ritual opens"
    );
}

#[test]
fn a_lock_file_left_behind_doesnt_keep_the_ritual_out() {
    let path = lock_path("left.lock");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"").unwrap();
    assert!(SingleInstance::acquire(&path).is_some());
}
