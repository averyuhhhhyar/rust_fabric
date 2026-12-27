//! Overlay directories contain authored pack files. Only metadata is generated.
use super::{Assets, Fields, conditions, identifier};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl Assets {
    pub(super) fn overlays(&mut self, owner: &str, path: &str, fields: Fields<'_>) -> Result<()> {
        ensure!(
            path == "overlays" && fields.len() == 1,
            "invalid pack overlay declaration"
        );
        let records: Vec<(String, Value)> = serde_json::from_str(
            fields
                .get("entries")
                .context("missing pack overlay entries")?,
        )?;
        ensure!(
            (1..=64).contains(&records.len()),
            "expected 1..=64 overlay entries"
        );
        let mut entries = Vec::with_capacity(records.len());
        for (directory, predicate) in records {
            ensure!(
                (1..=64).contains(&directory.len())
                    && directory.as_bytes()[0].is_ascii_lowercase()
                    && directory.bytes().all(|c| c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || matches!(c, b'-' | b'_'))
                    && !matches!(
                        directory.as_str(),
                        "assets" | "data" | "natives" | "resourcepacks" | "meta-inf"
                    )
                    && self.overlay_dirs.insert(directory.clone()),
                "invalid or repeated overlay directory {directory}"
            );
            let condition = conditions::overlay(&predicate)?;
            entries.push(json!({"directory":directory,"condition":condition}));
        }
        // 26.4.1 reads one pack section for both resource (104) and data (129) packs.
        self.add_json(
            "pack.mcmeta".into(),
            json!({
                "pack":{"description":owner,"min_format":104,"max_format":129},
                "fabric:overlays":{"entries":entries}
            }),
        )
    }

    /// Fabric discovers a mod pack via its base namespaces before evaluating
    /// conditions. A directory containing paths only in an overlay cannot opt in.
    pub(crate) fn check_overlays<'a>(
        &self,
        files: impl IntoIterator<Item = &'a str>,
    ) -> Result<()> {
        if self.overlay_dirs.is_empty() {
            return Ok(());
        }
        let mut absent: BTreeSet<_> = self.overlay_dirs.iter().map(String::as_str).collect();
        let mut base = BTreeSet::new();
        let mut needed = BTreeSet::new();
        for file in files {
            let Some((first, rest)) = file.split_once('/') else {
                continue;
            };
            let overlay = self.overlay_dirs.contains(first);
            let path = if overlay { rest } else { file };
            let Some((domain, rest)) = path.split_once('/') else {
                continue;
            };
            if !matches!(domain, "data" | "assets") {
                continue;
            }
            let Some((namespace, path)) = rest.split_once('/') else {
                continue;
            };
            if identifier(&format!("{namespace}:{path}")).is_err() {
                continue;
            }
            if overlay {
                absent.remove(first);
                needed.insert(domain);
            } else {
                base.insert(domain);
            }
        }
        ensure!(
            absent.is_empty(),
            "no pack files found for overlays {absent:?}"
        );
        for domain in needed {
            ensure!(
                base.contains(domain),
                "overlay requires a base {domain}/<namespace>/ file"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pack(entries: Value) -> Result<Assets> {
        let mut assets = Assets::default();
        assets.data(
            "pack_overlays",
            "amber:overlays",
            &[("entries".into(), entries.to_string())],
        )?;
        Ok(assets)
    }

    #[test]
    fn overlay_order_roots_and_metadata_ownership() -> Result<()> {
        let p = pack(json!([
            ["z", ["AnyMods", ["mod_a"]]],
            ["a", ["Not", [["AllMods", ["mod_b"]]]]]
        ]))?;
        let files = [
            "z/data/amber/file.txt",
            "a/assets/amber/lang/en_us.json",
            "data/amber/base.txt",
            "assets/amber/base.txt",
        ];
        p.check_overlays(files)?;
        for n in 0..files.len() {
            assert!(
                p.check_overlays(files.into_iter().filter(|f| *f != files[n]))
                    .is_err()
            );
        }
        let metadata: Value = serde_json::from_slice(&p.generated["pack.mcmeta"])?;
        assert_eq!(
            metadata["pack"],
            json!({"description":"amber","min_format":104,"max_format":129})
        );
        let entries = &metadata["fabric:overlays"]["entries"];
        assert_eq!(entries[0]["directory"], "z");
        assert_eq!(entries[1]["condition"]["condition"], "fabric:not");
        let mut authored = std::collections::BTreeMap::from([(
            "pack.mcmeta".to_owned(),
            std::borrow::Cow::Owned(Vec::new()),
        )]);
        assert!(
            p.package(&mut authored)
                .unwrap_err()
                .to_string()
                .contains("resources/pack.mcmeta")
        );
        assert!(p.data_index().is_err());
        Ok(())
    }

    #[test]
    fn reject_invalid_native_records() {
        let predicate = json!(["AllMods", ["amber"]]);
        for bad in [
            "",
            ".",
            "../packs",
            "data",
            "assets",
            "resourcepacks",
            "natives",
            "dir/nested",
            "UPPER",
        ] {
            assert!(pack(json!([[bad, predicate]])).is_err(), "{bad}");
        }
        assert!(pack(json!([])).is_err());
        assert!(pack(json!([["a", predicate], ["a", predicate]])).is_err());
        assert!(
            pack(json!([[
                "a",
                ["All", [["FeaturesEnabled", ["minecraft:vanilla"]]]]
            ]]))
            .is_err()
        );
        assert!(
            pack(json!([[
                "a",
                ["Not", [["TagsExist", ["minecraft:item", "amber:ores"]]]]
            ]]))
            .is_err()
        );
    }
}
