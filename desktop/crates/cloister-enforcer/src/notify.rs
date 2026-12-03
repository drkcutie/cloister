//! System notifications on every desktop OS: the command that shows one, and (for the service,
//! which runs as root or LocalSystem outside any login) how to run it in the user's session.
//! Built here so it is tested everywhere.

/// The desktop operating systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOs {
    MacOs,
    Linux,
    Windows,
}

impl DesktopOs {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            DesktopOs::Windows
        } else if cfg!(target_os = "linux") {
            DesktopOs::Linux
        } else {
            DesktopOs::MacOs
        }
    }
}

/// The program and arguments that show `text` as a notification titled "Cloister" on `os`.
/// Quotes in the text can't break out of the script.
pub fn notification_command(os: DesktopOs, text: &str) -> (String, Vec<String>) {
    match os {
        DesktopOs::MacOs => {
            let text = text.replace(['\\', '"'], "'");
            (
                "/usr/bin/osascript".into(),
                vec![
                    "-e".into(),
                    format!("display notification \"{text}\" with title \"Cloister\""),
                ],
            )
        }
        DesktopOs::Linux => (
            "notify-send".into(),
            vec!["--app-name=Cloister".into(), "Cloister".into(), text.into()],
        ),
        DesktopOs::Windows => {
            // A toast through WinRT, shown as Windows PowerShell (an app id Windows knows).
            let text = text.replace('\'', "''");
            let script = format!(
                "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
                 $x = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
                 $t = $x.GetElementsByTagName('text'); \
                 $t.Item(0).AppendChild($x.CreateTextNode('Cloister')) > $null; \
                 $t.Item(1).AppendChild($x.CreateTextNode('{text}')) > $null; \
                 [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x))"
            );
            (
                "powershell.exe".into(),
                vec![
                    "-NoProfile".into(),
                    "-WindowStyle".into(),
                    "Hidden".into(),
                    "-Command".into(),
                    script,
                ],
            )
        }
    }
}

/// A Shutdown Time warning in words, at the computer's local time (the service's, which is
/// the system time zone, as the user sees it). 12-hour, the apps' default: the service runs
/// apart from the user's per-Device 12/24-hour choice.
pub fn warning_text(warning: &cloister_core::ShutdownWarning) -> String {
    let at = warning.due_at.with_timezone(&chrono::Local);
    warning.text(&at.format("%-I:%M %p").to_string())
}

/// `command` run in the macOS GUI session of the user `uid`, from root.
pub fn as_mac_console_user(
    uid: u32,
    (program, args): (String, Vec<String>),
) -> (String, Vec<String>) {
    let mut all = vec![
        "asuser".to_string(),
        uid.to_string(),
        "/usr/bin/sudo".into(),
        "-u".into(),
        format!("#{uid}"),
        program,
    ];
    all.extend(args);
    ("/bin/launchctl".into(), all)
}

/// `command` run as the Linux user `name` (`uid`), on their session bus, from root.
pub fn as_linux_user(
    uid: u32,
    name: &str,
    (program, args): (String, Vec<String>),
) -> (String, Vec<String>) {
    let mut all = vec![
        "-u".to_string(),
        name.into(),
        "--".into(),
        "env".into(),
        format!("DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus"),
        program,
    ];
    all.extend(args);
    ("runuser".into(), all)
}

/// One Windows command line (for `CreateProcessAsUserW`): arguments with spaces are wrapped in
/// double quotes, and a double quote inside one becomes a single quote so it can't end it.
pub fn windows_command_line((program, args): &(String, Vec<String>)) -> String {
    std::iter::once(program)
        .chain(args)
        .map(|a| {
            let a = a.replace('"', "'");
            if a.is_empty() || a.contains([' ', '\t']) {
                format!("\"{a}\"")
            } else {
                a
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Show `text` as a system notification (best effort; never blocks).
pub fn notify(text: &str) {
    let (program, args) = notification_command(DesktopOs::current(), text);
    let _ = std::process::Command::new(program).args(args).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_services_warning_names_the_time_12_hour() {
        use chrono::TimeZone;
        let due_at = chrono::Local
            .with_ymd_and_hms(2026, 1, 5, 17, 0, 0)
            .unwrap()
            .with_timezone(&chrono::Utc);
        let warning = cloister_core::ShutdownWarning {
            minutes: 15,
            due_at,
        };
        assert_eq!(
            warning_text(&warning),
            "Shutdown Time in 15 minutes, at 5:00 PM."
        );
    }

    #[test]
    fn every_desktop_gets_a_notification_with_the_text() {
        let text = "Shutdown Time in 15 minutes, at 17:00.";
        for os in [DesktopOs::MacOs, DesktopOs::Linux, DesktopOs::Windows] {
            let (_, args) = notification_command(os, text);
            assert!(args.iter().any(|a| a.contains(text)), "{os:?}");
        }
    }

    #[test]
    fn the_service_shows_it_in_the_users_session() {
        let mac = as_mac_console_user(501, notification_command(DesktopOs::MacOs, "hi"));
        assert_eq!(mac.0, "/bin/launchctl");
        assert_eq!(
            mac.1[..7],
            [
                "asuser",
                "501",
                "/usr/bin/sudo",
                "-u",
                "#501",
                "/usr/bin/osascript",
                "-e"
            ]
        );
        let linux = as_linux_user(1000, "ana", notification_command(DesktopOs::Linux, "hi"));
        assert_eq!(
            linux,
            (
                "runuser".to_string(),
                [
                    "-u",
                    "ana",
                    "--",
                    "env",
                    "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus",
                    "notify-send",
                    "--app-name=Cloister",
                    "Cloister",
                    "hi"
                ]
                .map(String::from)
                .to_vec()
            )
        );
        let line = windows_command_line(&notification_command(
            DesktopOs::Windows,
            "Shutdown Time in 5 minutes.",
        ));
        assert!(line
            .starts_with("powershell.exe -NoProfile -WindowStyle Hidden -Command \"[Windows.UI"));
        assert!(line.ends_with("\""));
        assert_eq!(line.matches('"').count(), 2, "only the script's own quotes");
    }

    #[test]
    fn quotes_cant_break_out_of_the_script() {
        let (_, mac) = notification_command(DesktopOs::MacOs, r#"a" & do shell script "x"#);
        assert!(!mac[1].contains(r#"a" &"#));
        let (_, win) = notification_command(DesktopOs::Windows, "it's'; Remove-Item x; '");
        assert!(win[4].contains("it''s''; Remove-Item x; ''"));
    }
}
