//! Read hook declarations from the linked cdylib. Enforce the same wire
//! signature on all platforms before compiling any bridge classes.
use crate::tools::digest;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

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
            matches!(
                self.action.as_str(),
                "export" | "reflect" | "mixin" | "event"
            ),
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
                    && matches!(self.action.as_str(), "export" | "event")
                    && !self.signature.contains('L')
                    && !sig.result.contains('[')
                    && !self.signature.contains("[[")
                    && !self.signature.contains("[Z")),
            "Panama expects primitives and one-dimensional numeric arrays"
        );
        if self.is_event() {
            ensure!(
                self.options.keys().all(|s| matches!(
                    s.as_str(),
                    "class"
                        | "name"
                        | "behavior"
                        | "factory"
                        | "exceptions"
                        | "phases"
                        | "phase"
                        | "abi"
                )) && !matches!(self.get("name", ""), "fire" | "createEvent")
                    && !self.signature.contains('['),
                "invalid custom event options, method name or array signature"
            );
        }
        if let Some(name) = self.segment_name() {
            ensure!(
                self.panama() && identifier(name) && self.signature.contains('['),
                "segments requires a Java method name and at least one Panama slice"
            );
        }
        if let Some(mutable) = self.options.get("writes") {
            let mut previous = None;
            for raw in mutable.split(',') {
                let index = raw
                    .parse::<usize>()
                    .context("invalid writable slice index")?;
                ensure!(
                    self.panama()
                        && raw == index.to_string()
                        && previous.is_none_or(|last| index > last)
                        && sig.params.get(index).is_some_and(|ty| ty.ends_with("[]")),
                    "invalid writable Panama slice at parameter {index}"
                );
                previous = Some(index);
            }
        }
        Ok(())
    }

    pub fn is_event(&self) -> bool {
        self.action == "event"
    }

    pub fn panama(&self) -> bool {
        self.get("abi", "jni") == "panama"
    }

    pub fn writes(&self, index: usize) -> bool {
        self.get("writes", "")
            .split(',')
            .any(|i| i.parse() == Ok(index))
    }

    pub fn segment_name(&self) -> Option<&str> {
        self.options.get("segments").map(String::as_str)
    }

    pub fn segment_descriptor(&self) -> Option<String> {
        self.segment_name()?;
        let mut descriptor = self.signature.clone();
        for code in ["[B", "[C", "[D", "[F", "[I", "[J", "[S"] {
            descriptor = descriptor.replace(code, "Ljava/lang/foreign/MemorySegment;");
        }
        Some(descriptor)
    }

    pub fn exports(&self) -> impl Iterator<Item = (&str, String)> {
        let name = if self.is_event() {
            "fire"
        } else {
            self.get("name", "")
        };
        std::iter::once((name, self.signature.clone()))
            .chain(self.segment_name().zip(self.segment_descriptor()))
    }
}

pub fn records(mut bytes: &[u8]) -> Result<BTreeMap<String, Hook>> {
    let mut result = BTreeMap::new();
    let mut methods = BTreeSet::new();
    let mut classes = BTreeMap::new();
    loop {
        bytes = bytes.trim_ascii_start();
        let Some(i) = bytes.iter().position(|b| *b != 0) else {
            break;
        };
        bytes = &bytes[i..];
        let (version, rest) = bytes
            .split_first_chunk::<4>()
            .context("truncated hook record")?;
        ensure!(
            matches!(version, b"RFH1" | b"RFH2"),
            "invalid Java hook record"
        );
        let (length, rest) = rest.split_first_chunk::<4>().context("missing hook size")?;
        let (json, rest) = rest
            .split_at_checked(u32::from_le_bytes(*length) as usize)
            .context("truncated hook")?;
        let hook: Hook = serde_json::from_slice(json)?;
        hook.check()?;
        let requires_v2 = hook.segment_name().is_some() || hook.options.contains_key("writes");
        ensure!(
            requires_v2 == (version == b"RFH2"),
            "hook record version mismatch"
        );
        if hook.is_event() || hook.action == "export" {
            let class = hook.get("class", "");
            if let Some(event) = classes.insert(class.to_owned(), hook.is_event()) {
                ensure!(
                    !event && !hook.is_event(),
                    "custom event requires its own public interface {class}"
                );
            }
            for (name, descriptor) in hook.exports() {
                let (args, _) = descriptor
                    .split_once(')')
                    .context("missing method parameters")?;
                ensure!(
                    methods.insert(format!("{class}.{name}{args})")),
                    "duplicate Java export {class}.{name}{args}). Use distinct segment names for overloaded numeric arrays"
                );
            }
        }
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
    fn direct_record(signature: &str, writes: &str) -> Vec<u8> {
        let record = serde_json::json!({
            "action":"export", "package":"test", "function":"sum", "signature":signature,
            "options":{"class":"example.Sum", "abi":"panama","name":"sum","segments":"sum","writes":writes},
        }).to_string();
        let mut data = b"RFH2".to_vec();
        data.extend_from_slice(&(record.len() as u32).to_le_bytes());
        data.extend_from_slice(record.as_bytes());
        data
    }

    #[test]
    fn validate_segment_abi_before_compiling_java() {
        let a = direct_record("([B[BI)V", "1");
        let record = records(&a).unwrap().into_values().next().unwrap();
        assert_eq!(
            record.segment_descriptor().unwrap(),
            "(Ljava/lang/foreign/MemorySegment;Ljava/lang/foreign/MemorySegment;I)V"
        );
        for invalid in ["2", "1,1", "1,0", "-1", "01", "3", ""] {
            assert!(records(&direct_record("([B[BI)V", invalid)).is_err());
        }
        let mut outdated = a.clone();
        outdated[3] = b'1';
        assert!(records(&outdated).is_err());
        let b = direct_record("([I[II)I", "0");
        assert!(
            records(&[a, b].concat())
                .unwrap_err()
                .to_string()
                .contains("duplicate Java export")
        );
    }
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
