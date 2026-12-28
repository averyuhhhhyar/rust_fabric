//! Decode selected asset literals without executing the target library.
//! No payload participates in discovery, JNI generation or javac inputs.
mod data;
use anyhow::{Context, Result, ensure};
use data_encoding::BASE64_NOPAD;
use serde::de::{Deserializer, Error, MapAccess, Visitor};
use serde_json::json;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub(crate) const PACK_INDEX: &str = "META-INF/rustfabric/packs.txt";
pub(crate) const MAX_FILE: usize = 8 * 1024 * 1024;
const PREFIX: &[u8] = b"__rustfabric_asset_v1[";
type Record = (String, String, Vec<(String, String)>);
type Messages = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Assets {
    builtin_packs: BTreeMap<String, String>,
    overlay_dirs: BTreeSet<String>,
    generated: BTreeMap<String, Vec<u8>>,
    languages: BTreeMap<String, Messages>,
    mining: BTreeMap<String, BTreeSet<String>>,
    declarations: BTreeMap<(String, String), Vec<(String, String)>>,
}

impl Assets {
    pub fn scan(
        &mut self,
        mut section: &[u8],
        owner: &str,
        selected: impl Fn(&str) -> bool,
    ) -> Result<()> {
        let packs = self.builtin_packs.len();
        while let Some(i) = section.iter().position(|&b| b == b'_') {
            let Some(bytes) = section[i..].strip_prefix(PREFIX) else {
                section = &section[i + 1..];
                continue;
            };
            let n = bytes
                .iter()
                .take(65537)
                .position(|&b| b == b']')
                .context("truncated or oversized content asset")?;
            section = bytes[n..]
                .strip_prefix(b"]__")
                .context("malformed content asset")?;
            let data = BASE64_NOPAD
                .decode(&bytes[..n])
                .context("invalid content asset encoding")?;
            let record: Record =
                serde_json::from_slice(&data).context("invalid content asset fields")?;
            ensure!(
                match record.0.as_str() {
                    "builtin_pack" => selected("content.builtin_packs"),
                    "item" => selected("content.items"),
                    "entity" => selected("content.mobs"),
                    "block" => selected("content.blocks"),
                    "recipe" | "item_tag" | "block_tag" | "advancement" | "flat_dimension"
                    | "ore" | "surface_scatter" | "loot_table" | "pack_overlays" =>
                        selected("content.data"),
                    _ => false,
                },
                "unexpected {} asset without selected adapter",
                record.0
            );
            self.declare(owner, record, selected("content.block_item"))?;
        }
        if packs != self.builtin_packs.len() {
            use std::fmt::Write;
            let mut index = String::new();
            for (name, activation) in &self.builtin_packs {
                writeln!(index, "{name} {activation}")?;
            }
            self.generated
                .insert(PACK_INDEX.to_owned(), index.into_bytes());
        }
        Ok(())
    }

    fn declare(&mut self, owner: &str, (kind, id, fields): Record, paired: bool) -> Result<()> {
        let (namespace, path) = identifier(&id)?;
        ensure!(namespace == owner, "asset {id} does not belong to {owner}");
        ensure!(!fields.is_empty(), "empty {kind} asset for {id}");
        let key = (kind.clone(), id.clone());
        // Identical constants may be merged or repeated across codegen units.
        if let Some(previous) = self.declarations.get(&key) {
            ensure!(previous == &fields, "duplicate {kind} asset for {id}");
            return Ok(());
        }
        let translation = format!("{kind}.{owner}.{}", path.replace('/', "."));
        ensure!(fields.len() <= 256, "too many asset fields for {id}");
        if matches!(
            kind.as_str(),
            "recipe"
                | "builtin_pack"
                | "pack_overlays"
                | "loot_table"
                | "item_tag"
                | "block_tag"
                | "advancement"
                | "flat_dimension"
                | "ore"
                | "surface_scatter"
        ) {
            self.data(&kind, &id, &fields)
                .with_context(|| format!("invalid {kind} {id}"))?;
            self.declarations.insert(key, fields);
            return Ok(());
        }
        let mut model = None;
        let mut item = None;
        let mut loot = BTreeMap::new();
        let mut mining = None;
        for (name, value) in &fields {
            if kind == "block" && name == "mineable" {
                ensure!(
                    mining.replace(value).is_none(),
                    "duplicate mining option for {id}"
                );
            } else if kind == "block"
                && matches!(name.as_str(), "drop" | "drop_count" | "silk_touch")
            {
                ensure!(
                    loot.insert(name.as_str(), value.as_str()).is_none(),
                    "duplicate {name} option for {id}"
                );
            } else if name == "item" && kind == "block" {
                ensure!(item.is_none(), "duplicate item option for {id}");
                item = Some(
                    value
                        .parse::<bool>()
                        .context("expected item=true or item=false")?,
                );
            } else if matches!(name.as_str(), "texture" | "handheld" | "model") {
                ensure!(
                    kind == "item" || (kind == "block" && name != "handheld"),
                    "invalid {name} for {kind} {id}"
                );
                ensure!(model.is_none(), "multiple models for {id}");
                identifier(value)?;
                ensure!(
                    !value.ends_with(".json") && !value.ends_with(".png"),
                    "omit file extensions in asset reference {value}"
                );
                model = Some(if name == "model" {
                    value.clone()
                } else {
                    let data = if kind == "block" {
                        json!({"parent":"minecraft:block/cube_all","textures":{"all":value}})
                    } else {
                        let parent = if name == "texture" {
                            "minecraft:item/generated"
                        } else {
                            "minecraft:item/handheld"
                        };
                        json!({"parent":parent,"textures":{"layer0":value}})
                    };
                    self.add_json(format!("assets/{owner}/models/{kind}/{path}.json"), data)?;
                    format!("{owner}:{kind}/{path}")
                });
            } else {
                ensure!(
                    language(name),
                    "invalid language or asset option {name} for {id}"
                );
                ensure!(
                    !value.trim().is_empty() && !value.contains('\0'),
                    "invalid {name} translation for {id}"
                );
                let file = format!("assets/{owner}/lang/{name}.json");
                ensure!(
                    self.languages
                        .entry(file)
                        .or_default()
                        .insert(translation.clone(), value.clone())
                        .is_none(),
                    "duplicate {name} translation {translation}"
                );
            }
        }
        if let Some(rule) = mining {
            self.mining_tags(&id, rule)?;
        }
        if !loot.is_empty() {
            self.block_loot(&id, loot, paired)
                .with_context(|| format!("invalid block loot for {id}"))?;
        }
        if item.is_some() {
            ensure!(
                model.is_some(),
                "block item option requires a model or texture for {id}"
            );
            ensure!(
                item != Some(true) || paired,
                "item=true requires a registered block item for {id}"
            );
        }
        if let Some(model) = model {
            if kind == "block" {
                self.add_json(
                    format!("assets/{owner}/blockstates/{path}.json"),
                    json!({"variants":{"":{"model":model}}}),
                )?;
            }
            if kind == "item" || item == Some(true) {
                self.add_json(
                    format!("assets/{owner}/items/{path}.json"),
                    json!({"model":{"type":"minecraft:model","model":model}}),
                )?;
            }
        }
        self.declarations.insert(key, fields);
        Ok(())
    }

    fn add_json(&mut self, path: String, data: serde_json::Value) -> Result<()> {
        ensure!(
            !self.generated.contains_key(&path),
            "duplicate generated asset {path}"
        );
        self.generated.insert(path, serde_json::to_vec(&data)?);
        Ok(())
    }

    pub fn package(&self, files: &mut BTreeMap<String, Cow<'_, [u8]>>) -> Result<()> {
        for (path, data) in &self.generated {
            ensure!(
                !files.contains_key(path),
                "generated asset conflicts with resources/{path}"
            );
            files.insert(path.clone(), Cow::Owned(data.clone()));
        }
        for (path, ids) in &self.mining {
            ensure!(
                !files.contains_key(path),
                "generated mining tag conflicts with resources/{path}"
            );
            files.insert(path.clone(), Cow::Owned(data::tag_file(ids)?));
        }
        for (path, generated) in &self.languages {
            let mut messages = match files.get(path) {
                Some(bytes) => {
                    messages(bytes).with_context(|| format!("invalid resources/{path}"))?
                }
                None => Messages::new(),
            };
            for (key, value) in generated {
                ensure!(
                    messages.insert(key.clone(), value.clone()).is_none(),
                    "duplicate translation {key} in resources/{path}"
                );
            }
            let data = serde_json::to_vec(&messages)?;
            ensure!(
                data.len() <= MAX_FILE,
                "generated language file {path} exceeds 8 MiB"
            );
            files.insert(path.clone(), Cow::Owned(data));
        }
        self.check_builtin_packs(files.keys().map(String::as_str))?;
        self.check_overlays(files.keys().map(String::as_str))
    }

    /// Pin only the server data produced from Rust declarations. In
    /// particular, a mining tag may live under the minecraft namespace.
    pub(crate) fn data_index(&self) -> Result<Vec<u8>> {
        use crate::tools::digest;
        use std::fmt::Write;

        let mut selected = BTreeMap::new();
        for (name, data) in &self.generated {
            if name.starts_with("data/") {
                selected.insert(name, digest(data));
            }
        }
        for (name, ids) in &self.mining {
            selected.insert(name, digest(&data::tag_file(ids)?));
        }
        ensure!(
            !selected.is_empty(),
            "server_pack requires at least one generated data file"
        );
        let mut index = String::new();
        for (name, hash) in selected {
            writeln!(index, "{hash} {name}")?;
            ensure!(index.len() <= MAX_FILE, "oversized Rust Fabric data index");
        }
        Ok(index.into_bytes())
    }

    pub fn paths(&self) -> Vec<&str> {
        self.generated
            .keys()
            .chain(self.mining.keys())
            .chain(self.languages.keys())
            .map(String::as_str)
            .collect()
    }

    pub fn verify(&self, mut read: impl FnMut(&str) -> Result<Vec<u8>>) -> Result<()> {
        for (path, data) in &self.generated {
            ensure!(read(path)? == *data, "incorrect generated file in {path}");
        }
        for (path, ids) in &self.mining {
            ensure!(
                read(path)? == data::tag_file(ids)?,
                "incorrect mining tag in {path}"
            );
        }
        for (path, expected) in &self.languages {
            let actual = messages(&read(path)?)?;
            for (key, value) in expected {
                ensure!(
                    actual.get(key) == Some(value),
                    "incorrect generated translation {key} in {path}"
                );
            }
        }
        Ok(())
    }
}

pub(crate) fn identifier(id: &str) -> Result<(&str, &str)> {
    let (namespace, path) = id
        .split_once(':')
        .with_context(|| format!("missing namespace in {id}"))?;
    let valid = |s: &str| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    };
    ensure!(
        id.len() <= 512 && valid(namespace) && path.split('/').all(valid),
        "invalid content asset identifier {id}"
    );
    Ok((namespace, path))
}

fn language(name: &str) -> bool {
    name.split_once('_').is_some_and(|(lang, region)| {
        (2..=4).contains(&lang.len())
            && lang.bytes().all(|b| b.is_ascii_lowercase())
            && (2..=6).contains(&region.len())
            && region
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

// Deserializing directly into a map would silently discard duplicate author keys.
fn messages(bytes: &[u8]) -> Result<Messages> {
    struct Unique;
    impl<'de> Visitor<'de> for Unique {
        type Value = Messages;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a language object with unique keys and string values")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Messages, A::Error> {
            let mut entries = Messages::new();
            while let Some((key, value)) = map.next_entry::<String, String>()? {
                if entries.insert(key.clone(), value).is_some() {
                    return Err(A::Error::custom(format!("duplicate translation {key}")));
                }
            }
            Ok(entries)
        }
    }
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    let result = parser.deserialize_map(Unique)?;
    parser.end()?;
    Ok(result)
}

#[cfg(test)]
mod tests;
