//! The apps installed on this Device, for the Blocklists screen's app picker, so nobody has
//! to know or type a bundle id. Each desktop has its own adapter behind [`InstalledApps`];
//! the picker itself lives in the Blocklists model and is tested with a fake.
//!
//! The `id` of an app is what goes on a Blocklist, in the form the app blocker matches
//! (see `cloister_enforcer::apps`): on macOS the bundle's name (`Discord` for
//! `/Applications/Discord.app`), on Windows and Linux the executable's name.

use std::path::{Path, PathBuf};

/// An app installed on this Device.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstalledApp {
    /// What it is called on screen.
    pub name: String,
    /// What goes on the Blocklist.
    pub id: String,
}

/// Lists the apps installed on this Device.
pub trait InstalledApps {
    fn installed(&self) -> Vec<InstalledApp>;
}

/// This Device's own installed apps (macOS, Windows or Linux).
pub struct SystemApps;

impl InstalledApps for SystemApps {
    fn installed(&self) -> Vec<InstalledApp> {
        system_apps()
    }
}

#[allow(dead_code)]
fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn system_apps() -> Vec<InstalledApp> {
    let mut dirs = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    dirs.extend(home().map(|h| h.join("Applications")));
    let mut apps = Vec::new();
    for dir in dirs {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(stem) = name.strip_suffix(".app") {
                apps.push(InstalledApp {
                    name: stem.to_string(),
                    id: stem.to_string(),
                });
            }
        }
    }
    apps
}

#[cfg(target_os = "linux")]
fn system_apps() -> Vec<InstalledApp> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ];
    dirs.extend(home().map(|h| h.join(".local/share/applications")));
    let mut apps = Vec::new();
    for dir in dirs {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            if entry.path().extension().is_some_and(|e| e == "desktop") {
                if let Ok(text) = std::fs::read_to_string(entry.path()) {
                    apps.extend(desktop_entry(&text));
                }
            }
        }
    }
    apps
}

/// A Linux `.desktop` file's app: its `Name` and the file name of its `Exec` program.
/// Hidden entries (`NoDisplay`, `Hidden`) and non-applications are skipped.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn desktop_entry(text: &str) -> Option<InstalledApp> {
    let mut in_entry = false;
    let (mut name, mut exec, mut app) = (None, None, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        match line.split_once('=') {
            Some(("Name", v)) => name = Some(v.trim().to_string()),
            Some(("Exec", v)) => exec = v.split_whitespace().next().map(str::to_string),
            Some(("Type", v)) => app = v.trim() == "Application",
            Some(("NoDisplay" | "Hidden", v)) if v.trim() == "true" => return None,
            _ => {}
        }
    }
    let exec = exec?;
    let id = Path::new(exec.trim_matches('"'))
        .file_name()?
        .to_string_lossy();
    (app && !id.is_empty()).then(|| InstalledApp {
        name: name.unwrap_or_else(|| id.to_string()),
        id: id.to_string(),
    })
}

#[cfg(windows)]
fn system_apps() -> Vec<InstalledApp> {
    // Start Menu shortcuts and the programs they open: "<name>\t<exe stem>" per line.
    const SCRIPT: &str = r#"$s = New-Object -ComObject WScript.Shell
$dirs = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs", "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
Get-ChildItem $dirs -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
  $t = $s.CreateShortcut($_.FullName).TargetPath
  if ($t -like '*.exe') { "$($_.BaseName)`t$([IO.Path]::GetFileNameWithoutExtension($t))" }
}"#;
    let Ok(out) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (name, id) = line.trim().split_once('\t')?;
            (!name.is_empty() && !id.is_empty()).then(|| InstalledApp {
                name: name.to_string(),
                id: id.to_string(),
            })
        })
        .collect()
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn system_apps() -> Vec<InstalledApp> {
    let _ = home;
    Vec::new()
}
