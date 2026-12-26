// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! FabricPermissionsProvider.identifierFor, shared by registration and Java callers.
//! Fabric's resource identifier alphabet is smaller than WorldEdit's permission
//! alphabet. Escape UTF-8 bytes, including underscores to keep the encoding unique.
use std::fmt::Write;

fn encode(input: &str, allow_slash: bool, output: &mut String) {
    for byte in input.to_lowercase().bytes() {
        if byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'.' | b'-')
            || (allow_slash && byte == b'/')
        {
            output.push(char::from(byte));
        } else {
            let _ = write!(output, "_{byte:02x}");
        }
    }
}

pub(crate) fn identifier(permission: &str) -> Option<String> {
    let (namespace, path) = permission.split_once('.')?;
    if namespace.is_empty() || path.is_empty() {
        return None;
    }
    let mut encoded = String::with_capacity(permission.len());
    encode(namespace, false, &mut encoded);
    encoded.push(':');
    encode(path, true, &mut encoded);
    Some(encoded)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.Permissions", name = "identifier")]
fn java_identifier(permission: String) -> String {
    identifier(&permission).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mirrors every case in FabricPermissionsProviderTest.java.
    #[test]
    fn identifier_for_matches_the_fabric_provider() {
        for (input, expected) in [
            ("worldedit.region.set", "worldedit:region.set"),
            (
                "WorldEdit.scripting.execute.Build.js",
                "worldedit:scripting.execute.build.js",
            ),
            (
                "worldedit.scripting.execute.my script_v1!",
                "worldedit:scripting.execute.my_20script_5fv1_21",
            ),
            (
                "worldedit.scripting.execute.café",
                "worldedit:scripting.execute.caf_c3_a9",
            ),
            (
                "worldedit.scripting.execute/tools/build.js",
                "worldedit:scripting.execute/tools/build.js",
            ),
            ("A/B.😃/Y", "a_2fb:_f0_9f_98_83/y"),
        ] {
            assert_eq!(identifier(input).as_deref(), Some(expected));
        }
        for input in ["worldedit", "worldedit.", ".edit", "", "."] {
            assert!(identifier(input).is_none());
        }
    }

    #[test]
    fn literal_underscores_are_distinct_from_escaped_byte_sequences() {
        assert_ne!(identifier("a._20"), identifier("a. "));
    }
}
