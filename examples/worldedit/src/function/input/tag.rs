// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inline compounds in block patterns use the same syntax and replacement
//! rules as DefaultBlockParser. Keep only owned bytes past the parse call.
use super::{Argument, Parsed};
use crate::{Result, extent::schematic::snbt::syntax};
use fabric::{
    java::{JByteArray, JObject, Java},
    server::{blocks::MAX_ENTITY_BYTES, commands::Context},
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.BlockLiteral",
    name = "encode",
    descriptor = "(ILjava/lang/String;[BI)[B"
)]
fn encode<'a>(
    java: &mut Java<'_, 'a>,
    state: i32,
    text: &str,
    inherited: &JObject<'a>,
    limit: i32,
) -> fabric::Result<JObject<'a>> {
}

pub(super) struct Budget(usize);

impl Budget {
    pub fn new() -> Self {
        Self(MAX_ENTITY_BYTES)
    }
    fn available(&self, base: usize) -> Option<usize> {
        // Reserve framing as well as payload. Charge inherited reads too:
        // many weighted pos1 entries can all merge the same large root.
        self.0.checked_sub(8)?.checked_sub(base)
    }
    pub fn apply(
        &mut self,
        source: &mut Context,
        block: &mut Parsed,
        text: &str,
        input: &str,
        arg: Argument<'_>,
    ) -> Result<()> {
        let invalid = |failure: String| {
            arg.unknown(format!(
                "Invalid NBT Data in input: '{input}'. Error: {failure}"
            ))
        };
        let validated = syntax::first_tag(text).map_err(invalid)?;
        let oversized = || arg.invalid("Block entity data exceeds the pattern limit.");
        let inherited = block.tag.as_deref().unwrap_or_default();
        let limit = self.available(inherited.len()).ok_or_else(oversized)?;
        if inherited.len() > limit || validated.encode_utf16().count() > 65_536 {
            return Err(oversized());
        }
        let bytes = source
            .with_java(|java| {
                let base = java.env.byte_array_from_slice(inherited)?;
                let data = encode(java, block.state.raw(), validated, &base, limit as i32)?;
                if data.is_null() {
                    return Ok(None);
                }
                let data = java.env.cast_local::<JByteArray>(data)?;
                java.env.convert_byte_array(&data).map(Some)
            })?
            .ok_or_else(|| invalid("Invalid compound NBT".into()))?;
        if bytes.len() == 1 {
            return Err(oversized());
        }
        self.0 = limit.checked_sub(bytes.len()).ok_or_else(oversized)?;
        block.tag = (!bytes.is_empty()).then(|| bytes.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inherited_work_and_encoded_payload_share_a_bounded_frame() {
        for (size, base, expected) in [
            (7, 0, None),
            (8, 0, Some(0)),
            (9, 2, None),
            (1000, 490, Some(502)),
            (1000, usize::MAX, None),
        ] {
            assert_eq!(Budget(size).available(base), expected);
        }
    }
}
