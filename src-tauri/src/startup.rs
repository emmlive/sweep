//! Programs that launch at login. Disabling is always reversible: on Windows we use the
//! same "StartupApproved" flags as Task Manager; on macOS we use `launchctl disable`.
//! Nothing is deleted.

use serde::Serialize;

#[derive(Serialize)]
pub struct StartupItem {
    /// Opaque id the UI sends back to toggle this item.
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
    /// System-wide items need admin rights; we show them but don't touch them.
    pub can_toggle: bool,
}

// ---------------------------------------------------------------- Windows
#[cfg(windows)]
mod imp {
    use super::StartupItem;
    use winreg::enums::*;
    use winreg::{RegKey, RegValue};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

    /// Task Manager stores 12 bytes per item; an odd first byte means "disabled".
    fn is_enabled(hive: &RegKey, sub: &str, name: &str) -> bool {
        hive.open_subkey(format!(r"{APPROVED}\{sub}"))
            .and_then(|k| k.get_raw_value(name))
            .map(|v| v.bytes.first().map(|b| b & 1 == 0).unwrap_or(true))
            .unwrap_or(true)
    }

    fn startup_folder() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
    }

    pub fn list() -> Vec<StartupItem> {
        let mut out = Vec::new();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

        for (hive, hive_name, user) in [(&hkcu, "HKCU", true), (&hklm, "HKLM", false)] {
            if let Ok(key) = hive.open_subkey(RUN) {
                for (name, _) in key.enum_values().flatten() {
                    let command: String = key.get_value(&name).unwrap_or_default();
                    out.push(StartupItem {
                        id: format!("{hive_name}|Run|{name}"),
                        enabled: is_enabled(hive, "Run", &name),
                        name,
                        command,
                        location: format!(r"{hive_name}\...\Run"),
                        can_toggle: user,
                    });
                }
            }
        }

        if let Some(folder) = startup_folder() {
            if let Ok(rd) = std::fs::read_dir(&folder) {
                for e in rd.flatten() {
                    let file = e.file_name().to_string_lossy().to_string();
                    if file.eq_ignore_ascii_case("desktop.ini") {
                        continue;
                    }
                    out.push(StartupItem {
                        id: format!("HKCU|StartupFolder|{file}"),
                        enabled: is_enabled(&hkcu, "StartupFolder", &file),
                        name: file.trim_end_matches(".lnk").to_string(),
                        command: e.path().display().to_string(),
                        location: "Startup folder".into(),
                        can_toggle: true,
                    });
                }
            }
        }
        out
    }

    pub fn set_enabled(id: &str, enabled: bool) -> Result<(), String> {
        let mut parts = id.splitn(3, '|');
        let (Some("HKCU"), Some(sub @ ("Run" | "StartupFolder")), Some(name)) = (parts.next(), parts.next(), parts.next()) else {
            return Err("This item is system-wide and needs admin rights to change.".into());
        };
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(format!(r"{APPROVED}\{sub}")).map_err(|e| e.to_string())?;
        let mut bytes = vec![0u8; 12];
        bytes[0] = if enabled { 0x02 } else { 0x03 };
        key.set_raw_value(name, &RegValue { bytes, vtype: REG_BINARY }).map_err(|e| e.to_string())
    }

    pub fn open_settings() -> Result<(), String> {
        std::process::Command::new("explorer").arg("ms-settings:startupapps").spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

// ---------------------------------------------------------------- macOS
#[cfg(target_os = "macos")]
mod imp {
    use super::StartupItem;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn uid() -> String {
        Command::new("id").arg("-u").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    }

    /// Labels the user has disabled, from `launchctl print-disabled gui/<uid>`.
    fn disabled_labels() -> Vec<String> {
        let out = Command::new("launchctl").arg("print-disabled").arg(format!("gui/{}", uid())).output();
        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        text.lines()
            .filter(|l| l.contains("=> disabled") || l.contains("=> true"))
            .filter_map(|l| l.split('"').nth(1).map(String::from))
            .collect()
    }

    fn read_plist(path: &Path) -> Option<(String, String, bool)> {
        let v = plist::Value::from_file(path).ok()?;
        let d = v.as_dictionary()?;
        let label = d.get("Label")?.as_string()?.to_string();
        let program = d
            .get("Program")
            .and_then(|p| p.as_string())
            .map(String::from)
            .or_else(|| {
                d.get("ProgramArguments")?.as_array().map(|a| {
                    a.iter().filter_map(|x| x.as_string()).collect::<Vec<_>>().join(" ")
                })
            })
            .unwrap_or_default();
        let plist_disabled = d.get("Disabled").and_then(|x| x.as_boolean()).unwrap_or(false);
        Some((label, program, plist_disabled))
    }

    fn agent_dirs() -> Vec<(PathBuf, &'static str, bool)> {
        let home = dirs::home_dir().unwrap_or_default();
        vec![
            (home.join("Library/LaunchAgents"), "Your LaunchAgents", true),
            (PathBuf::from("/Library/LaunchAgents"), "All users (LaunchAgents)", false),
            (PathBuf::from("/Library/LaunchDaemons"), "System (LaunchDaemons)", false),
        ]
    }

    pub fn list() -> Vec<StartupItem> {
        let disabled = disabled_labels();
        let mut out = Vec::new();
        for (dir, location, user) in agent_dirs() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some("plist") {
                    continue;
                }
                let Some((label, program, plist_disabled)) = read_plist(&path) else { continue };
                out.push(StartupItem {
                    id: path.display().to_string(),
                    enabled: !plist_disabled && !disabled.contains(&label),
                    name: label,
                    command: program,
                    location: location.into(),
                    can_toggle: user,
                });
            }
        }
        out
    }

    pub fn set_enabled(id: &str, enabled: bool) -> Result<(), String> {
        let path = PathBuf::from(id);
        let home = dirs::home_dir().unwrap_or_default();
        if path.parent() != Some(home.join("Library/LaunchAgents").as_path()) {
            return Err("This item is system-wide and needs admin rights to change.".into());
        }
        let (label, _, _) = read_plist(&path).ok_or("Couldn't read this item's settings file")?;
        let domain = format!("gui/{}", uid());
        let verb = if enabled { "enable" } else { "disable" };
        let status = Command::new("launchctl").arg(verb).arg(format!("{domain}/{label}")).status().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("launchctl {verb} failed"));
        }
        // Also start/stop it now rather than waiting for the next login. Errors here are
        // harmless (e.g. it was already loaded or not running).
        if enabled {
            let _ = Command::new("launchctl").arg("bootstrap").arg(&domain).arg(&path).status();
        } else {
            let _ = Command::new("launchctl").arg("bootout").arg(format!("{domain}/{label}")).status();
        }
        Ok(())
    }

    pub fn open_settings() -> Result<(), String> {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

// ---------------------------------------------------------------- other (dev only)
#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use super::StartupItem;
    pub fn list() -> Vec<StartupItem> {
        Vec::new()
    }
    pub fn set_enabled(_: &str, _: bool) -> Result<(), String> {
        Err("Not supported on this platform".into())
    }
    pub fn open_settings() -> Result<(), String> {
        Err("Not supported on this platform".into())
    }
}

pub use imp::{list, open_settings, set_enabled};
