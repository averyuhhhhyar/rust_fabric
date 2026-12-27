// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The Fabric backend reads config/worldedit/worldedit.properties. Keep
//! settings bound to the current server thread, just like LocalSession.
use cap_std::{ambient_authority, fs::Dir};
use fabric::server::commands::Context;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::{self, Read},
    path::{Path, PathBuf},
    rc::Rc,
};

#[derive(Debug)]
pub(crate) struct Settings {
    pub selection: String,
    pub navigation: String,
    pub navigation_distance: u32,
    pub vertical_height: i32,
    pub max_radius: i32,
    pub butcher_default_radius: i32,
    pub butcher_max_radius: i32,
    pub max_brush_radius: i32,
    pub max_super_pickaxe_size: i32,
    pub pickaxe_drop: bool,
    pub pickaxe_many_drop: bool,
    pub save_dir: String,
    pub script_dir: String,
    pub snapshot_dir: String,
    pub experimental_snapshots: bool,
    pub server_cui: bool,
    pub navigation_glass: bool,
    pub default_change_limit: i32,
    pub max_change_limit: i32,
    pub history_size: i32,
    pub calculation_timeout: i32,
    pub max_calculation_timeout: i32,
    pub default_max_polygon_points: i32,
    pub max_polygon_points: i32,
    pub default_max_polyhedron_points: i32,
    pub max_polyhedron_points: i32,
    pub creative_enable: bool,
    pub cheat_mode: bool,
    pub disallowed_blocks: Option<String>,
    pub default_locale: String,
    // Expose only public adapter settings, never the raw user properties.
    pub platform_options: BTreeMap<String, String>,
}

const NAVIGATION_DISTANCE: u32 = 50;
const VERTICAL_HEIGHT: i32 = 256;
const MAX_RADIUS: i32 = -1;
const MIN_HISTORY: i32 = 15;

/// Reload affects the next nonempty edit, not an existing undo/redo cursor.
pub(crate) fn history_size() -> usize {
    CURRENT.with_borrow(|entry| {
        entry
            .as_ref()
            .map_or(MIN_HISTORY, |settings| settings.history_size) as usize
    })
}
// PropertiesConfiguration defaults to LocalConfiguration's value when
// worldedit.properties has no entry, including a fresh Fabric installation.
const MAX_BRUSH_RADIUS: i32 = 6;
const MAX_SUPER_PICKAXE_SIZE: i32 = 5;
const CALCULATION_TIMEOUT: i32 = 100;
const MAX_CALCULATION_TIMEOUT: i32 = 300;

impl Default for Settings {
    fn default() -> Self {
        Self {
            selection: "minecraft:wooden_axe".to_owned(),
            navigation: "minecraft:compass".to_owned(),
            navigation_distance: NAVIGATION_DISTANCE,
            vertical_height: VERTICAL_HEIGHT,
            max_radius: MAX_RADIUS,
            butcher_default_radius: -1,
            butcher_max_radius: -1,
            max_brush_radius: MAX_BRUSH_RADIUS,
            max_super_pickaxe_size: MAX_SUPER_PICKAXE_SIZE,
            pickaxe_drop: true,
            pickaxe_many_drop: true,
            save_dir: "schematics".into(),
            script_dir: "craftscripts".into(),
            snapshot_dir: String::new(),
            experimental_snapshots: true,
            server_cui: true,
            navigation_glass: true,
            default_change_limit: -1,
            max_change_limit: -1,
            history_size: MIN_HISTORY,
            calculation_timeout: CALCULATION_TIMEOUT,
            max_calculation_timeout: MAX_CALCULATION_TIMEOUT,
            default_max_polygon_points: -1,
            max_polygon_points: 20,
            default_max_polyhedron_points: -1,
            max_polyhedron_points: 20,
            creative_enable: false,
            cheat_mode: false,
            disallowed_blocks: None,
            default_locale: "default".into(),
            platform_options: BTreeMap::new(),
        }
    }
}

thread_local! {
    static CONFIG_DIR:RefCell<Option<PathBuf>> = const {RefCell::new(None)};
    static CURRENT:RefCell<Option<Rc<Settings>>> = const {RefCell::new(None)};
}

pub(crate) fn bind(root: PathBuf) {
    clear();
    CONFIG_DIR.with_borrow_mut(|entry| *entry = Some(root));
}

pub(crate) fn clear() {
    CONFIG_DIR.with_borrow_mut(|entry| *entry = None);
    CURRENT.with_borrow_mut(|entry| *entry = None);
}

pub(crate) fn load(source: &mut Context) -> fabric::Result<Rc<Settings>> {
    if let Some(config) = CURRENT.with_borrow(Clone::clone) {
        return Ok(config);
    }
    Ok(load_from(&source.config_dir()?))
}

fn load_from(root: &Path) -> Rc<Settings> {
    let result = Dir::open_ambient_dir(root, ambient_authority()).and_then(|base| {
        let file = base.open("worldedit/worldedit.properties")?;
        Settings::read(file)
    });
    let config = Rc::new(result.unwrap_or_else(|error| {
        if error.kind() != io::ErrorKind::NotFound {
            eprintln!("WorldEdit could not read worldedit.properties: {error}");
        }
        Settings::default()
    }));
    CURRENT.with_borrow_mut(|entry| *entry = Some(Rc::clone(&config)));
    config
}

// Only server startup can supply the root. A call from another thread or
// with an invalid output buffer must leave both the cache and buffer alone.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PlatformSettings", abi = "panama")]
fn reload(output: &mut [i32]) -> i32 {
    if !matches!(output.len(), 12 | 14 | 16 | 18 | 23) {
        return -1;
    }
    let Some(root) = CONFIG_DIR.with_borrow(Clone::clone) else {
        return -1;
    };
    let settings = load_from(&root);
    output[..12].copy_from_slice(&[
        settings.default_change_limit,
        settings.max_change_limit,
        settings.vertical_height,
        settings.default_max_polygon_points,
        settings.max_polygon_points,
        settings.default_max_polyhedron_points,
        settings.max_polyhedron_points,
        settings.calculation_timeout,
        settings.max_calculation_timeout,
        i32::from(settings.creative_enable),
        i32::from(settings.cheat_mode),
        i32::from(settings.disallowed_blocks.is_some()),
    ]);
    if let [distance, drop_items, ..] = &mut output[12..] {
        *distance = i32::try_from(settings.navigation_distance).unwrap_or(i32::MAX);
        *drop_items = i32::from(settings.pickaxe_drop);
    }
    if output.len() >= 16 {
        output[14..16].copy_from_slice(&[settings.max_radius, settings.max_brush_radius]);
    }
    if output.len() >= 18 {
        output[16] = settings.history_size;
        output[17] = i32::from(settings.server_cui);
    }
    if output.len() == 23 {
        output[18..].copy_from_slice(&[
            settings.butcher_default_radius,
            settings.butcher_max_radius,
            settings.max_super_pickaxe_size,
            i32::from(settings.pickaxe_many_drop),
            i32::from(settings.navigation_glass),
        ]);
    }
    output.len() as i32
}

/// Keep arbitrary user text out of the numeric settings array. In particular,
/// a missing block list and an intentionally empty list have different meanings.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PlatformSettings")]
fn text(index: i32) -> String {
    CURRENT.with_borrow(|entry| match (entry, index) {
        (Some(settings), 0) => settings.default_locale.clone(),
        (Some(settings), 1) => settings.disallowed_blocks.clone().unwrap_or_default(),
        (Some(settings), 2) => settings.selection.clone(),
        (Some(settings), 3) => settings.navigation.clone(),
        (Some(settings), 4) => settings.save_dir.clone(),
        (Some(settings), 5) => settings.script_dir.clone(),
        (Some(settings), 6) => {
            serde_json::to_string(&settings.platform_options).unwrap_or_default()
        }
        _ => String::new(),
    })
}

/// Commands and mutable JVM configuration share the same inclusive limit.
/// Non-positive limits disable the check, including for an infinite radius.
#[fabric::java_export(class = "dev.rustfabric.worldedit.CommandArguments", abi = "panama")]
pub(crate) fn exceeds(maximum: i32, radius: f64) -> bool {
    maximum > 0 && radius > f64::from(maximum)
}

impl Settings {
    pub fn check_radius(&self, radius: f64) -> crate::Result<()> {
        if exceeds(self.max_radius, radius) {
            return Err(crate::Error::message(format!(
                "Maximum radius (in configuration): {}",
                self.max_radius
            )));
        }
        Ok(())
    }

    pub fn extinguish_radius(&self) -> i32 {
        if self.max_radius == -1 {
            40
        } else {
            self.max_radius.min(40)
        }
    }

    fn read(file: impl Read) -> io::Result<Self> {
        const MAX: u64 = 1024 * 1024;
        let mut bytes = Vec::new();
        file.take(MAX + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "properties file exceeds 1 MiB",
            ));
        }
        // Properties.load(InputStream) decodes Latin-1 and processes
        // backslash escapes after joining continuation lines.
        let content: String = bytes.into_iter().map(char::from).collect();
        let mut settings = Self::default();
        let mut pending = String::new();
        let mut continuing = false;
        for raw in content.replace("\r\n", "\n").split(['\r', '\n']) {
            let line = raw.trim_start_matches(WHITESPACE);
            if !continuing && line.starts_with(['#', '!']) {
                continue;
            }
            pending.push_str(line);
            continuing = line.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1;
            if continuing {
                pending.pop();
                continue;
            }
            settings.property(&pending);
            pending.clear();
        }
        settings.property(&pending);
        Ok(settings)
    }

    fn property(&mut self, line: &str) {
        let mut escaped = false;
        let separator = line.char_indices().find(|&(_, c)| {
            if escaped {
                escaped = false;
                return false;
            }
            if c == '\\' {
                escaped = true;
                return false;
            }
            c == '=' || c == ':' || WHITESPACE.contains(&c)
        });
        let (key, value) = if let Some((i, delimiter)) = separator {
            let mut value = line[i + 1..].trim_start_matches(WHITESPACE);
            if WHITESPACE.contains(&delimiter)
                && let Some(tail) = value.strip_prefix(['=', ':'])
            {
                value = tail.trim_start_matches(WHITESPACE);
            }
            (&line[..i], value)
        } else {
            // Properties.load stores a bare key with an empty value.
            (line, "")
        };
        let key = unescape(key);
        let value = unescape(value);
        match key.as_str() {
            "profile"
            | "trace-unflushed-sessions"
            | "shell-save-type"
            | "log-commands"
            | "log-file"
            | "log-format"
            | "register-help"
            | "use-inventory"
            | "use-inventory-override"
            | "use-inventory-creative-override"
            | "scripting-timeout"
            | "extended-y-limit"
            | "command-block-support" => {
                self.platform_options.insert(key, value);
            }
            "default-locale" => self.default_locale = value,
            "disallowed-blocks" => self.disallowed_blocks = Some(value),
            "use-in-creative" => {
                self.creative_enable = value.eq_ignore_ascii_case("true") || value == "1"
            }
            "cheat-mode" => self.cheat_mode = value.eq_ignore_ascii_case("true") || value == "1",
            "history-size" => {
                self.history_size = crate::util::numbers::integer(&value)
                    .unwrap_or(MIN_HISTORY)
                    .max(MIN_HISTORY)
            }
            "default-max-polygon-points" => {
                self.default_max_polygon_points =
                    crate::util::numbers::integer(&value).unwrap_or(-1)
            }
            "max-polygon-points" => {
                self.max_polygon_points = crate::util::numbers::integer(&value).unwrap_or(20)
            }
            "default-max-polyhedron-points" => {
                self.default_max_polyhedron_points =
                    crate::util::numbers::integer(&value).unwrap_or(-1)
            }
            "max-polyhedron-points" => {
                self.max_polyhedron_points = crate::util::numbers::integer(&value).unwrap_or(20)
            }
            "schematic-save-dir" => self.save_dir = value,
            "craftscript-dir" => self.script_dir = value,
            "snapshots-dir" => self.snapshot_dir = value,
            "snapshots-experimental" => {
                self.experimental_snapshots = value.eq_ignore_ascii_case("true") || value == "1"
            }
            "wand-item" => self.selection = item_id(&value),
            "nav-wand-item" => self.navigation = item_id(&value),
            "server-side-cui" => {
                self.server_cui = value.eq_ignore_ascii_case("true") || value == "1"
            }
            "nav-use-glass" => {
                self.navigation_glass = value.eq_ignore_ascii_case("true") || value == "1"
            }
            // PropertiesConfiguration.getInt reads only the last entry.
            // An invalid duplicate falls back to the original setting.
            "super-pickaxe-drop-items" => {
                self.pickaxe_drop = value.eq_ignore_ascii_case("true") || value == "1"
            }
            "super-pickaxe-many-drop-items" => {
                self.pickaxe_many_drop = value.eq_ignore_ascii_case("true") || value == "1"
            }
            "max-super-pickaxe-size" => {
                self.max_super_pickaxe_size =
                    crate::util::numbers::integer(&value).unwrap_or(MAX_SUPER_PICKAXE_SIZE)
            }
            "butcher-max-radius" => {
                self.butcher_max_radius = crate::util::numbers::integer(&value).unwrap_or(-1)
            }
            "butcher-default-radius" => {
                self.butcher_default_radius = crate::util::numbers::integer(&value).unwrap_or(-1)
            }
            "max-brush-radius" => {
                self.max_brush_radius =
                    crate::util::numbers::integer(&value).unwrap_or(MAX_BRUSH_RADIUS)
            }
            "max-radius" => {
                self.max_radius = crate::util::numbers::integer(&value).unwrap_or(MAX_RADIUS);
            }
            "default-vertical-height" => {
                self.vertical_height =
                    crate::util::numbers::integer(&value).unwrap_or(VERTICAL_HEIGHT)
            }
            "nav-wand-distance" => {
                self.navigation_distance = crate::util::numbers::integer(&value)
                    .map(|n| n.max(0) as u32)
                    .unwrap_or(NAVIGATION_DISTANCE)
            }
            "default-max-changed-blocks" => {
                self.default_change_limit = crate::util::numbers::integer(&value).unwrap_or(-1);
            }
            "max-changed-blocks" => {
                self.max_change_limit = crate::util::numbers::integer(&value).unwrap_or(-1);
            }
            "max-calculation-timeout" => {
                self.max_calculation_timeout =
                    crate::util::numbers::integer(&value).unwrap_or(MAX_CALCULATION_TIMEOUT)
            }
            "calculation-timeout" => {
                self.calculation_timeout =
                    crate::util::numbers::integer(&value).unwrap_or(CALCULATION_TIMEOUT)
            }
            _ => {}
        }
    }
}

fn item_id(value: &str) -> String {
    // Legacy conversion preserves unknown inputs. Apply PropertiesConfiguration
    // lowercasing and NamespacedRegistry lookup rules after that conversion.
    let value = crate::world::registry::convert_legacy_item(value).to_lowercase();
    if value.contains(':') {
        value
    } else {
        format!("minecraft:{value}")
    }
}

const WHITESPACE: [char; 3] = [' ', '\t', '\u{c}'];

fn unescape(input: &str) -> String {
    let mut chars = input.chars();
    let mut output = String::with_capacity(input.len());
    while let Some(c) = chars.next() {
        if c != '\\' {
            output.push(c);
            continue;
        }
        output.push(match chars.next() {
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('f') => '\u{c}',
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                u32::from_str_radix(&hex, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or(char::REPLACEMENT_CHARACTER)
            }
            Some(other) => other,
            None => break,
        });
    }
    output
}

#[cfg(test)]
mod tests {
    #[test]
    fn platform_reload_is_bound_to_the_current_server_thread() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("worldedit");
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("worldedit.properties");
        let data = concat!(
            "default-max-changed-blocks=1\nmax-changed-blocks=2\ndefault-vertical-height=3\n",
            "history-size=33\ndefault-max-polygon-points=4\nmax-polygon-points=5\n",
            "default-max-polyhedron-points=6\nmax-polyhedron-points=7\n",
            "wand-item=stick\nnav-wand-item=mod:wand\nnav-wand-distance=24\nsuper-pickaxe-drop-items=false\n",
            "max-radius=13\nmax-brush-radius=5\n",
            "butcher-default-radius=4\nbutcher-max-radius=6\nmax-super-pickaxe-size=7\n",
            "super-pickaxe-many-drop-items=0\nnav-use-glass=false\n",
            "log-file=first\nlog-file=server\\u0020events\nprofile=1\nprivate-token=omit\n",
            "schematic-save-dir=first\nschematic-save-dir = QA\\u0020Maps/set1\ncraftscript-dir=tools\n",
            "default-locale=fr_fr\ndisallowed-blocks=mod:stone, minecraft:glass\n",
            "calculation-timeout=8\nmax-calculation-timeout=9\nuse-in-creative=tRuE\ncheat-mode=1\n",
        );
        std::fs::write(&file, data).unwrap();
        bind(root.path().to_owned());
        let mut values = [42; 12];
        assert_eq!(reload(&mut values[..11]), -1);
        assert_eq!(values, [42; 12]);
        assert!(CURRENT.with_borrow(Option::is_none));
        assert_eq!(reload(&mut values), 12);
        assert_eq!(values, [1, 2, 3, 4, 5, 6, 7, 8, 9, 1, 1, 1]);
        let mut expanded = [42; 14];
        assert_eq!(reload(&mut expanded[..13]), -1);
        assert_eq!(expanded, [42; 14]);
        assert_eq!(reload(&mut expanded), 14);
        assert_eq!(expanded[..12], values);
        assert_eq!(expanded[12..], [24, 0]);
        let mut with_limits = [42; 16];
        assert_eq!(reload(&mut with_limits[..15]), -1);
        assert_eq!(with_limits, [42; 16]);
        assert_eq!(reload(&mut with_limits), 16);
        assert_eq!(with_limits[..14], expanded);
        assert_eq!(with_limits[14..], [13, 5]);
        let mut history = [42; 18];
        assert_eq!(reload(&mut history), 18);
        assert_eq!(history[..16], with_limits);
        assert_eq!(history[16..], [33, 1]);
        let mut all = [42; 23];
        assert_eq!(reload(&mut all[..22]), -1);
        assert_eq!(all, [42; 23]);
        assert_eq!(reload(&mut all), 23);
        assert_eq!(all[..18], history);
        assert_eq!(all[18..], [4, 6, 7, 0, 0]);
        assert_eq!(text(6), r#"{"log-file":"server events","profile":"1"}"#);
        assert_eq!(super::history_size(), 33);
        assert_eq!(text(2), "minecraft:stick");
        assert_eq!(text(3), "mod:wand");
        assert_eq!(text(4), "QA Maps/set1");
        assert_eq!(text(5), "tools");
        assert_eq!(text(0), "fr_fr");
        assert_eq!(text(1), "mod:stone, minecraft:glass");
        let config = CURRENT.with_borrow(Clone::clone).unwrap();
        assert_eq!(
            std::thread::spawn(|| reload(&mut [0; 12])).join().unwrap(),
            -1
        );
        std::fs::write(
            file,
            "max-polygon-points=bad\ncheat-mode=true\ncheat-mode\n",
        )
        .unwrap();
        assert_eq!(reload(&mut values), 12);
        assert_eq!(values, [-1, -1, 256, -1, 20, -1, 20, 100, 300, 0, 0, 0]);
        assert_eq!(text(0), "default");
        assert_eq!(text(1), "");
        assert_eq!(text(4), "schematics");
        assert_eq!(text(5), "craftscripts");
        assert_eq!(text(6), "{}");
        assert_eq!(config.save_dir, "QA Maps/set1");
        assert!(config.cheat_mode);
        assert!(!CURRENT.with_borrow(Clone::clone).unwrap().cheat_mode);
        clear();
        values.fill(42);
        assert_eq!(reload(&mut values), -1);
        assert_eq!(values, [42; 12]);
    }

    #[test]
    fn fabric_block_change_limits_are_independent() {
        let config =
            super::Settings::read(&b"default-max-changed-blocks=41\nmax-changed-blocks=98\n"[..])
                .unwrap();
        assert_eq!(config.default_change_limit, 41);
        assert_eq!(config.max_change_limit, 98);
        let config = super::Settings::read(&b"default-max-changed-blocks=x\n"[..]).unwrap();
        assert_eq!(config.default_change_limit, -1);
        assert_eq!(config.max_change_limit, -1);
    }

    #[test]
    fn backups_default_off_and_read_only_admin_configured_directory() {
        let options = super::Settings::default();
        assert!(options.snapshot_dir.is_empty() && options.experimental_snapshots);
        let options =
            super::Settings::read(&b"snapshots-dir=game backups\nsnapshots-experimental=0\n"[..])
                .unwrap();
        assert_eq!(options.snapshot_dir, "game backups");
        assert!(!options.experimental_snapshots);
    }

    #[test]
    fn brush_radius_uses_local_configuration_unless_explicitly_overridden() {
        let radius = |input: &str| Settings::read(input.as_bytes()).unwrap().max_brush_radius;
        assert_eq!(radius(""), 6);
        assert_eq!(radius("max-brush-radius=10"), 10);
        assert_eq!(radius("max-brush-radius=-1"), -1);
        assert_eq!(radius("max-brush-radius=10\nmax-brush-radius=abc"), 6);
    }

    #[test]
    fn radius_is_inclusive_and_extinguish_uses_bounded_default() {
        let mut config = super::Settings::default();
        assert_eq!(config.extinguish_radius(), 40);
        assert!(config.check_radius(10_000.).is_ok());
        config.max_radius = 7;
        assert_eq!(config.extinguish_radius(), 7);
        assert!(config.check_radius(7.).is_ok());
        assert!(config.check_radius(7.001).is_err());
        config.max_radius = 127;
        assert_eq!(config.extinguish_radius(), 40);
    }
    use super::*;

    #[test]
    fn java_properties_uses_the_last_value_including_bare_or_invalid_entries() {
        let properties = concat!(
            "wand-item=stick\nwand-item\n",
            "nav-wand-item=stick\nnav-wand-\\u0069tem\n",
            "nav-use-glass=true\nnav-use-glass\n",
            "nav-wand-distance=0\nnav-wand-distance=invalid\n",
            "default-vertical-height=3\ndefault-vertical-height=abc\n",
            "calculation-timeout=123\ncalculation-timeout\n",
            "max-calculation-timeout=2\nmax-calculation-timeout=2147483648"
        );
        let config = Settings::read(properties.as_bytes()).unwrap();
        assert_eq!(config.selection, "minecraft:");
        assert_eq!(config.navigation, "minecraft:");
        assert!(!config.navigation_glass);
        assert_eq!(config.vertical_height, 256);
        assert_eq!(config.max_super_pickaxe_size, 5);
        assert_eq!(
            Settings::read(&b"max-super-pickaxe-size=3\n"[..])
                .unwrap()
                .max_super_pickaxe_size,
            3
        );
        assert_eq!(config.navigation_distance, 50);
        assert_eq!(config.calculation_timeout, 100);
        assert_eq!(config.max_calculation_timeout, 300);
    }

    #[test]
    fn properties_stream_keeps_defaults_and_reads_java_escaped_separators() {
        let config=Settings::read(&b" # comment\r\nwand-item=x:y\nwand-item=MineCraft\\:STICK\r\nnav-wand-item : minecraft\\:com\\\n  p\\u0061ss\nnav-wand-distance=-4\ncalculation-timeout 75\n"[..]).unwrap();
        assert_eq!(config.selection, "minecraft:stick");
        assert_eq!(config.navigation, "minecraft:compass");
        assert_eq!(config.navigation_distance, 0);
        assert_eq!(config.calculation_timeout, 75);
        let fallback = Settings::read(io::empty()).unwrap();
        assert_eq!(fallback.selection, "minecraft:wooden_axe");
        assert_eq!(fallback.navigation_distance, 50);
        assert_eq!(fallback.vertical_height, 256);
        assert!(fallback.navigation_glass);
        let changed =
            Settings::read(&b"nav-use-glass=false\ndefault-vertical-height=32\n"[..]).unwrap();
        assert!(!changed.navigation_glass);
        assert_eq!(changed.vertical_height, 32);
        for flag in ["TrUe", "1"] {
            let input = format!("nav-use-glass={flag}");
            assert!(Settings::read(input.as_bytes()).unwrap().navigation_glass);
        }
        assert_eq!(item_id("STICK"), "minecraft:stick");
        assert_eq!(item_id("345:0"), "minecraft:compass");
        assert_eq!(item_id("271"), "minecraft:wooden_axe");
        assert_eq!(item_id("+２７１:-０"), "minecraft:wooden_axe");
        assert_eq!(item_id("mod:UNKNOWN"), "mod:unknown");
        assert!(Settings::read(io::repeat(0)).is_err());
    }

    #[test]
    fn history_size_defaults_to_fifteen_and_accepts_larger_limits() {
        for (raw, expected) in [
            ("-1", 15),
            ("0", 15),
            ("14", 15),
            ("16", 16),
            ("+３５", 35),
            ("bad", 15),
            ("2147483647", i32::MAX),
            ("2147483648", 15),
        ] {
            let mut config = super::Settings::default();
            config.property(&format!("history-size={raw}"));
            assert_eq!(config.history_size, expected);
        }
    }
}
