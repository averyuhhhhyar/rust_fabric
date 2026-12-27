// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ItemFactory and item brushes share the same legacy and suffix grammar.

use crate::util::numbers::integer;

pub(super) fn numeric(input: &str) -> Option<(i32, i32)> {
    let (id, data) = input.split_once(':').unwrap_or((input, "0"));
    Some((integer(id)?, integer(data)?))
}

#[derive(Debug, PartialEq)]
pub(crate) enum Syntax {
    Hanging(usize),
    Missing,
}

pub(crate) fn split(input: &str) -> Result<(&str, &str), Syntax> {
    let Some(start) = input.find('{') else {
        return Ok((input, ""));
    };
    if start + 1 == input.len() {
        return Err(Syntax::Hanging(input[..start].encode_utf16().count()));
    }
    // The upstream preflight checks the entire input. Parsing the compound
    // itself, including any misplaced closing brace, happens after lookup.
    if !input.contains('}') {
        return Err(Syntax::Missing);
    }
    Ok(input.split_at(start))
}

/// Write the UTF-16 end of the name and, for numeric input, its two signed
/// components. Resolve those numbers against the caller's live LegacyMapper.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ItemArguments", abi = "panama")]
fn layout(raw: &[u16], legacy: bool, fields: &mut [i32]) -> i32 {
    let [end, id, data] = fields else {
        return -3;
    };
    let Ok(length) = i32::try_from(raw.len()) else {
        return -3;
    };
    // Every unpaired surrogate occupies one position. The adapter takes both
    // substrings from the original String and never returns a replacement.
    let input = String::from_utf16_lossy(raw);
    let (name, tag) = match split(&input) {
        Err(Syntax::Hanging(offset)) => {
            *end = offset as i32;
            return -1;
        }
        Err(Syntax::Missing) => return -2,
        Ok(parts) => parts,
    };
    *end = if tag.is_empty() {
        length
    } else {
        name.encode_utf16().count() as i32
    };
    if legacy
        && tag.is_empty()
        && let Some(pair) = numeric(name)
    {
        (*id, *data) = pair;
        3
    } else if name.eq_ignore_ascii_case("hand") {
        1
    } else if name.eq_ignore_ascii_case("offhand") {
        2
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_lookup_uses_the_whole_input_and_the_parser_flag() {
        let mut fields = [0; 3];
        for (text, legacy, expected) in [
            ("+２７１:-０", true, 3),
            ("1", false, 0),
            ("1{a:1}", true, 0),
            ("1:2:3", true, 0),
            ("1:", true, 0),
            ("2147483648", true, 0),
            ("𝟙", true, 0),
            ("HaNd{a:1}", true, 1),
            ("OFFHAND", false, 2),
        ] {
            let raw: Vec<_> = text.encode_utf16().collect();
            assert_eq!(layout(&raw, legacy, &mut fields), expected, "{text}");
            if expected == 3 {
                assert_eq!(fields, [7, 271, 0]);
            }
        }
    }

    #[test]
    fn offsets_count_original_code_units() {
        let mut fields = [0; 3];
        let raw: Vec<_> = "😺{".encode_utf16().collect();
        assert_eq!(layout(&raw, false, &mut fields), -1);
        assert_eq!(fields[0], 2);
        assert_eq!(layout(&[0xdfff, 123, 125], false, &mut fields), 0);
        assert_eq!(fields[0], 1);
        assert_eq!(layout(&[123, 97], true, &mut fields), -2);
        assert_eq!(layout(&[125, 123, 97], true, &mut fields), 0);
        assert_eq!(layout(&[], true, &mut []), -3);
    }
}
