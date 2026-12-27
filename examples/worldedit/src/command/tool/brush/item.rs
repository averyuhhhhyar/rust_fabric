// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Apply and paint operate on World.useItem directly, outside EditSession.
//! Each use can change the next target, so hand ordered batches to the game.
use super::{Arguments, Call, Error, Geometry, Hand, Mode, Point, Region, Result, rich};
use crate::command::{arguments::direction, feedback::RED};
use fabric::{
    java::{JObject, Java},
    server::{chat::RichSpan, commands::Context},
};

const BATCH: usize = 4096;
const HEADER: usize = 4;
const PERMISSION: &str = "worldedit:brush.item";

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ItemActions",
    name = "apply",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Ljava/lang/String;[I)V"
)]
fn apply(
    java: &mut Java,
    level: &JObject<'_>,
    key: &str,
    payload: &str,
    points: &JObject<'_>,
) -> fabric::Result<()> {
}

#[derive(Debug)]
pub(super) struct UseItem {
    pub(super) mode: Mode,
    shape: Geometry,
    key: String,
    payload: String,
    direction: Point,
}

impl UseItem {
    pub(super) fn parse(
        call: &mut Call,
        args: &mut Arguments,
        shape: Geometry,
        mode: Mode,
    ) -> Result<Self> {
        if !call.source.has_permission(PERMISSION)? {
            return Err(Error::message(
                "You are not permitted to do that. Are you in the right mode?",
            ));
        }
        args.usage = Some(if matches!(mode, Mode::Paint(_)) {
            "<shape> [radius] [density] item <item> [direction]"
        } else {
            "<shape> [radius] item <item> [direction]"
        });
        let name = args.required("<item>")?;
        let (kind, tag) = split_item(name)?;
        let mut key = kind.to_lowercase();
        let mut hand = 0;
        match key.as_str() {
            "hand" | "offhand" => {
                let side = if key == "hand" { Hand::Main } else { Hand::Off };
                hand = if key == "hand" { 1 } else { 2 };
                key = call
                    .source
                    .held_item(side)?
                    .unwrap_or_else(|| "minecraft:air".into());
            }
            _ if !key.contains(':') => key.insert_str(0, "minecraft:"),
            _ => {}
        }
        if call.source.items()?.id(&key).is_none() {
            return Err(Error::bad_value(
                "<item>",
                format!("Item name '{name}' was not recognized."),
                "any item",
            ));
        }
        let payload = capture(call.source, name, hand, tag)?;
        let raw = args.next().unwrap_or("up");
        let direction = direction(Some(raw), call.pos).map_err(|_| {
            Error::bad_value(
                "[direction]",
                format!("Unknown direction: {}", raw.to_lowercase()),
                "`me` to use facing direction, or any direction",
            )
        })?;
        args.finish()?;
        call.source.reply_rich(&[
        rich("WARNING: ",RED).bold(),
        RichSpan::new("This brush simulates item usages. Its effects may not work on all platforms, may not be undo-able, and may cause strange interactions with other mods/plugins. Use at your own risk."),
    ])?;
        Ok(Self {
            shape,
            mode,
            key,
            payload,
            direction,
        })
    }

    pub(super) fn description(&self) -> String {
        let action = if matches!(self.mode, Mode::Paint(_)) {
            "scatter"
        } else {
            "set"
        };
        format!("{action} application of the item {}", self.key)
    }

    pub(super) fn click(&self, call: &mut Call, center: Point, radius: f64) -> Result<bool> {
        if !call.source.has_permission(PERMISSION)? {
            return Ok(false);
        }
        let mut batch = vec![self.direction.x, self.direction.y, self.direction.z, 0];
        if let Mode::Paint(density) = self.mode {
            // Item effects are immediate. An early placement can move the
            // surface of a later column. Only choose columns here, and have
            // the game find ground immediately before each item use.
            let bounds = self.shape.bounds(center, radius)?.bounded(call.pos);
            batch[3] = bounds.size().y;
            let (lo, hi) = (bounds.min(), bounds.max());
            let mut noise = crate::function::Noise::new();
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let top = Point::new(x, hi.y, z);
                    if (self.shape != Geometry::Cylinder
                        || self.shape.contains(top - center, radius))
                        && noise.sample(100.) <= density
                    {
                        self.queue(call, top, &mut batch)?;
                    }
                }
            }
        } else {
            Region::prepare(call, self.shape, self.mode, center, radius)?
                .visit(|offset| self.queue(call, center + offset, &mut batch))?;
        }
        self.flush(call.source, &mut batch)?;
        Ok(true)
    }

    fn queue(&self, call: &mut Call, at: Point, batch: &mut Vec<i32>) -> Result<()> {
        if at.in_world(call.pos) {
            batch.extend([at.x, at.y, at.z]);
            if batch.len() == HEADER + 3 * BATCH {
                self.flush(call.source, batch)?;
            }
        }
        Ok(())
    }

    fn flush(&self, source: &mut Context, batch: &mut Vec<i32>) -> Result<()> {
        if batch.len() > HEADER {
            source.with_level_java(|java, level| {
                let points = java.env.new_int_array(batch.len())?;
                points.set_region(java.env, 0, batch)?;
                apply(java, level, &self.key, &self.payload, &points)
            })?;
            batch.truncate(HEADER);
        }
        Ok(())
    }
}
#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ItemActions",
    name = "components",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;ILjava/lang/String;)Ljava/lang/String;"
)]
fn components(
    java: &mut Java,
    level: &JObject<'_>,
    player: &str,
    hand: i32,
    extra: &str,
) -> fabric::Result<String> {
}

fn invalid(reason: impl Into<String>) -> Error {
    Error::bad_value("<item>", reason, "any item")
}

fn split_item(name: &str) -> Result<(&str, &str)> {
    if let Some(start) = name.find('{') {
        let (kind, tag) = name.split_at(start);
        if tag.len() == 1 {
            return Err(invalid(format!(
                "Invalid format. Hanging brace at '{}'.",
                kind.encode_utf16().count()
            )));
        }
        if !tag.contains('}') {
            return Err(invalid("NBT is missing trailing '}'"));
        }
        return Ok((kind, tag));
    }
    Ok((crate::world::registry::convert_legacy_item(name), ""))
}

// The English translation for this upstream key is missing. The component
// serializer emits the original two text nodes after the formatted argument.
fn invalid_tag(input: &str, detail: &str) -> Error {
    fn component(text: &str) -> String {
        format!(
            "TextComponentImpl{{content={text}, children=[], style=Style{{color=null, obfuscated=null, bold=null, strikethrough=null, underlined=null, italic=null, clickEvent=null, hoverEvent=null, insertion=null}}}}"
        )
    }
    invalid(format!(
        "worldedit.error.invalid-nbt[{input}, {detail}{}, {}]",
        component(input),
        component(detail)
    ))
}

/// LinStringIO reads one compound and ignores subsequent tokens. Validate
/// missing names and values before Minecraft's more permissive tag parser.
/// The index refers to UTF-16 units, including quotes and escapes.
fn first_tag(tag: &str) -> std::result::Result<&str, String> {
    if tag.is_empty() {
        return Ok(tag);
    }
    let mut quote = None;
    let mut escaped = false;
    let mut depth = 0u32;
    let mut previous = ' ';
    for (offset, ch) in tag.char_indices() {
        if let Some(delimiter) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
                previous = ch;
            }
            continue;
        }
        if ch.is_whitespace() {
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '{' => depth += 1,
            '}' | ']' => {
                if matches!(previous, '{' | ':' | ',' | '[') {
                    let index = tag[..offset].encode_utf16().count();
                    let expected = if ch == '}' && matches!(previous, '{' | ',') {
                        ", expected Text"
                    } else {
                        ""
                    };
                    return Err(format!(
                        "At character index {index}: Unexpected token: '{ch}'{expected}"
                    ));
                }
                if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(&tag[..=offset]);
                    }
                }
            }
            _ => {}
        }
        previous = ch;
    }
    let end = tag.trim_end().encode_utf16().count().saturating_sub(1);
    Err(format!("At character index {end}: Unexpected end of input"))
}

fn capture(source: &mut Context, name: &str, hand: i32, tag: &str) -> Result<String> {
    if hand == 0 && tag.is_empty() {
        return Ok(String::new());
    }
    let tag = first_tag(tag).map_err(|detail| invalid_tag(name, &detail))?;
    let player = source.player_id()?.unwrap_or_default();
    let captured =
        source.with_level_java(|java, level| components(java, level, &player, hand, tag))?;
    if let Some(error) = captured.strip_prefix('!') {
        return Err(invalid_tag(name, error));
    }
    Ok(captured)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_values_are_not_valid_compounds_in_lin_string_io() {
        for (tag, index) in [
            ("{}", 1),
            ("{a:{}}", 4),
            ("{a: { }}", 6),
            ("{'😀':{}}", 7),
            ("{a:1,}", 5),
            ("{a:[{}]}", 5),
        ] {
            assert_eq!(
                first_tag(tag).unwrap_err(),
                format!("At character index {index}: Unexpected token: '}}', expected Text")
            );
        }
        assert_eq!(
            first_tag("{a:{b:2} ").unwrap_err(),
            "At character index 7: Unexpected end of input"
        );
        assert_eq!(first_tag("{a:b}}").unwrap(), "{a:b}");
        for tag in [r#"{a:"{}"}"#, r"{a:'{}'}", r"{a:'\'{}'}", "{a:[1,2]}"] {
            assert_eq!(first_tag(tag).unwrap(), tag);
        }
    }
    #[test]
    fn a_suffix_splits_before_ordinary_type_lookup_but_after_legacy_resolution() {
        for input in ["1", "1:0", "+１"] {
            assert_eq!(split_item(input).unwrap(), ("minecraft:stone", ""));
        }
        assert_eq!(split_item("1{tag:1}").unwrap(), ("1", "{tag:1}"));
        assert_eq!(
            split_item("offhand{custom:1}").unwrap(),
            ("offhand", "{custom:1}")
        );
        assert!(split_item("bad{").is_err());
        assert!(split_item("stone{a:1").is_err());
    }
}
