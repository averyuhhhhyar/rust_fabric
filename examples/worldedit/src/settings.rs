// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The Fabric backend reads config/worldedit/worldedit.properties. Keep
//! settings bound to the current server thread, just like LocalSession.
use cap_std::{ambient_authority, fs::Dir};
use fabric::server::commands::Context;
use std::{
    cell::RefCell,
    io::{self, Read},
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
    pub script_dir: String,
    pub snapshot_dir: String,
    pub experimental_snapshots: bool,
    pub server_cui: bool,
    pub navigation_glass: bool,
    pub default_change_limit: i32,
    pub max_change_limit: i32,
    pub calculation_timeout: i32,
    pub max_calculation_timeout: i32,
}

const NAVIGATION_DISTANCE: u32 = 50;
const VERTICAL_HEIGHT: i32 = 256;
const MAX_RADIUS: i32 = -1;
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
            script_dir: "craftscripts".into(),
            snapshot_dir: String::new(),
            experimental_snapshots: true,
            server_cui: true,
            navigation_glass: true,
            default_change_limit: -1,
            max_change_limit: -1,
            calculation_timeout: CALCULATION_TIMEOUT,
            max_calculation_timeout: MAX_CALCULATION_TIMEOUT,
        }
    }
}

thread_local! {
    static CURRENT:RefCell<Option<Rc<Settings>>> = const {RefCell::new(None)};
}

pub(crate) fn clear() {
    CURRENT.with_borrow_mut(|entry| *entry = None);
}

pub(crate) fn load(source: &mut Context) -> fabric::Result<Rc<Settings>> {
    if let Some(config) = CURRENT.with_borrow(Clone::clone) {
        return Ok(config);
    }
    let root = source.config_dir()?;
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
    Ok(config)
}

impl Settings {
    /// WorldEdit.checkMaxRadius treats non-positive values as unlimited.
    pub fn check_radius(&self, radius: f64) -> crate::Result<()> {
        if self.max_radius > 0 && radius > f64::from(self.max_radius) {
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
}
