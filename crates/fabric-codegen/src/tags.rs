//! Project Fabric convention names, never the current membership of a tag.
//! Match only the registration forms in the pinned source. No Java execution.
use crate::parse::Jars;
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeMap, fmt::Write};

pub(crate) const MODULE: &str = "fabric-convention-tags-v2";
pub(crate) const PACKAGE: &str = "net.fabricmc.fabric.api.tag.convention.v2";
const PAIR: &str = "BlockItem";
const KINDS: [&str; 9] = [
    PAIR,
    "Block",
    "Item",
    "Biome",
    "Enchantment",
    "EntityType",
    "Fluid",
    "Potion",
    "Structure",
];

pub(crate) type Families = BTreeMap<String, Fields>;
type Fields = BTreeMap<String, Value>;

#[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub(crate) enum Value {
    Key(String),
    BlockItem(String, String),
    Colors(Vec<String>),
}

const TAG: &str = "Lnet/minecraft/tags/TagKey;";
const BLOCK_ITEM: &str = "Lnet/minecraft/tags/BlockItemTagId;";
const COLORS: &str = "Lnet/minecraft/world/level/block/ColorCollection;";

impl Value {
    pub(crate) fn descriptor(&self) -> &'static str {
        match self {
            Self::Key(_) => TAG,
            Self::BlockItem(..) => BLOCK_ITEM,
            Self::Colors(_) => COLORS,
        }
    }
}

pub(crate) fn rust_type(kind: &str) -> String {
    if kind == PAIR {
        "BlockItemTagId".to_owned()
    } else {
        format!("TagKey<registry::{kind}>")
    }
}

fn initializer(game: &mut Jars, class: &str, name: &str) -> Result<String> {
    let mut inspection = game.inspect();
    let fields = inspection.members(class, &[name.to_owned()], true)?;
    let [field] = fields.as_slice() else {
        bail!("expected one {class}.{name}")
    };
    ensure!(
        !field.is_method && field.owner == class.replace('.', "/"),
        "misplaced {class}.{name}"
    );
    Ok(inspection.initializer(field)?.to_owned())
}

pub(crate) fn collect(fabric: &mut Jars, game: &mut Jars) -> Result<Families> {
    let util = fabric.inspect().tag_fields(&format!("{PACKAGE}.TagUtil"))?;
    ensure!(
        util.iter()
            .any(|(f, value)| f.name == "C_TAG_NAMESPACE" && value == "\"c\""),
        "unexpected common tag namespace"
    );
    // This one pair references a vanilla field on its item side.
    ensure!(
        initializer(game, "net.minecraft.tags.ItemTags", "SKULLS")?
            == "BlockItemTags.SKULLS.item()"
            && initializer(game, "net.minecraft.tags.BlockItemTags", "SKULLS")?
                == "BlockItemTagId.create(\"skulls\")",
        "changed vanilla skulls alias"
    );
    let mut families = Families::new();
    for kind in KINDS {
        let class = format!("{PACKAGE}.Conventional{kind}Tags");
        let mut fields = Fields::new();
        for (field, expr) in fabric.inspect().tag_fields(&class)? {
            let value = parse(
                kind,
                &field.name,
                &field.java_type,
                &field.descriptor,
                &expr,
                families.get(PAIR),
            )
            .with_context(|| format!("unsupported convention field {class}.{}", field.name))?;
            ensure!(
                fields.insert(field.name, value).is_none(),
                "duplicate convention field in {class}"
            );
        }
        for value in fields.values() {
            if let Value::Colors(names) = value {
                ensure!(
                    names.iter().all(|name| matches!(
                        fields.get(name),
                        Some(Value::Key(_) | Value::BlockItem(..))
                    )),
                    "missing color field in {class}"
                );
            }
        }
        families.insert(kind.to_owned(), fields);
    }
    Ok(families)
}

fn tag_path(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"/_-.".contains(&b))
}

fn parse(
    kind: &str,
    name: &str,
    ty: &str,
    descriptor: &str,
    expr: &str,
    pairs: Option<&Fields>,
) -> Result<Value> {
    ensure!(
        name.starts_with(|c: char| c.is_ascii_uppercase())
            && name
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_'),
        "invalid field name"
    );
    let (expected, erased) = match kind {
        PAIR => ("BlockItemTagId".to_owned(), BLOCK_ITEM),
        _ => {
            let element = if kind == "EntityType" {
                "EntityType<?>"
            } else {
                kind
            };
            (format!("TagKey<{element}>"), TAG)
        }
    };
    if ty == format!("ColorCollection<{expected}>") {
        ensure!(descriptor == COLORS, "unexpected color type");
        let names = expr
            .strip_prefix("new ColorCollection<>(")
            .and_then(|s| s.strip_suffix(')'))
            .context("unexpected color constructor")?
            .split(',')
            .map(|s| s.trim().to_owned())
            .collect::<Vec<_>>();
        ensure!(
            names.len() == 16
                && names
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == 16,
            "invalid color entries"
        );
        return Ok(Value::Colors(names));
    }
    ensure!(
        ty == expected && descriptor == erased,
        "unexpected type {ty} or JVM descriptor {descriptor}"
    );
    if let Some(path) = expr
        .strip_prefix("register(\"")
        .and_then(|s| s.strip_suffix("\")"))
    {
        ensure!(tag_path(path), "invalid tag literal");
        let id = format!("c:{path}");
        return Ok(if kind == PAIR {
            Value::BlockItem(id.clone(), id)
        } else {
            Value::Key(id)
        });
    }
    if kind == PAIR
        && name == "SKULLS"
        && expr == "register(TagRegistration.BLOCK_TAG.registerC(\"skulls\"), ItemTags.SKULLS)"
    {
        return Ok(Value::BlockItem(
            "c:skulls".into(),
            "minecraft:skulls".into(),
        ));
    }
    if let Some(Value::BlockItem(block, item)) = pairs.and_then(|fields| fields.get(name)) {
        let member = match kind {
            "Block" if expr == format!("ConventionalBlockItemTags.{name}.block()") => block,
            "Item" if expr == format!("ConventionalBlockItemTags.{name}.item()") => item,
            _ => bail!("invalid block-item alias"),
        };
        return Ok(Value::Key(member.clone()));
    }
    bail!("unrecognized tag initializer")
}

pub(crate) fn api(families: &Families) -> Result<String> {
    let mut out = String::from("// Generated by cargo fabric generate. Do not edit.\n");
    for (kind, fields) in families {
        ensure!(KINDS.contains(&kind.as_str()), "unknown tag registry");
        let ty = rust_type(kind);
        writeln!(
            out,
            "pub struct Conventional{kind}Tags;\nimpl Conventional{kind}Tags {{"
        )?;
        for (name, value) in fields {
            match value {
                Value::Key(id) => {
                    writeln!(out, "    pub const {name}: {ty} = TagKey::known({id:?});")?
                }
                Value::BlockItem(block, item) => writeln!(
                    out,
                    "    pub const {name}: {ty} = BlockItemTagId::known({block:?}, {item:?});"
                )?,
                Value::Colors(names) => {
                    writeln!(out, "    pub const {name}: [{ty}; 16] = [")?;
                    for color in names {
                        writeln!(out, "        Self::{color},")?;
                    }
                    writeln!(out, "    ];")?;
                }
            }
        }
        writeln!(out, "}}")?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convention_pairs_resolve_by_family_and_field() -> Result<()> {
        let pair = parse(
            PAIR,
            "SKULLS",
            "BlockItemTagId",
            "Lnet/minecraft/tags/BlockItemTagId;",
            "register(TagRegistration.BLOCK_TAG.registerC(\"skulls\"), ItemTags.SKULLS)",
            None,
        )?;
        let pairs = Fields::from([("SKULLS".to_owned(), pair)]);
        let item = |expr| parse("Item", "SKULLS", "TagKey<Item>", TAG, expr, Some(&pairs));
        assert_eq!(
            item("ConventionalBlockItemTags.SKULLS.item()")?,
            Value::Key("minecraft:skulls".into())
        );
        assert!(item("ConventionalBlockItemTags.SKULLS.block()").is_err());
        assert!(item("ConventionalBlockItemTags.STONES.item()").is_err());
        Ok(())
    }

    #[test]
    fn rejects_registry_drift_and_unrecognized_initializers() -> Result<()> {
        let ore = |ty, desc, expr| parse("Block", "ORES", ty, desc, expr, None);
        let good = "register(\"ores\")";
        assert_eq!(
            ore("TagKey<Block>", TAG, good)?,
            Value::Key("c:ores".into())
        );
        assert!(ore("TagKey<Item>", TAG, good).is_err());
        assert!(ore("TagKey<Block>", "LFake;", good).is_err());
        for expr in [
            "register(ORE_ID)",
            "register(\"Mod:ores\")",
            "register(\"a\" + \"b\")",
        ] {
            assert!(ore("TagKey<Block>", TAG, expr).is_err());
        }
        Ok(())
    }
}
