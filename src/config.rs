use crate::device::{same_id, Band, Device, Kind, Reading, Scan};
use crate::notices;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

pub const DEFAULT_SETTINGS_WIDTH: u32 = 600;
pub const DEFAULT_SETTINGS_HEIGHT: u32 = 650;
pub const DEFAULT_LOGO_SIZE: u32 = 100;

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    #[serde(skip_serializing_if = "is_false")]
    pub tiles: bool,
    pub language: String,
    pub tray_orientation: u8,
    pub colored_icon: bool,
    pub autostart: bool,
    pub notifications: bool,
    pub low_threshold: u8,
    pub repeat_minutes: u32,
    #[serde(rename = "panel_width", skip_serializing)]
    legacy_width: Option<u32>,
    #[serde(default)]
    pub panel_scale: u32,
    pub tile_columns: u32,
    pub panel_position: u8,
    #[serde(skip_serializing_if = "is_true")]
    pub tray_animations: bool,
    #[serde(rename = "history_enabled", skip_serializing)]
    legacy_history_enabled: Option<bool>,
    pub history_hidden: bool,
    pub history_count: u32,
    pub history: Vec<crate::notices::Note>,
    pub devices: Vec<Selected>,
    #[serde(skip_serializing_if = "default_width")]
    pub settings_width: u32,
    #[serde(skip_serializing_if = "default_height")]
    pub settings_height: u32,
    #[serde(skip_serializing_if = "default_logo")]
    pub logo_size: u32,
    #[serde(skip_serializing_if = "is_false")]
    pub dev_tab: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub lock_window_size: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub auto_check_updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: String::new(),
            tiles: false,
            language: String::new(),
            tray_orientation: 2,
            colored_icon: true,
            autostart: true,
            notifications: true,
            low_threshold: 15,
            repeat_minutes: 60,
            legacy_width: None,
            panel_scale: 100,
            tile_columns: 3,
            panel_position: 0,
            tray_animations: true,
            legacy_history_enabled: None,
            history_hidden: false,
            history_count: 3,
            history: Vec::new(),
            devices: Vec::new(),
            settings_width: DEFAULT_SETTINGS_WIDTH,
            settings_height: DEFAULT_SETTINGS_HEIGHT,
            logo_size: DEFAULT_LOGO_SIZE,
            dev_tab: false,
            lock_window_size: true,
            auto_check_updates: false,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Selected {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<crate::device::GeneratedName>,
    pub kind: Kind,
    pub source: String,
    #[serde(default)]
    pub reading: Reading,
    #[serde(default)]
    pub last_notified: u64,
    #[serde(skip)]
    pub notified_at: Option<std::time::Instant>,
}

impl Selected {
    pub fn display_name(&self, catalog: &crate::i18n::Catalog) -> String {
        self.generated
            .as_ref()
            .map_or_else(|| self.name.clone(), |g| g.display(catalog))
    }
}

impl Config {
    pub fn restore_intervals(&mut self, now: u64) -> bool {
        let start = std::time::Instant::now();
        let mut changed = false;
        for d in &mut self.devices {
            if d.last_notified > now {
                d.last_notified = now;
                changed = true;
            }
            if d.last_notified != 0 {
                d.notified_at =
                    start.checked_sub(std::time::Duration::from_secs(now - d.last_notified));
            }
        }
        changed
    }

    pub fn set_panel_scale(&mut self, percent: u32) {
        self.panel_scale = (percent.clamp(75, 150) + 2) / 5 * 5;
    }

    pub fn set_tile_columns(&mut self, columns: u32) {
        self.tile_columns = columns.clamp(3, 6);
    }

    pub fn normalize_metrics(&mut self) {
        let width = self.legacy_width.take().unwrap_or(300);
        self.set_panel_scale(if self.panel_scale == 0 {
            (width.clamp(280, 800) + 7) / 15 * 5
        } else {
            self.panel_scale
        });
        self.set_tile_columns(self.tile_columns);
        self.settings_width = self.settings_width.clamp(360, 2200);
        self.settings_height = self.settings_height.clamp(240, 1800);
        self.logo_size = self.logo_size.clamp(32, 256);
    }

    pub fn record_window_size(&mut self, width: u32, height: u32) -> bool {
        if self.lock_window_size {
            return false;
        }
        let previous = (self.settings_width, self.settings_height);
        self.settings_width = width;
        self.settings_height = height;
        self.normalize_metrics();
        previous != (self.settings_width, self.settings_height)
    }

    pub fn reset_dev(&mut self) {
        self.reset_window_settings();
        self.auto_check_updates = false;
    }

    fn reset_window_settings(&mut self) {
        self.settings_width = DEFAULT_SETTINGS_WIDTH;
        self.settings_height = DEFAULT_SETTINGS_HEIGHT;
        self.logo_size = DEFAULT_LOGO_SIZE;
        self.lock_window_size = true;
    }

    pub fn normalize_history(&mut self) {
        let count = if self.legacy_history_enabled.take() == Some(false) {
            0
        } else {
            self.history_count
        };
        self.set_history_count(count);
    }

    pub fn set_notifications(&mut self, enabled: bool) {
        self.notifications = enabled;
        if !enabled {
            self.history.clear();
        }
    }

    pub fn history_enabled(&self) -> bool {
        self.notifications && self.history_count > 0
    }

    pub fn set_history_count(&mut self, count: u32) {
        self.history_count = count.min(notices::LIMIT as u32);
        notices::trim(&mut self.history, self.history_count as usize);
    }

    pub fn record_notice(&mut self, message: String, at: u64, test: bool) -> bool {
        if !self.notifications {
            return false;
        }
        notices::push(
            &mut self.history,
            self.history_count as usize,
            message,
            at,
            test,
        )
    }

    pub fn reset_appearance(&mut self) {
        let defaults = Self::default();
        self.language = defaults.language;
        self.theme = defaults.theme;
        self.tiles = defaults.tiles;
        self.tray_orientation = defaults.tray_orientation;
        self.colored_icon = defaults.colored_icon;
        self.panel_scale = defaults.panel_scale;
        self.tile_columns = defaults.tile_columns;
        self.panel_position = defaults.panel_position;
        self.tray_animations = defaults.tray_animations;
        self.legacy_history_enabled = None;
        self.history_hidden = defaults.history_hidden;
        self.set_history_count(defaults.history_count);
        self.reset_window_settings();
        self.dev_tab = false;
    }

    pub fn add(&mut self, device: &Device) {
        if self.devices.iter().any(|d| device.matches_id(&d.id)) {
            return;
        }
        self.devices.push(Selected {
            id: device.id.clone(),
            name: device.name.clone(),
            generated: device.generated.clone(),
            kind: device.kind,
            source: device.source.clone(),
            reading: device.reading.clone(),
            last_notified: 0,
            notified_at: None,
        });
    }

    pub fn move_device(&mut self, id: &str, to: usize) -> bool {
        let Some(from) = self.devices.iter().position(|device| device.id == id) else {
            return false;
        };
        if from == to || to >= self.devices.len() {
            return false;
        }
        let device = self.devices.remove(from);
        self.devices.insert(to, device);
        true
    }

    pub fn observe(&mut self, scan: &Scan) -> bool {
        let mut changed = false;
        let mut index = 0;
        while index < self.devices.len() {
            let selected = &self.devices[index];
            let fresh = scan.find(&selected.id);
            let duplicate = self.devices[..index].iter().position(|earlier| {
                same_id(&earlier.id, &selected.id)
                    || fresh.is_some_and(|row| {
                        scan.find(&earlier.id)
                            .is_some_and(|other| std::ptr::eq(row, other))
                    })
            });
            if let Some(earlier) = duplicate {
                let removed = self.devices.remove(index);
                let kept = &mut self.devices[earlier];
                kept.last_notified = kept.last_notified.max(removed.last_notified);
                kept.notified_at = kept.notified_at.max(removed.notified_at);
                changed = true;
            } else {
                index += 1;
            }
        }
        for selected in &mut self.devices {
            let current = scan.find(&selected.id);
            if let Some(row) = current.filter(|d| {
                d.id != selected.id && d.native_id.is_some() && d.id.contains(":usb-serial:")
            }) {
                selected.id.clone_from(&row.id);
                changed = true;
            }
            if let Some(fresh) =
                current.filter(|d| d.has_reading() && d.reading != selected.reading)
            {
                selected.reading = fresh.reading.clone();
                changed = true;
            } else if selected.source == "KDE Connect"
                && selected.reading.charging
                && current.is_none()
            {
                selected.reading.charging = false;
                changed = true;
            }
        }
        changed
    }

    pub fn minimum(&self) -> Option<Band> {
        self.devices.iter().filter_map(|d| d.reading.band()).min()
    }
}

fn default_width(value: &u32) -> bool {
    *value == DEFAULT_SETTINGS_WIDTH
}
fn default_height(value: &u32) -> bool {
    *value == DEFAULT_SETTINGS_HEIGHT
}
fn default_logo(value: &u32) -> bool {
    *value == DEFAULT_LOGO_SIZE
}
fn is_false(value: &bool) -> bool {
    !*value
}
fn is_true(value: &bool) -> bool {
    *value
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join(crate::channel::SLUG)
}

pub fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").is_file()
}

pub fn desktop_config_dir() -> PathBuf {
    let variable = if in_flatpak() {
        "HOST_XDG_CONFIG_HOME"
    } else {
        "XDG_CONFIG_HOME"
    };
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
}

#[derive(Debug)]
pub enum LoadError {
    Read(std::io::Error),
    Decode(serde_json::Error),
}

impl LoadError {
    pub fn message(&self, catalog: &crate::i18n::Catalog) -> String {
        match self {
            Self::Read(e) => {
                catalog.failure("SHINPI-CONFIG-READ", "Could not read settings: {}", e)
            }
            Self::Decode(e) => catalog.failure(
                "SHINPI-CONFIG-DECODE",
                "Settings are invalid. The original file was preserved: {}",
                e,
            ),
        }
    }
}

pub fn load() -> Result<Config, LoadError> {
    load_from(&config_dir().join("config.json"))
}

fn load_from(path: &std::path::Path) -> Result<Config, LoadError> {
    let mut config: Config = match fs::read(path) {
        Ok(bytes) => {
            // Serde also accepts positional arrays for structs, including [] with defaults.
            // Decode objects directly so duplicate fields still produce a parse error.
            if !bytes.trim_ascii_start().starts_with(b"{") {
                return Err(LoadError::Decode(serde::de::Error::custom(
                    "expected a JSON object",
                )));
            }
            serde_json::from_slice(&bytes).map_err(LoadError::Decode)?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !path.is_symlink() => {
            Config::default()
        }
        Err(e) => return Err(LoadError::Read(e)),
    };
    match config.language.as_str() {
        "ru" => config.language = "Russian".into(),
        "en" => config.language = "English".into(),
        _ => {}
    }
    if config.panel_position > 8 {
        config.panel_position = 0;
    }
    config.normalize_metrics();
    config.normalize_history();
    config.tray_orientation = config.tray_orientation.min(3);
    config.low_threshold = config.low_threshold.min(100);
    config.repeat_minutes = config.repeat_minutes.clamp(1, 10080);
    for device in &mut config.devices {
        device.reading.percent = device.reading.percent.filter(|p| *p <= 100);
    }
    Ok(config)
}

pub fn save(config: &Config) -> std::io::Result<()> {
    save_in(&config_dir(), config)
}

fn save_in(dir: &std::path::Path, config: &Config) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(config)?;
    fs::create_dir_all(dir)?;
    let pid = std::process::id();
    let mut attempt = 0;
    let (temporary, mut file) = loop {
        let path = dir.join(format!("config.json.tmp.{pid}.{attempt}"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => break (path, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt < 128 => {
                attempt += 1
            }
            Err(e) => return Err(e),
        }
    };
    let result = file
        .write_all(&bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, dir.join("config.json")));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn autostart_path() -> PathBuf {
    desktop_config_dir()
        .join("autostart")
        .join(format!("{}.desktop", crate::channel::ID))
}

fn launch_command() -> std::io::Result<String> {
    if in_flatpak() || std::env::var_os("FLATPAK_ID").is_some() {
        return Ok(format!("flatpak run {}", crate::channel::ID));
    }
    let exe = match std::env::var_os("APPIMAGE").filter(|p| !p.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => std::env::current_exe()?,
    };
    let path = exe
        .to_str()
        .filter(|s| !s.contains(['\n', '\r']))
        .ok_or_else(|| std::io::Error::other("Invalid executable path"))?;
    let mut quoted = String::new();
    for ch in path.chars() {
        match ch {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '$' | '`' => {
                quoted.push_str(r"\\");
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    Ok(format!("\"{quoted}\""))
}

fn autostart_entry(command: &str) -> String {
    let (name, id) = (crate::channel::NAME, crate::channel::ID);
    format!("[Desktop Entry]\nType=Application\nName={name}\nExec={command}\nIcon={id}\nTerminal=false\nStartupNotify=false\nX-KDE-StartupNotify=false\nX-KDE-autostart-after=panel\n")
}

pub fn apply_autostart(
    enabled: bool,
    path: &std::path::Path,
    explicit: bool,
) -> std::io::Result<bool> {
    sync_autostart(path, &launch_command()?, enabled, explicit)
}

fn sync_autostart(
    path: &std::path::Path,
    command: &str,
    enabled: bool,
    explicit: bool,
) -> std::io::Result<bool> {
    let current = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if let Some(text) = &current {
        let old = text
            .lines()
            .find_map(|line| line.strip_prefix("Exec="))
            .unwrap_or_default();
        let hidden = text
            .lines()
            .any(|line| line.trim().eq_ignore_ascii_case("Hidden=true"));
        if hidden && !explicit {
            return Ok(false);
        }
        let same_format = old == command || (old.starts_with('"') && command.starts_with('"'));
        let normalized: String = text
            .lines()
            .filter(|line| !line.trim().eq_ignore_ascii_case("Hidden=true"))
            .map(|line| format!("{line}\n"))
            .collect();
        if path.is_symlink() || !same_format || normalized != autostart_entry(old) {
            if explicit && (enabled || (!hidden && old == command)) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "Autostart entry belongs to another installation.",
                ));
            }
            return Ok(!hidden && enabled && old == command);
        }
        if !enabled {
            fs::remove_file(path)?;
            return Ok(false);
        }
        if old == command && !hidden {
            return Ok(true);
        }
    }
    if !enabled {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let entry = autostart_entry(command);
    if current.is_none() {
        fs::File::create_new(path)?.write_all(entry.as_bytes())?;
    } else {
        fs::write(path, entry)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_profile_survives_resize_and_two_restarts() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../packaging/tests/profile.json")).unwrap();
        let mut raw = fixture["config"].clone();
        raw["settings_width"] = 640.into();
        raw["language"] = "Russian".into();
        let dir = std::env::temp_dir().join(format!("shinpi-profile-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("config.json");
        fs::write(&path, raw.to_string()).unwrap();
        let mut cfg = load_from(&path).unwrap();
        assert_eq!(cfg.settings_width, 640);
        cfg.settings_width = 713;
        for _ in 0..2 {
            save_in(&dir, &cfg).unwrap();
            cfg = load_from(&path).unwrap();
            assert_eq!(cfg.settings_width, 713);
            assert_eq!(cfg.language, "Russian");
            assert!(!cfg.autostart && !cfg.lock_window_size && !cfg.tray_animations);
            for (key, value) in fixture["config"].as_object().unwrap() {
                assert_eq!(&serde_json::to_value(&cfg).unwrap()[key], value, "{key}");
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn loading_is_read_only_even_when_the_profile_is_broken() {
        let dir = std::env::temp_dir().join(format!("shinpi-load-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("config.json");
        let backup = dir.join("config.json.bak");
        assert!(load_from(&path).unwrap().devices.is_empty());
        assert!(!path.exists());
        fs::write(&backup, "{}").unwrap();
        for invalid in [
            "{",
            "[]",
            " \t\n[]",
            r#"["dark"]"#,
            "null",
            r#"{"theme":"dark","theme":"light"}"#,
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(matches!(load_from(&path), Err(LoadError::Decode(_))));
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
            assert_eq!(fs::read_to_string(&backup).unwrap(), "{}");
        }
        assert!(matches!(load_from(&dir), Err(LoadError::Read(_))));
        for (code, language) in [("ru", "Russian"), ("en", "English"), ("French", "French")] {
            let raw = format!(r#"{{"language":"{code}","panel_width":308}}"#);
            fs::write(&path, &raw).unwrap();
            let cfg = load_from(&path).unwrap();
            assert_eq!(cfg.language, language);
            assert_eq!(cfg.panel_scale, 105);
            assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_never_truncates_a_leftover_and_cleans_up_only_its_own_failed_write() {
        use std::os::unix::fs::PermissionsExt;
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("shinpi-write-{pid}"));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("config.json");
        let legacy = dir.join("config.json.tmp");
        let collision = dir.join(format!("config.json.tmp.{pid}.0"));
        let own = dir.join(format!("config.json.tmp.{pid}.1"));
        fs::write(&legacy, b"legacy").unwrap();
        fs::write(&collision, b"previous").unwrap();
        // Renaming a file onto a directory must fail, even for privileged test users.
        fs::create_dir(&path).unwrap();
        assert!(save_in(&dir, &Config::default()).is_err());
        assert!(!own.exists());
        fs::remove_dir(&path).unwrap();
        let cfg = Config {
            language: "Russian".into(),
            ..Config::default()
        };
        save_in(&dir, &cfg).unwrap();
        assert_eq!(load_from(&path).unwrap().language, "Russian");
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        assert!(!own.exists());
        assert_eq!(fs::read(&legacy).unwrap(), b"legacy");
        assert_eq!(fs::read(&collision).unwrap(), b"previous");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_width_rounds_to_the_nearest_scale_step() {
        for width in 280u32..=800 {
            let mut cfg = Config {
                legacy_width: Some(width),
                panel_scale: 0,
                ..Config::default()
            };
            cfg.normalize_metrics();
            let expected = (75u32..=150)
                .step_by(5)
                .min_by_key(|scale| width.abs_diff(3 * scale))
                .unwrap();
            assert_eq!(cfg.panel_scale, expected, "width {width}");
        }
    }

    #[test]
    fn autostart_respects_kde_and_the_other_package_in_both_launch_orders() {
        let dir = std::env::temp_dir().join(format!("shinpi-autostart-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("shinpi.desktop");
        let appimage = "\"/Applications/Shinpi.AppImage\"";
        let flatpak = "flatpak run io.github.yrmuq.shinpi";
        for (first, second) in [(appimage, flatpak), (flatpak, appimage)] {
            assert!(sync_autostart(&path, first, true, false).unwrap());
            assert!(!sync_autostart(&path, second, true, false).unwrap());
            assert!(sync_autostart(&path, second, true, true).is_err());
            assert!(!sync_autostart(&path, second, false, true).unwrap());
            assert_eq!(fs::read_to_string(&path).unwrap(), autostart_entry(first));
            assert!(!sync_autostart(&path, first, false, true).unwrap());
            assert!(!path.exists());
        }
        let hidden = format!("{}Hidden=true\n", autostart_entry(appimage));
        fs::write(&path, &hidden).unwrap();
        assert!(!sync_autostart(&path, appimage, true, false).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), hidden);
        assert!(sync_autostart(&path, appimage, true, true).unwrap());
        let moved = "\"/New Path/Shinpi.AppImage\"";
        assert!(sync_autostart(&path, moved, true, false).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), autostart_entry(moved));
        let custom = format!("{}OnlyShowIn=KDE;\n", autostart_entry(moved));
        fs::write(&path, &custom).unwrap();
        assert!(sync_autostart(&path, moved, false, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), custom);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn offline_phone_keeps_its_level_and_recovers_charging_on_reconnect() {
        let mut cfg = Config::default();
        let mut phone = Device::new("one".into(), "Phone".into(), Kind::Phone, "KDE Connect");
        phone.reading.percent = Some(42);
        phone.reading.charging = true;
        cfg.add(&phone);
        let mut cfg: Config = serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert!(cfg.observe(&Scan::default()));
        assert_eq!(cfg.devices[0].reading.percent, Some(42));
        assert!(!cfg.devices[0].reading.charging);
        let mut fresh = Scan::default();
        phone.reading.percent = Some(57);
        fresh.insert(phone);
        assert!(cfg.observe(&fresh));
        assert_eq!(cfg.devices[0].reading.percent, Some(57));
        assert!(cfg.devices[0].reading.charging);
        assert!(!cfg.observe(&fresh));
    }

    #[test]
    fn startup_defaults_on_and_respects_saved_choices() {
        let mut cfg: Config = serde_json::from_str("{}").unwrap();
        assert!(cfg.autostart && cfg.history_enabled());
        cfg.autostart = false;
        cfg.notifications = false;
        let restored: Config = serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert!(!restored.autostart && !restored.history_enabled());
        let dir = std::env::temp_dir().join(format!("shinpi-startup-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("shinpi.desktop");
        apply_autostart(true, &path, true).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("\nExec="));
        apply_autostart(false, &path, true).unwrap();
        assert!(!path.exists());
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn switching_off_erases_history_but_keeps_limits_and_blocks_tests() {
        let mut cfg = Config::default();
        cfg.set_history_count(7);
        assert!(cfg.record_notice("battery".into(), 1, false));
        cfg.set_notifications(false);
        assert!(!cfg.record_notice("test".into(), 2, true));
        assert!(!cfg.record_notice("late".into(), 3, false));
        assert!(!cfg.history_enabled());
        cfg.set_notifications(true);
        assert!(cfg.history_enabled() && cfg.history.is_empty());
        assert_eq!(cfg.history_count, 7);
    }

    #[test]
    fn panel_preferences_migrate_once_and_snap_to_supported_values() {
        for (json, scale, columns) in [
            (r#"{"panel_width":360}"#, 120, 3),
            (r#"{"panel_width":800}"#, 150, 3),
            (
                r#"{"panel_width":360,"panel_scale":108,"tile_columns":2}"#,
                110,
                3,
            ),
            (r#"{"panel_scale":50,"tile_columns":20}"#, 75, 6),
        ] {
            let mut cfg: Config = serde_json::from_str(json).unwrap();
            cfg.normalize_metrics();
            assert_eq!((cfg.panel_scale, cfg.tile_columns), (scale, columns));
            assert!(!serde_json::to_string(&cfg).unwrap().contains("panel_width"));
        }
    }

    #[test]
    fn recent_notifications_limits_storage_and_dismissal_does_not_reveal_old_entries() {
        use std::time::{Duration, Instant};

        let mut config = Config::default();
        config.set_history_count(5);
        for at in 1..=6 {
            assert!(config.record_notice(at.to_string(), at, false));
        }
        // An older config could store more records than the displayed count.
        let mut saved = serde_json::to_value(&config).unwrap();
        saved["history_count"] = 3.into();
        let mut config: Config = serde_json::from_value(saved).unwrap();
        config.normalize_history();
        assert_eq!(
            config
                .history
                .iter()
                .map(|note| note.at)
                .collect::<Vec<_>>(),
            [4, 5, 6]
        );
        assert!(config.record_notice("New notice".into(), 7, true));
        assert_eq!(
            config
                .history
                .iter()
                .map(|note| note.at)
                .collect::<Vec<_>>(),
            [5, 6, 7]
        );

        let dismissed = config.history[1].id;
        let now = Instant::now();
        assert!(notices::dismiss(&mut config.history, dismissed, now));
        assert!(notices::remove_dismissed(
            &mut config.history,
            now + Duration::from_secs(1)
        ));
        config.set_history_count(5);
        assert_eq!(
            config
                .history
                .iter()
                .map(|note| note.at)
                .collect::<Vec<_>>(),
            [5, 7]
        );
        config.set_history_count(0);
        assert!(!config.record_notice("While disabled".into(), 8, false));
        config.set_history_count(3);
        assert!(config.history.is_empty());
    }

    #[test]
    fn device_order_and_tile_layout_persist_together() {
        let mut config = Config::default();
        assert!(!config.tiles);
        for name in ["Mouse", "Keyboard", "Headset"] {
            config.add(&Device::new(name.into(), name.into(), Kind::Other, "test"));
        }
        config.devices[0].reading.percent = Some(20);
        config.devices[0].last_notified = 123;
        config.tiles = true;
        assert!(config.move_device("test:Mouse", 2));
        assert!(!config.move_device("test:Mouse", 2));
        assert!(!config.move_device("test:Mouse", 3));
        assert!(!config.move_device("test:Missing", 0));

        let mut restored: Config =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert!(restored.tiles);
        let names = restored
            .devices
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["Keyboard", "Headset", "Mouse"]);
        assert_eq!(restored.devices[2].reading.percent, Some(20));
        assert_eq!(restored.devices[2].last_notified, 123);
        restored.reset_appearance();
        assert!(!restored.tiles);
        assert_eq!(restored.devices[2].name, "Mouse");
    }
    #[test]
    fn notification_count_replaces_the_old_enable_switch() {
        for (json, expected) in [
            (r#"{"history_count":0}"#, 0),
            (r#"{"history_count":7}"#, 7),
            (r#"{"history_enabled":false,"history_count":7}"#, 0),
            (r#"{"history_enabled":true,"history_count":7}"#, 7),
            (r#"{"history_count":100}"#, 20),
        ] {
            let mut config: Config = serde_json::from_str(json).unwrap();
            config.normalize_history();
            assert_eq!(config.history_count, expected);
            let saved = serde_json::to_string(&config).unwrap();
            assert!(!saved.contains("history_enabled"));
            assert_eq!(
                serde_json::from_str::<Config>(&saved)
                    .unwrap()
                    .history_count,
                expected
            );
        }
    }
    #[test]
    fn dev_settings_round_trip_and_resets_preserve_device_and_notification_data() {
        let mut config: Config = serde_json::from_str("{}").unwrap();
        let json = serde_json::to_string(&config).unwrap();
        for key in [
            "settings_width",
            "settings_height",
            "logo_size",
            "dev_tab",
            "auto_check_updates",
            "tray_animations",
        ] {
            assert!(!json.contains(key));
        }
        assert!(!config.auto_check_updates);
        config.settings_width = 10;
        config.settings_height = 5000;
        config.logo_size = 1;
        config.dev_tab = true;
        config.lock_window_size = false;
        config.auto_check_updates = true;
        config.theme = "dark".into();
        config.language = "Russian".into();
        config.panel_scale = 125;
        config.tile_columns = 5;
        config.panel_position = 8;
        assert!(config.tray_animations);
        config.tray_animations = false;
        config.autostart = false;
        config.low_threshold = 42;
        config.repeat_minutes = 120;
        let mut device = Device::new("mouse".into(), "My mouse".into(), Kind::Mouse, "UPower");
        device.reading.percent = Some(10);
        config.add(&device);
        config.devices[0].last_notified = 123;
        config.record_notice("Kept notice".into(), 123, false);
        config.normalize_metrics();
        let mut restored: Config =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(
            (
                restored.settings_width,
                restored.settings_height,
                restored.logo_size
            ),
            (360, 1800, 32)
        );
        assert!(restored.dev_tab);
        assert!(!restored.lock_window_size);
        assert!(restored.auto_check_updates && !restored.tray_animations);
        assert!(restored.record_window_size(800, 700));
        assert!(!restored.record_window_size(800, 700));
        restored.reset_dev();
        assert!(restored.lock_window_size);
        assert!(!restored.auto_check_updates);
        assert!(!restored.record_window_size(900, 800));
        assert!(restored.dev_tab);
        assert_eq!(restored.theme, "dark");
        assert_eq!((restored.panel_scale, restored.tile_columns), (125, 5));
        assert_eq!(restored.panel_position, 8);
        assert!(!restored.tray_animations);
        assert_eq!(
            (
                restored.settings_width,
                restored.settings_height,
                restored.logo_size
            ),
            (600, 650, 100)
        );
        restored.auto_check_updates = true;
        restored.reset_appearance();
        assert!(restored.auto_check_updates);
        assert!(!restored.dev_tab);
        assert!(restored.theme.is_empty() && restored.language.is_empty());
        assert_eq!((restored.panel_scale, restored.tile_columns), (100, 3));
        assert_eq!(restored.panel_position, 0);
        assert!(restored.tray_animations);
        assert!(!restored.autostart);
        assert!(restored.notifications);
        assert_eq!((restored.low_threshold, restored.repeat_minutes), (42, 120));
        assert_eq!(restored.devices[0].name, "My mouse");
        assert_eq!(restored.devices[0].reading.percent, Some(10));
        assert_eq!(restored.devices[0].last_notified, 123);
        assert_eq!(restored.history[0].message, "Kept notice");
        assert_eq!(restored.history[0].at, 123);
    }

    #[test]
    fn reconnect_updates_the_saved_row_and_merges_an_existing_duplicate() {
        let port = "sys:/sys/devices/pci0000:00/usb1/1-2/1-2:1.0/0003:046D:C53F";
        let source = "USB HID · HID++";
        let mut old = Device::new(format!("{port}.000A"), "Mouse".into(), Kind::Mouse, source);
        old.reading.percent = Some(20);
        let mut current = old.clone();
        current.id = format!("{source}:{port}.000B");
        current.reading.percent = Some(100);
        let mut config = Config::default();
        config.add(&old);
        config.devices[0].name = "My mouse".into();
        config.devices[0].kind = Kind::Other;
        config.devices[0].last_notified = 123;

        config.add(&current);
        assert_eq!(config.devices.len(), 1);
        let mut legacy_duplicate = config.devices[0].clone();
        legacy_duplicate.id = current.id.clone();
        config.devices.push(legacy_duplicate);

        let mut scan = Scan::default();
        scan.insert(current);
        assert!(config.observe(&scan));
        assert_eq!(config.devices.len(), 1);
        let selected = &config.devices[0];
        assert_eq!(selected.id, old.id);
        assert_eq!(selected.name, "My mouse");
        assert_eq!(selected.kind, Kind::Other);
        assert_eq!(selected.reading.percent, Some(100));
        assert_eq!(selected.last_notified, 123);
        assert!(!config.observe(&scan));
    }

    #[test]
    fn selection_is_per_source_and_keeps_last_reading_and_customization() {
        let mut config: Config = serde_json::from_str("{\"theme\":\"dark\"}").unwrap();
        assert!(config.devices.is_empty());
        assert!(config.colored_icon);
        config.normalize_metrics();
        assert_eq!((config.panel_scale, config.tile_columns), (100, 3));
        assert_eq!(config.panel_position, 0);
        assert_eq!(config.history_count, 3);
        assert!(!config.history_hidden && config.history_count > 0);
        assert!(config.history.is_empty());
        let mut a = Device::new("mouse".into(), "Mouse".into(), Kind::Mouse, "UPower");
        a.reading.percent = Some(12);
        let mut b = a.clone();
        b.id = "HID:mouse".into();
        b.reading.percent = Some(85);
        config.add(&a);
        config.add(&a);
        config.add(&b);
        config.devices[0].name = "My mouse".into();
        config.devices[0].kind = Kind::Other;
        config.observe(&Scan {
            devices: vec![b.clone()],
            warnings: vec![],
        });
        assert_eq!(config.devices.len(), 2);
        assert_eq!(config.minimum(), Some(Band::Low));
        a.reading.percent = Some(60);
        config.observe(&Scan {
            devices: vec![a],
            warnings: vec![],
        });
        let restored: Config =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(restored.devices[0].name, "My mouse");
        assert_eq!(restored.devices[0].kind, Kind::Other);
        assert_eq!(restored.devices[0].reading.percent, Some(60));
        assert_eq!(restored.minimum(), Some(Band::High));
    }
}
