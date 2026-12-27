// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! RandomStatePatternParser and BlockCategoryPatternParser. Resolve registry
//! members at bind time, sample the compact state list locally per visit.
use super::{BlockCatalog, Context, Error, Noise, Pattern, Result, StateId};
use crate::function::{
    input::{Argument, Reader},
    split_state,
};
use fabric::java::{JByteArray, JObject, Java};

/// Count across all weighted alternatives, not per tag. A full 26.4.1
/// vanilla block-state registry fits inside one such pool.
pub(super) const MAX_STATES: usize = 65_536;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.RegistryEntries",
    name = "patternStates",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;ZILjava/lang/String;I)[B"
)]
fn pattern_states<'a>(
    java: &mut Java<'_, 'a>,
    level: &JObject<'a>,
    tag: &str,
    every: bool,
    sample: i32,
    fixed: &str,
    limit: i32,
) -> fabric::Result<JObject<'a>> {
}

pub(super) fn choices(
    blocks: &mut BlockCatalog,
    source: &mut Context,
    input: &str,
    arg: &str,
    remaining: &mut usize,
    reader: &mut Reader,
) -> Result<Pattern> {
    let (tag, every, sample, fixed) = if let Some(name) = input.strip_prefix("##") {
        let (every, id) = name
            .strip_prefix('*')
            .map_or((false, name), |id| (true, id));
        (id.to_lowercase(), every, -1, String::new())
    } else {
        let raw = &input[1..];
        let parsed = reader.read(blocks, source, raw, Argument::Pattern(arg))?;
        let id = parsed.state;
        let Some(fixed) = &parsed.fixed else {
            return Ok(Pattern::literal(parsed));
        };
        let fields: Vec<_> = fixed
            .iter()
            .filter_map(|s| s.split_once('=').map(|p| p.0))
            .collect();
        let (_, canonical) = split_state(&blocks.info(source, id)?.name);
        if fields.len() == canonical.split(',').filter(|s| !s.is_empty()).count() {
            return Ok(Pattern::literal(parsed));
        }
        (String::new(), true, id.raw(), fields.join(","))
    };
    let overflow = || Error::bad_value(arg, "Too many block states in the pattern.", "any pattern");
    if *remaining == 0 {
        return Err(overflow());
    }
    let bytes = source
        .with_level_java(|java, level| {
            let raw = pattern_states(java, level, &tag, every, sample, &fixed, *remaining as i32)?;
            if raw.is_null() {
                return Ok(None);
            }
            let array = java.env.cast_local::<JByteArray>(raw)?;
            java.env.convert_byte_array(&array).map(Some)
        })?
        .ok_or_else(overflow)?;
    decode(&bytes, &tag, arg, remaining)
}

fn decode(bytes: &[u8], tag: &str, arg: &str, remaining: &mut usize) -> Result<Pattern> {
    if bytes == (-1i32).to_be_bytes() {
        return Err(Error::bad_value(
            arg,
            format!("Tag name '{tag}' was not recognized."),
            "any pattern",
        ));
    }
    if bytes.is_empty() {
        let id = if tag.contains(':') {
            tag.to_owned()
        } else {
            format!("minecraft:{tag}")
        };
        return Err(Error::bad_value(
            arg,
            format!("Tag name '{id}' has no contents."),
            "any pattern",
        ));
    }
    let malformed = || Error::message("Invalid block pattern registry response.");
    let count = bytes.len() / 4;
    if !bytes.len().is_multiple_of(4) || count > *remaining {
        return Err(malformed());
    }
    let mut entries = Vec::with_capacity(count);
    for &word in bytes.as_chunks::<4>().0 {
        entries.push(StateId::from_raw(i32::from_be_bytes(word)).ok_or_else(malformed)?);
    }
    *remaining -= count;
    Ok(if count == 1 {
        Pattern::Block(entries[0])
    } else {
        Pattern::States {
            ids: entries.into_boxed_slice(),
            noise: Noise::new(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::BlockVector3 as Point;
    #[test]
    fn pools_charge_each_occurrence_and_reject_malformed_frames() {
        let mut remaining = 6;
        for bytes in [
            &[][..],
            &[0, 0, 1],
            &[255; 4],
            &[255, 255, 255, 253],
            &[0; 28],
        ] {
            assert!(decode(bytes, "logs", "pattern", &mut remaining).is_err())
        }
        assert_eq!(remaining, 6);
        let frame = [0, 0, 0, 7, 0, 0, 2, 0, 0, 0, 0, 42];
        let Pattern::States { ids, .. } =
            decode(&frame, "logs", "pattern", &mut remaining).unwrap()
        else {
            panic!()
        };
        let mut parsed = Pattern::States {
            ids,
            noise: Noise::seeded(43),
        };
        let samples = (0..256)
            .map(|_| parsed.sample(Point::ZERO).state.raw())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(samples, std::collections::BTreeSet::from([7, 42, 512]));
        assert_eq!(remaining, 3);
        assert!(matches!(
            decode(&frame[..4], "logs", "pattern", &mut remaining),
            Ok(Pattern::Block(_))
        ));
        assert!(decode(&frame, "logs", "pattern", &mut remaining).is_err());
        assert_eq!(remaining, 2);
    }
}
