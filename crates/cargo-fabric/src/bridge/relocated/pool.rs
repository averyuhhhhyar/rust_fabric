//! Narrow transformer for audited, digest-pinned Java 21 libraries. The class
//! version, tags, annotation strings and signatures are reviewed per artifact.
//! Never run this on user-supplied bytecode or use it as a generic JAR relocator.
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeMap<String, String>;

fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, rest) = bytes
        .split_at_checked(n)
        .context("truncated class constant")?;
    *bytes = rest;
    Ok(head)
}

fn short(bytes: &mut &[u8]) -> Result<u16> {
    Ok(u16::from_be_bytes(take(bytes, 2)?.try_into()?))
}

fn rename(text: &str, names: &Names) -> Option<String> {
    if let Some(name) = names.get(text) {
        return Some(name.clone());
    }
    // Match a complete JVM internal name in an object descriptor or generic
    // signature. Unrelated names and dotted strings are not package prefixes.
    if !text.starts_with(['L', '(', '[', '<']) {
        return None;
    }
    let mut new = String::new();
    let mut copied = 0;
    let mut scanned = 0;
    for (pos, _) in text.match_indices('L') {
        let start = pos + 1;
        if start <= scanned {
            continue;
        }
        // A class name can itself contain an L. Skip the entire name,
        // stopping at a generic argument or a type parameter bound.
        let Some(end) = text[start..].find([';', '<', ':']) else {
            break;
        };
        scanned = start + end;
        if let Some(name) = names.get(&text[start..scanned]) {
            new.push_str(&text[copied..start]);
            new.push_str(name);
            copied = scanned;
        }
    }
    if copied == 0 {
        return None;
    }
    new.push_str(&text[copied..]);
    Some(new)
}

pub(super) fn relocate(mut input: &[u8], names: &Names) -> Result<Vec<u8>> {
    let mut output = take(&mut input, 8)?.to_vec();
    ensure!(
        output == b"\xca\xfe\xba\xbe\x00\x00\x00\x41",
        "expected Java 21 library"
    );
    let count = short(&mut input)?;
    output.extend(count.to_be_bytes());
    let mut literals = BTreeSet::new();
    let mut changed = BTreeSet::new();
    // Preserve every index and the entire class body. The only changes are
    // lengths and bytes of UTF-8 entries with matching symbolic references.
    let mut index = 1;
    while index < count {
        let tag = take(&mut input, 1)?[0];
        output.push(tag);
        match tag {
            1 => {
                let len = short(&mut input)?;
                let raw = take(&mut input, usize::from(len))?;
                // The supported symbols are ASCII. Copy all other modified
                // UTF-8 bytes verbatim, including embedded null encodings.
                if let Some(new) = std::str::from_utf8(raw).ok().and_then(|s| rename(s, names)) {
                    changed.insert(index);
                    output.extend(u16::try_from(new.len())?.to_be_bytes());
                    output.extend(new.as_bytes());
                } else {
                    output.extend(len.to_be_bytes());
                    output.extend(raw);
                }
            }
            8 => {
                let literal = short(&mut input)?;
                literals.insert(literal);
                output.extend(literal.to_be_bytes());
            }
            7 | 16 => output.extend(take(&mut input, 2)?),
            5 | 6 => {
                // JVM long and double constants occupy two pool indices.
                index += 1;
                ensure!(index < count, "missing reserved constant slot");
                output.extend(take(&mut input, 8)?);
            }
            3 | 4 | 9..=12 | 18 => output.extend(take(&mut input, 4)?),
            15 => output.extend(take(&mut input, 3)?),
            _ => bail!("unaudited class constant tag {tag}"),
        }
        index += 1;
    }
    ensure!(
        changed.is_disjoint(&literals),
        "relocation would modify a string literal"
    );
    output.extend(input);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_and_inner_names() {
        let names = Names::from([
            ("p/A".into(), "r/B".into()),
            ("p/A$C".into(), "r/B$C".into()),
        ]);
        for (src, expected) in [
            ("p/A$C", "r/B$C"),
            (
                "<LongVar:Lp/A;>Ljava/lang/Object;",
                "<LongVar:Lr/B;>Ljava/lang/Object;",
            ),
            ("([Lp/A;Lp/A$C;)Lp/A;", "([Lr/B;Lr/B$C;)Lr/B;"),
            (
                "<T:Lp/A;>Ljava/util/List<+Lp/A$C;>;",
                "<T:Lr/B;>Ljava/util/List<+Lr/B$C;>;",
            ),
        ] {
            assert_eq!(rename(src, &names).as_deref(), Some(expected));
        }
        for src in [
            "X: Lp/A;",
            "p/AX",
            "Lp/A$C2;",
            "p.A",
            "Lother/p/A;",
            "Lother/Lp/A;",
            "([Lother/Lp/A;)I",
        ] {
            assert_eq!(rename(src, &names), None);
        }
    }

    #[test]
    fn long_uses_two_slots() -> Result<()> {
        let class = b"\xca\xfe\xba\xbe\0\0\0\x41\0\x04\x05abcdefgh\x01\0\x03p/A";
        let names = Names::from([("p/A".into(), "r/B".into())]);
        assert!(relocate(class, &names)?.ends_with(b"r/B"));
        let mut truncated = class.to_vec();
        truncated[9] = 2;
        assert!(relocate(&truncated, &names).is_err());
        Ok(())
    }

    #[test]
    fn refuses_literal_aliases_and_truncated_constants() {
        let names = Names::from([("p/A".into(), "r/B".into())]);
        let class = b"\xca\xfe\xba\xbe\0\0\0\x41\0\x03\x01\0\x03p/A\x08\0\x01";
        assert!(
            relocate(class, &names)
                .unwrap_err()
                .to_string()
                .contains("literal")
        );
        for end in 0..class.len() {
            assert!(relocate(&class[..end], &names).is_err());
        }
    }
}
