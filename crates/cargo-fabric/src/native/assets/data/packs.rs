//! Built-in packs live under their own authored roots. Neither their files
//! nor their generated metadata are part of the data-generator export.
use super::{Assets, Fields, identifier};
use anyhow::{Result, ensure};
use serde_json::json;

impl Assets {
    pub(super) fn builtin_pack(&mut self, id: &str, path: &str, fields: Fields<'_>) -> Result<()> {
        ensure!(
            !path.contains('/') && path.len() <= 64,
            "use a single pack directory of at most 64 bytes"
        );
        ensure!(
            fields.len() == 1
                && matches!(
                    fields.get("activation").copied(),
                    Some("NORMAL" | "DEFAULT_ENABLED" | "ALWAYS_ENABLED")
                ),
            "invalid activation for built-in pack {id}"
        );
        ensure!(
            self.builtin_packs.len() < 256,
            "too many built-in packs (maximum 256)"
        );
        self.builtin_packs
            .insert(path.to_owned(), fields["activation"].to_owned());
        // Both pack formats in 26.4.1 read the same section as mod overlays.
        self.add_json(
            format!("resourcepacks/{path}/pack.mcmeta"),
            json!({
                "pack":{"description":id,"min_format":104,"max_format":129}
            }),
        )
    }

    pub(crate) fn has_builtin_packs(&self) -> bool {
        !self.builtin_packs.is_empty()
    }

    pub(crate) fn check_builtin_packs<'a>(
        &self,
        files: impl IntoIterator<Item = &'a str>,
    ) -> Result<()> {
        if !self.has_builtin_packs() {
            return Ok(());
        }
        let mut missing: std::collections::BTreeSet<_> =
            self.builtin_packs.keys().map(String::as_str).collect();
        for file in files {
            let Some(path) = file.strip_prefix("resourcepacks/") else {
                continue;
            };
            let mut parts = path.splitn(4, '/');
            let (Some(name), Some("assets" | "data"), Some(namespace), Some(rest)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if missing.contains(name) && identifier(&format!("{namespace}:{rest}")).is_ok() {
                missing.remove(name);
                if missing.is_empty() {
                    return Ok(());
                }
            }
        }
        ensure!(
            missing.is_empty(),
            "built-in pack missing authored data or assets under resources/resourcepacks/ for {missing:?}"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_builtin_pack_roots_and_activation() -> Result<()> {
        let mut pack = Assets::default();
        let mode = |name: &str| [("activation".to_owned(), name.to_owned())];
        assert!(
            pack.data("builtin_pack", "amber:dir/nested", &mode("NORMAL"))
                .is_err()
        );
        assert!(
            pack.data("builtin_pack", "amber:bad", &mode("UNSPECIFIED"))
                .is_err()
        );
        pack.data("builtin_pack", "amber:foo", &mode("DEFAULT_ENABLED"))?;
        pack.data("builtin_pack", "amber:bar", &mode("NORMAL"))?;
        let files = [
            "resourcepacks/foo/data/amber/extra.txt",
            "resourcepacks/bar/assets/amber/lang/en_us.json",
        ];
        pack.check_builtin_packs(files)?;
        assert!(
            pack.check_builtin_packs([
                files[0],
                "resourcepacks/bar/pack.mcmeta",
                "resourcepacks/bar/data/amber/",
                "resourcepacks/bar/data/amber/../test"
            ])
            .is_err()
        );
        assert!(pack.data_index().is_err());
        Ok(())
    }
}
