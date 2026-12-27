// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockStateMaskParser and Blocks.resolveProperties. An unknown value has
//! no effect on the other requested properties of the same block type.
use super::{BlockInfo, Context, Error, Java, Result, StateId, matches_type, split_state};
use crate::util::numbers::integer;
use fabric::server::blocks::BlockProperty;
use std::collections::HashMap;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.MaterialMasks",
    name = "propertyKind"
)]
fn property_kind(java: &mut Java, state: i32, key: &str) -> fabric::Result<i32> {}

#[derive(Debug)]
pub(super) struct StateMask {
    strict: bool,
    requested: HashMap<String, String>,
    resolved: HashMap<String, Vec<String>>,
}

impl StateMask {
    pub(super) fn parse(input: &str, strict: bool, arg: &str) -> Result<Self> {
        let malformed =
            || Error::bad_value(arg, format!("Bad state format in {input}"), "any mask");
        let mut requested = HashMap::new();
        for field in input.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (key, value) = field.split_once('=').ok_or_else(malformed)?;
            if value.contains('=') || requested.insert(key.to_owned(), value.to_owned()).is_some() {
                return Err(malformed());
            }
        }
        Ok(Self {
            strict,
            requested,
            resolved: HashMap::new(),
        })
    }

    fn resolve(
        requested: &HashMap<String, String>,
        properties: &[BlockProperty],
        mut kind: impl FnMut(&str) -> fabric::Result<i32>,
    ) -> fabric::Result<Vec<String>> {
        let mut checks = Vec::new();
        for prop in properties {
            let Some(raw) = requested.get(&prop.name) else {
                continue;
            };
            let canonical;
            let value = if prop.values.contains(raw) {
                raw
            } else {
                // Only noncanonical spellings need the underlying property class.
                canonical = match kind(&prop.name)? {
                    1 => raw.eq_ignore_ascii_case("true").to_string(),
                    2 => {
                        let Some(n) = integer(raw) else { continue };
                        n.to_string()
                    }
                    3 => raw.to_uppercase().to_ascii_lowercase(),
                    _ => continue,
                };
                if !prop.values.contains(&canonical) {
                    continue;
                }
                &canonical
            };
            checks.push(format!("{}={value}", prop.name));
        }
        Ok(checks)
    }

    pub(super) fn matches(
        &mut self,
        info: &BlockInfo,
        source: &mut Context,
        state: StateId,
    ) -> Result<bool> {
        let (id, _) = split_state(&info.name);
        let checks = if let Some(checks) = self.resolved.get(id) {
            checks
        } else {
            let properties = source.block_properties(id)?.unwrap_or_default();
            let checks = resolve_properties(&self.requested, &properties, source, state)?;
            self.resolved.entry(id.to_owned()).or_insert(checks)
        };
        // Upstream strict mode only requires one property to resolve. Every
        // resolved property must match in both modes.
        Ok((!self.strict || !checks.is_empty()) && matches_type(info, id, checks))
    }
}

/// Both BlockStateMask and StateApplyingPattern use Blocks.resolveProperties.
pub(in crate::function) fn resolve_properties(
    requested: &HashMap<String, String>,
    properties: &[BlockProperty],
    source: &mut Context,
    state: StateId,
) -> fabric::Result<Vec<String>> {
    StateMask::resolve(requested, properties, |key| {
        source.with_java(|java| property_kind(java, state.raw(), key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(name: &str, values: &[&str]) -> BlockProperty {
        BlockProperty {
            name: name.to_owned(),
            values: values.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn invalid_pairs_are_errors_but_empty_segments_are_ignored() {
        for input in ["bad", "a==b", "a=b,a=b"] {
            assert!(StateMask::parse(input, true, "mask").is_err());
        }
        assert_eq!(
            StateMask::parse(",a=b,,", false, "mask")
                .unwrap()
                .requested
                .len(),
            1
        );
        assert!(
            StateMask::parse("", true, "mask")
                .unwrap()
                .requested
                .is_empty()
        );
    }

    #[test]
    fn resolve_uses_property_classes_only_for_noncanonical_values() {
        let request = StateMask::parse(
            "type=DOUBLE,layers=+８,facing=WEST,lit=no,missing=2,wet=true",
            true,
            "mask",
        )
        .unwrap();
        let properties = [
            prop("type", &["bottom", "double"]),
            prop("layers", &["1", "8"]),
            prop("facing", &["north", "west"]),
            prop("lit", &["true", "false"]),
            prop("wet", &["true", "false"]),
        ];
        let checks = StateMask::resolve(&request.requested, &properties, |key| {
            Ok(match key {
                "lit" => 1,
                "layers" => 2,
                "facing" => 3,
                "type" => 0,
                _ => panic!("unexpected kind lookup"),
            })
        })
        .unwrap();
        assert_eq!(checks, ["layers=8", "facing=west", "lit=false", "wet=true"]);
    }
}
