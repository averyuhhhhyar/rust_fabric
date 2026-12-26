//! Read hook declarations from the linked cdylib. Enforce the same wire
//! signature on all platforms before compiling any bridge classes.
use crate::tools::digest;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hook {
    pub action: String,
    pub options: BTreeMap<String, String>,
    pub signature: String,
    pub package: String,
    pub function: String,
}

pub fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().enumerate().all(|(i, b)| {
            b.is_ascii_alphabetic() || b == b'_' || b == b'$' || (i != 0 && b.is_ascii_digit())
        })
}

pub fn class_name(name: &str) -> bool {
    name.contains('.') && name.split('.').all(identifier)
}

impl Hook {
    pub fn get<'a>(&'a self, name: &str, default: &'a str) -> &'a str {
        self.options.get(name).map_or(default, String::as_str)
    }
    fn check(&self) -> Result<()> {
        ensure!(
            matches!(self.action.as_str(), "export" | "reflect" | "mixin"),
            "invalid hook type"
        );
        ensure!(
            class_name(self.get("class", "")) && identifier(self.get("name", "")),
            "invalid Java class or method in {}",
            self.function
        );
        ensure!(
            matches!(self.get("side", "common"), "common" | "client" | "server"),
            "expected side client, server or common"
        );
        let sig = Signature::parse(&self.signature)?;
        ensure!(
            self.get("abi", "jni") == "jni"
                || (self.panama()
                    && self.action == "export"
                    && !self.signature.contains('L')
                    && !sig.result.contains('[')
                    && !self.signature.contains("[[")
                    && !self.signature.contains("[Z")),
            "Panama expects primitives and one-dimensional numeric arrays"
        );
        Ok(())
    }

    pub fn panama(&self) -> bool {
        self.get("abi", "jni") == "panama"
    }
}

pub fn records(mut bytes: &[u8]) -> Result<BTreeMap<String, Hook>> {
    let mut result = BTreeMap::new();
    loop {
        bytes = bytes.trim_ascii_start();
        let Some(i) = bytes.iter().position(|b| *b != 0) else {
            break;
        };
        bytes = &bytes[i..];
        let rest = bytes
            .strip_prefix(b"RFH1")
            .context("invalid Java hook record")?;
        let (length, rest) = rest.split_first_chunk::<4>().context("missing hook size")?;
        let (json, rest) = rest
            .split_at_checked(u32::from_le_bytes(*length) as usize)
            .context("truncated hook")?;
        let hook: Hook = serde_json::from_slice(json)?;
        hook.check()?;
        let id = digest(json)[..24].to_owned();
        ensure!(result.insert(id, hook).is_none(), "duplicate hook record");
        bytes = rest;
    }
    Ok(result)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Signature {
    pub params: Vec<String>,
    pub result: String,
}
impl Signature {
    pub fn parse(desc: &str) -> Result<Self> {
        let mut data = desc
            .strip_prefix('(')
            .context("expected a method descriptor")?;
        let mut params = Vec::new();
        while !data.starts_with(')') {
            params.push(java_type(&mut data, false)?);
        }
        data = &data[1..];
        let result = java_type(&mut data, true)?;
        ensure!(data.is_empty(), "unexpected data after {desc}");
        Ok(Self { params, result })
    }
    pub fn args(&self) -> String {
        (0..self.params.len())
            .map(|i| format!("a{i}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn parameters(&self) -> String {
        self.params
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{t} a{i}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn return_prefix(&self) -> String {
        if self.result == "void" {
            String::new()
        } else {
            format!("return ({}) ", self.result)
        }
    }
}

fn java_type(data: &mut &str, allow_void: bool) -> Result<String> {
    let item = data.trim_start_matches('[');
    let dimensions = data.len() - item.len();
    let Some((&tag, _)) = item.as_bytes().split_first() else {
        bail!("incomplete descriptor")
    };
    ensure!(tag.is_ascii() && dimensions <= 255, "invalid descriptor");
    *data = &item[1..];
    let name = match tag {
        b'V' if allow_void && dimensions == 0 => "void",
        b'B' => "byte",
        b'C' => "char",
        b'S' => "short",
        b'Z' => "boolean",
        b'I' => "int",
        b'J' => "long",
        b'F' => "float",
        b'D' => "double",
        b'L' => {
            let (class, rest) = data
                .split_once(';')
                .context("unterminated object descriptor")?;
            ensure!(class.split('/').all(identifier), "invalid reference type");
            *data = rest;
            class
        }
        _ => bail!("invalid descriptor code {tag}"),
    };
    Ok(format!(
        "{}{}",
        name.replace('/', "."),
        "[]".repeat(dimensions)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_jvm_descriptors_before_javac() {
        let sig = Signature::parse("(I[[BLjava/lang/String;)J").unwrap();
        assert_eq!(sig.parameters(), "int a0, byte[][] a1, java.lang.String a2");
        assert_eq!(sig.result, "long");
        for invalid in [
            "",
            "()",
            "(V)V",
            "()[V",
            "(L;)V",
            "()Ljava.lang.String;",
            "()II",
            "([)I",
        ] {
            assert!(Signature::parse(invalid).is_err(), "{invalid}");
        }
        assert!(records(b"RFH1\x01\0\0\0").is_err());
    }
}
