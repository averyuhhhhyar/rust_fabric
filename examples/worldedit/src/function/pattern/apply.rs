// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! TypeApplyingPattern copies shared properties from the existing block.
//! An explicit state list then overrides compatible values on that result.
use super::{BlockCatalog, Context, Error, Pattern, Point, Result, StateId};
use crate::function::{mask::resolve_properties, split_state};
use fabric::server::blocks::BlockProperty;
use std::collections::HashMap;

#[derive(Debug)]
pub(crate) struct Applying {
    target: Option<Pattern>,
    given: HashMap<String, String>,
    layouts: HashMap<String, Layout>,
    resolved: HashMap<(StateId, StateId), StateId>,
}

#[derive(Debug)]
struct Layout {
    properties: Vec<BlockProperty>,
    overrides: Vec<String>,
}

fn fields(input: &str, arg: &str) -> Result<HashMap<String, String>> {
    let bad = |s: &str| Error::bad_value(arg, s.to_owned(), "any pattern");
    let body = input
        .strip_suffix(']')
        .ok_or_else(|| bad("State is missing trailing ']'"))?;
    let mut fields = HashMap::new();
    if body.is_empty() {
        return Err(bad("Empty part in state"));
    }
    let body = body.trim_end_matches(',');
    if body.is_empty() {
        return Ok(fields);
    }
    for field in body.split(',') {
        if field.is_empty() {
            return Err(bad("Empty part in state"));
        }
        let (key, value) = field
            .split_once('=')
            .ok_or_else(|| bad("Missing '=' separator"))?;
        if key.is_empty() {
            return Err(bad("Empty property in state"));
        }
        if value.is_empty() {
            return Err(bad("Empty value in state"));
        }
        if fields.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(bad(&format!("Duplicate property: {key}")));
        }
    }
    Ok(fields)
}

impl Applying {
    pub(super) fn parse(
        input: &str,
        arg: &str,
        mut pattern: impl FnMut(&str) -> Result<Pattern>,
    ) -> Result<Pattern> {
        let (target, given) = if !input.starts_with('#')
            && let Some((block, body)) = input.split_once('[')
        {
            let values = fields(body, arg)?;
            let ty = if block.is_empty() {
                None
            } else {
                Some(pattern(block)?)
            };
            (ty, values)
        } else {
            (Some(pattern(input)?), HashMap::new())
        };
        Ok(Pattern::Apply(Box::new(Self {
            target,
            given,
            layouts: HashMap::new(),
            resolved: HashMap::new(),
        })))
    }

    pub(super) fn sample(
        &mut self,
        at: Point,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        before: Option<StateId>,
    ) -> Result<StateId> {
        let old = if let Some(before) = before {
            before
        } else {
            let mut raw = [-1];
            source.snapshot_points_into(&[[at.x, at.y, at.z]], &mut raw)?;
            match StateId::from_raw(raw[0]) {
                Some(id) => id,
                None => blocks.state(source, "minecraft:air", "<pattern>")?,
            }
        };
        let base = if let Some(target) = &mut self.target {
            target.sample_at(at, source, blocks, Some(old))?.state
        } else {
            old
        };
        if let Some(id) = self.resolved.get(&(old, base)) {
            return Ok(*id);
        }
        let old_name = blocks.info(source, old)?.name.clone();
        let name = &blocks.info(source, base)?.name;
        let (id, initial) = split_state(name);
        let layout = if let Some(layout) = self.layouts.get(id) {
            layout
        } else {
            let properties = source.block_properties(id)?.unwrap_or_default();
            let overrides = resolve_properties(&self.given, &properties, source, base)?;
            self.layouts.entry(id.to_owned()).or_insert(Layout {
                properties,
                overrides,
            })
        };
        let request = layout.combine(id, initial, split_state(&old_name).1);
        let result = if request == *name {
            base
        } else {
            source.block_state(&request)?.unwrap_or(base)
        };
        // A randomized target with thousands of variants can otherwise
        // accumulate a quadratic number of entries on a persistent brush.
        if self.resolved.len() < 65_536 {
            self.resolved.insert((old, base), result);
        }
        Ok(result)
    }
}

impl Layout {
    fn combine(&self, id: &str, base: &str, old: &str) -> String {
        if base.is_empty() {
            return id.to_owned();
        }
        let mut out = String::from(id);
        out.push('[');
        for (i, entry) in base.split(',').enumerate() {
            if i > 0 {
                out.push(',')
            }
            let Some((key, _)) = entry.split_once('=') else {
                out.push_str(entry);
                continue;
            };
            let matches = |s: &&str| s.split_once('=').is_some_and(|p| p.0 == key);
            if let Some(pair) = self.overrides.iter().map(String::as_str).find(matches) {
                out.push_str(pair);
            } else if let Some(pair) = old.split(',').find(matches)
                && let Some((_, value)) = pair.split_once('=')
                && self
                    .properties
                    .iter()
                    .any(|p| p.name == key && p.values.iter().any(|s| s == value))
            {
                out.push_str(pair);
            } else {
                out.push_str(entry);
            }
        }
        out.push(']');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn applying_fields_parse_before_block_lookup() {
        for text in ["", "]", "x]", "x=]", "=x]", "x=1,x=2]", "x=1,,y=a]"] {
            assert!(fields(text, "test").is_err(), "{text}");
        }
        for text in ["axis=x]", "axis=x,,]"] {
            assert_eq!(fields(text, "test").unwrap()["axis"], "x");
        }
        assert_eq!(fields("axis=x=y]", "test").unwrap()["axis"], "x=y");
    }
    #[test]
    fn explicit_values_win_over_shared_values_and_unsupported_old_values_are_ignored() {
        let prop = |key: &str, values: &[&str]| BlockProperty {
            name: key.into(),
            values: values.iter().map(|s| s.to_string()).collect(),
        };
        let layout = Layout {
            properties: vec![
                prop("half", &["bottom", "top"]),
                prop("facing", &["east", "west"]),
            ],
            overrides: vec!["half=bottom".into()],
        };
        assert_eq!(
            layout.combine("stairs", "facing=west,half=top", "facing=east,half=top"),
            "stairs[facing=east,half=bottom]"
        );
        assert_eq!(
            layout.combine("stairs", "facing=west,half=top", "facing=up"),
            "stairs[facing=west,half=bottom]"
        );
        assert_eq!(layout.combine("stone", "", "axis=z"), "stone");
    }
}
