use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Mutex;

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::paths::{self, LegacyRoots, Root};
use crate::shell::{ModuleId, ModuleSet};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub launch_at_login: bool,
    pub fit_mode: FitMode,
    /// One request to GitHub when the app opens, stated in Settings. Off
    /// means Spiral never checks on its own.
    pub auto_update_check: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    Fill,
    Fit,
    Center,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            launch_at_login: false,
            fit_mode: FitMode::Fill,
            auto_update_check: true,
        }
    }
}

pub struct SettingsState(pub Mutex<Settings>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub launch_at_login: bool,
    pub auto_update_check: bool,
    pub fit_mode: FitMode,
    #[serde(default)]
    pub analytics_opt_out: bool,
}

impl GeneralSettings {
    pub fn read(shell: &ShellSettings, wallpaper: &Settings) -> Self {
        Self {
            launch_at_login: shell.launch_at_login,
            auto_update_check: shell.auto_update_check,
            fit_mode: wallpaper.fit_mode,
            analytics_opt_out: shell.analytics_opt_out,
        }
    }
}

pub fn apply_general(
    root: &Root,
    shell: &mut ShellSettings,
    wallpaper: &mut Settings,
    next: &GeneralSettings,
) -> Result<GeneralSettings, String> {
    let mut next_shell = shell.clone();
    next_shell.launch_at_login = next.launch_at_login;
    next_shell.auto_update_check = next.auto_update_check;
    next_shell.analytics_opt_out = next.analytics_opt_out;
    let mut next_wallpaper = wallpaper.clone();
    next_wallpaper.fit_mode = next.fit_mode;
    let fit_changed = wallpaper.fit_mode != next.fit_mode;
    if fit_changed {
        save(root, &next_wallpaper)?;
    }
    if *shell != next_shell {
        if let Err(err) = next_shell.save(root) {
            if fit_changed {
                let _ = save(root, wallpaper);
            }
            return Err(err);
        }
    }
    *shell = next_shell;
    *wallpaper = next_wallpaper;
    Ok(GeneralSettings::read(shell, wallpaper))
}

pub fn load(root: &Root) -> Settings {
    read_or_set_aside(&root.settings_json(), |_| true).unwrap_or_default()
}

pub fn save(root: &Root, settings: &Settings) -> Result<(), String> {
    write_json(&root.settings_json(), settings)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    serde_json::to_vec_pretty(value)
        .map_err(std::io::Error::from)
        .and_then(|mut json| {
            json.push(b'\n');
            paths::write_atomic(path, &json)
        })
        .map_err(|err| format!("settings_failed:{err}"))
}

/// A file that cannot be read or fails `valid` is renamed to `<name>.bad`, so
/// the next save does not destroy it.
fn read_or_set_aside<T: DeserializeOwned>(path: &Path, valid: impl Fn(&T) -> bool) -> Option<T> {
    let read = fs::read(path);
    if matches!(&read, Err(err) if err.kind() == ErrorKind::NotFound) {
        return None;
    }
    let value = read
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(valid);
    if value.is_none() {
        let _ = fs::rename(path, path.with_extension("json.bad"));
    }
    value
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenameChoice {
    Pending,
    Declined,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellSettings {
    pub schema: u32,
    pub modules: ModuleSet,
    pub picker_done: bool,
    pub last_module: ModuleId,
    pub launch_at_login: bool,
    pub auto_update_check: bool,
    #[serde(default)]
    pub analytics_opt_out: bool,
    pub rename_choice: RenameChoice,
}

impl ShellSettings {
    pub fn load_or_derive(root: &Root, legacy: &LegacyRoots) -> Self {
        if let Some(settings) = read_or_set_aside(&root.spiral_json(), Self::is_consistent) {
            return settings;
        }
        let derived = derive(root, legacy);
        let _ = derived.save(root);
        derived
    }

    pub fn save(&self, root: &Root) -> Result<(), String> {
        write_json(&root.spiral_json(), self)
    }

    fn is_consistent(&self) -> bool {
        self.schema == 1 && self.modules.contains(self.last_module)
    }
}

fn derive(root: &Root, legacy: &LegacyRoots) -> ShellSettings {
    let evidence = (root.has_wallpaper_files(), legacy.has_data());
    let wallpaper = load(root);
    let modules = match evidence {
        (true, false) => ModuleSet::new([ModuleId::Wallpaper]),
        (false, true) => ModuleSet::new([ModuleId::Resume]),
        _ => ModuleSet::new([ModuleId::Wallpaper, ModuleId::Resume]),
    }
    .expect("preselect is non-empty");
    ShellSettings {
        schema: 1,
        last_module: modules.iter().next().expect("preselect is non-empty"),
        modules,
        picker_done: false,
        launch_at_login: wallpaper.launch_at_login,
        auto_update_check: wallpaper.auto_update_check,
        analytics_opt_out: false,
        rename_choice: RenameChoice::Pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::scratch;

    fn pair() -> (Root, LegacyRoots) {
        let root = Root::at(scratch("settings"));
        let legacy = LegacyRoots::at(scratch("settings-legacy"));
        (root, legacy)
    }

    fn bad(path: std::path::PathBuf) -> Vec<u8> {
        fs::read(path.with_extension("json.bad")).unwrap()
    }

    #[test]
    fn preselect_follows_the_evidence_table() {
        let cases = [
            (true, true, vec![ModuleId::Wallpaper, ModuleId::Resume]),
            (true, false, vec![ModuleId::Wallpaper]),
            (false, true, vec![ModuleId::Resume]),
            (false, false, vec![ModuleId::Wallpaper, ModuleId::Resume]),
        ];
        for (wallpaper, resume, expect) in cases {
            let (root, legacy) = pair();
            if wallpaper {
                fs::create_dir_all(root.thumbs()).unwrap();
            }
            if resume {
                fs::write(legacy.resume_json(), b"{}").unwrap();
            }
            let settings = ShellSettings::load_or_derive(&root, &legacy);
            assert_eq!(settings.modules.iter().collect::<Vec<_>>(), expect);
            assert!(!settings.picker_done);
            assert_eq!(settings.last_module, expect[0]);
            assert_eq!(settings.schema, 1);
            assert_eq!(settings.rename_choice, RenameChoice::Pending);
            assert!(root.spiral_json().is_file());
        }
    }

    #[test]
    fn wallpaper_evidence_includes_wallpapers_and_resume_evidence_includes_models() {
        let (root, legacy) = pair();
        fs::create_dir_all(root.wallpapers()).unwrap();
        let wallpaper_only = ShellSettings::load_or_derive(&root, &legacy);
        assert_eq!(
            wallpaper_only.modules.iter().collect::<Vec<_>>(),
            vec![ModuleId::Wallpaper]
        );

        let (root, legacy) = pair();
        fs::create_dir_all(legacy.models()).unwrap();
        let resume_only = ShellSettings::load_or_derive(&root, &legacy);
        assert_eq!(
            resume_only.modules.iter().collect::<Vec<_>>(),
            vec![ModuleId::Resume]
        );

        let (root, legacy) = pair();
        fs::write(legacy.engine_json(), b"{}").unwrap();
        let from_engine = ShellSettings::load_or_derive(&root, &legacy);
        assert_eq!(
            from_engine.modules.iter().collect::<Vec<_>>(),
            vec![ModuleId::Resume]
        );
    }

    #[test]
    fn derive_copies_login_flags_and_does_not_skip_the_picker() {
        let (root, legacy) = pair();
        save(
            &root,
            &Settings {
                launch_at_login: true,
                fit_mode: FitMode::Fit,
                auto_update_check: false,
            },
        )
        .unwrap();
        let before = fs::read(root.settings_json()).unwrap();
        let settings = ShellSettings::load_or_derive(&root, &legacy);
        assert_eq!(fs::read(root.settings_json()).unwrap(), before);
        assert!(settings.launch_at_login);
        assert!(!settings.auto_update_check);
        assert!(!settings.picker_done);
        assert_eq!(
            settings.modules.iter().collect::<Vec<_>>(),
            vec![ModuleId::Wallpaper]
        );
    }

    #[test]
    fn a_saved_shell_file_is_not_derived_again() {
        let (root, legacy) = pair();
        let mut settings = ShellSettings::load_or_derive(&root, &legacy);
        settings.picker_done = true;
        settings.modules = ModuleSet::new([ModuleId::Wallpaper]).unwrap();
        settings.last_module = ModuleId::Wallpaper;
        settings.save(&root).unwrap();
        fs::write(legacy.resume_json(), b"{}").unwrap();
        let again = ShellSettings::load_or_derive(&root, &legacy);
        assert!(again.picker_done);
        assert_eq!(
            again.modules.iter().collect::<Vec<_>>(),
            vec![ModuleId::Wallpaper]
        );
    }

    #[test]
    fn a_corrupt_shell_file_is_kept_and_the_picker_returns() {
        let (root, legacy) = pair();
        fs::write(root.spiral_json(), b"{").unwrap();
        let settings = ShellSettings::load_or_derive(&root, &legacy);
        assert!(!settings.picker_done);
        assert_eq!(bad(root.spiral_json()), b"{");
        assert!(root.spiral_json().is_file());
        let saved: ShellSettings =
            serde_json::from_str(&fs::read_to_string(root.spiral_json()).unwrap()).unwrap();
        assert!(saved.is_consistent());
    }

    #[test]
    fn general_settings_round_trip_login_update_check_and_fit() {
        let (root, legacy) = pair();
        save(
            &root,
            &Settings {
                launch_at_login: false,
                fit_mode: FitMode::Fill,
                auto_update_check: true,
            },
        )
        .unwrap();
        let mut shell = ShellSettings::load_or_derive(&root, &legacy);
        let mut wallpaper = load(&root);
        let next = GeneralSettings {
            launch_at_login: true,
            auto_update_check: false,
            fit_mode: FitMode::Fit,
            analytics_opt_out: false,
        };
        let stored = apply_general(&root, &mut shell, &mut wallpaper, &next).unwrap();
        assert_eq!(stored, next);
        let again = GeneralSettings::read(&shell, &wallpaper);
        assert_eq!(again, next);
        let on_disk = load(&root);
        assert_eq!(on_disk.fit_mode, FitMode::Fit);
        let shell_again = ShellSettings::load_or_derive(&root, &legacy);
        assert!(shell_again.launch_at_login);
        assert!(!shell_again.auto_update_check);
        assert!(!shell_again.picker_done);
        let json = serde_json::to_string(&again).unwrap();
        assert_eq!(
            json,
            r#"{"launchAtLogin":true,"autoUpdateCheck":false,"fitMode":"fit","analyticsOptOut":false}"#
        );
    }

    #[test]
    fn general_settings_round_trip_the_opt_out_flag() {
        let (root, legacy) = pair();
        let missing = r#"{"schema":1,"modules":["wallpaper"],"picker_done":true,"last_module":"wallpaper","launch_at_login":false,"auto_update_check":true,"rename_choice":"pending"}"#;
        fs::write(root.spiral_json(), missing).unwrap();
        let mut shell = ShellSettings::load_or_derive(&root, &legacy);
        assert!(!shell.analytics_opt_out);
        let mut wallpaper = load(&root);
        let opted_out = GeneralSettings {
            launch_at_login: false,
            auto_update_check: true,
            fit_mode: FitMode::Fill,
            analytics_opt_out: true,
        };
        let stored = apply_general(&root, &mut shell, &mut wallpaper, &opted_out).unwrap();
        assert!(stored.analytics_opt_out);
        assert!(ShellSettings::load_or_derive(&root, &legacy).analytics_opt_out);
        let mut shell = ShellSettings::load_or_derive(&root, &legacy);
        let sharing = GeneralSettings {
            launch_at_login: false,
            auto_update_check: true,
            fit_mode: FitMode::Fill,
            analytics_opt_out: false,
        };
        apply_general(&root, &mut shell, &mut wallpaper, &sharing).unwrap();
        assert!(!ShellSettings::load_or_derive(&root, &legacy).analytics_opt_out);
    }

    #[test]
    fn a_failed_save_changes_nothing() {
        let (root, legacy) = pair();
        let mut shell = ShellSettings::load_or_derive(&root, &legacy);
        let mut wallpaper = load(&root);
        let before = GeneralSettings::read(&shell, &wallpaper);
        // A folder in the way makes the rename onto spiral.json fail.
        fs::remove_file(root.spiral_json()).unwrap();
        fs::create_dir_all(root.spiral_json().join("x")).unwrap();
        let next = GeneralSettings {
            launch_at_login: false,
            auto_update_check: false,
            fit_mode: FitMode::Center,
            analytics_opt_out: true,
        };
        assert!(apply_general(&root, &mut shell, &mut wallpaper, &next).is_err());
        assert_eq!(GeneralSettings::read(&shell, &wallpaper), before);
        assert_eq!(load(&root).fit_mode, FitMode::Fill);
    }

    #[test]
    fn a_damaged_wallpaper_file_is_kept_aside() {
        let (root, legacy) = pair();
        fs::write(root.settings_json(), b"{\"fitMode\":\"ce").unwrap();
        let settings = ShellSettings::load_or_derive(&root, &legacy);
        assert_eq!(
            settings.modules.iter().collect::<Vec<_>>(),
            vec![ModuleId::Wallpaper],
            "it still shows Wallpaper was used"
        );
        save(&root, &load(&root)).unwrap();
        assert_eq!(bad(root.settings_json()), b"{\"fitMode\":\"ce");
    }

    #[test]
    fn a_shell_file_that_is_not_text_is_kept_aside() {
        let (root, legacy) = pair();
        fs::write(root.spiral_json(), [0xff, 0xfe]).unwrap();
        ShellSettings::load_or_derive(&root, &legacy);
        assert_eq!(bad(root.spiral_json()), [0xff, 0xfe]);
    }

    #[test]
    fn an_inconsistent_shell_file_is_kept_and_derived_again() {
        let (root, legacy) = pair();
        let text = r#"{"schema":1,"modules":["wallpaper"],"picker_done":true,"last_module":"resume","launch_at_login":false,"auto_update_check":true,"rename_choice":"pending"}"#;
        fs::write(root.spiral_json(), text).unwrap();
        let settings = ShellSettings::load_or_derive(&root, &legacy);
        assert!(!settings.picker_done);
        assert_eq!(bad(root.spiral_json()), text.as_bytes());
    }
}
