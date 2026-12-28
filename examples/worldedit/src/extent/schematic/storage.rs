// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Confine schematic operations to the mod's selected directory. A failed
//! encode must leave an existing file untouched, even for a forced save.
use super::{Schematic, Sponge, sponge};
use crate::util::io::file::{
    more_paths::{allowed_characters, valid_relative_name},
    schematics::save_directory,
};
use crate::{Error, Result, extent::clipboard::ClipboardHolder, function::BlockCatalog};
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use fabric::server::commands::Context;
use std::sync::Arc;
use std::{
    io::{self, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::SystemTime,
};

const DUPLICATE: &str = "That schematic already exists. Use the -f flag to overwrite it.";

pub(crate) struct Folder(Dir);

pub(crate) struct FileInfo {
    pub name: String,
    pub modified: SystemTime,
}

fn problem(err: io::Error) -> Error {
    Error::message(format!("Schematic file error: {err}"))
}

fn recognized(path: &Path) -> bool {
    path.extension()
        .and_then(|v| v.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("schem") || s.eq_ignore_ascii_case("schematic"))
}

fn absent() -> Error {
    Error::bad_value("<schematic>", "", "schematic filename")
}

impl Folder {
    pub fn open(context: &mut Context) -> Result<Self> {
        let settings = crate::settings::load(context)?;
        let base =
            Dir::open_ambient_dir(context.config_dir()?, ambient_authority()).map_err(problem)?;
        Self::within(&base, &settings.save_dir)
    }

    fn within(base: &Dir, relative: &str) -> Result<Self> {
        // Validate every component before creating even the first directory.
        // Each opened directory confines the next lookup, including subfolders.
        let relative = save_directory(relative)
            .ok_or_else(|| Error::message("Invalid schematic-save-dir."))?;
        let mut dir = base.try_clone().map_err(problem)?;
        for part in std::iter::once("worldedit").chain(relative.split('/')) {
            match dir.symlink_metadata(part) {
                Ok(entry) if entry.is_dir() => {}
                Ok(_) => {
                    return Err(Error::message(
                        "Expected a directory without symbolic links in schematic-save-dir.",
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    dir.create_dir(part).map_err(problem)?
                }
                Err(e) => return Err(problem(e)),
            }
            dir = dir.open_dir(part).map_err(problem)?;
        }
        Ok(Self(dir))
    }

    pub fn validate_name(&self, name: &str) -> Result<()> {
        self.existing(name).map(|_| ())
    }

    fn existing(&self, name: &str) -> Result<PathBuf> {
        let path = Path::new(name);
        if !valid_relative_name(name)
            || !recognized(path)
            || !self.0.symlink_metadata(path).is_ok_and(|m| m.is_file())
        {
            return Err(absent());
        }
        Ok(path.to_owned())
    }

    fn target(&self, name: &str, force: bool) -> Result<(PathBuf, bool)> {
        if !valid_relative_name(name) {
            return Err(Error::message("Invalid file name."));
        }
        if !allowed_characters(name) {
            return Err(Error::InvalidFilename(name.into()));
        }
        let path = if name.to_ascii_lowercase().ends_with(".schem") {
            PathBuf::from(name)
        } else {
            PathBuf::from(format!("{name}.schem"))
        };
        let overwrite = match self.0.symlink_metadata(&path) {
            Ok(m) if !m.is_file() => return Err(Error::message("Invalid file name.")),
            Ok(_) if !force => return Err(Error::message(DUPLICATE)),
            Ok(_) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(problem(e)),
        };
        Ok((path, overwrite))
    }

    fn store(
        &self,
        path: &Path,
        overwrite: bool,
        format: Sponge,
        contents: &Schematic,
    ) -> Result<()> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        self.0.create_dir_all(parent).map_err(problem)?;
        let dir = self.0.open_dir(parent).map_err(problem)?;
        let name = path.file_name().ok_or_else(absent)?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = format!(".worldedit-{}-{id}.tmp", std::process::id());
        let file = dir
            .open_with(&temp, OpenOptions::new().write(true).create_new(true))
            .map_err(problem)?;
        let result = (|| {
            let mut output = BufWriter::new(file);
            sponge::write(contents, format, &mut output)?;
            output.flush().map_err(problem)?;
            drop(output);
            if overwrite {
                dir.rename(&temp, &dir, name).map_err(problem)
            } else {
                dir.hard_link(&temp, &dir, name).map_err(|e| {
                    if e.kind() == io::ErrorKind::AlreadyExists {
                        Error::message(DUPLICATE)
                    } else {
                        problem(e)
                    }
                })
            }
        })();
        if result.is_err() || !overwrite {
            let _ = dir.remove_file(&temp);
        }
        result
    }

    pub fn load(
        &self,
        name: &str,
        source: &mut Context,
        blocks: &mut BlockCatalog,
    ) -> Result<ClipboardHolder> {
        let path = self.existing(name)?;
        if !allowed_characters(name) {
            return Err(Error::InvalidFilename(name.into()));
        }
        let file = self.0.open(path).map_err(problem)?;
        let mut contents = sponge::load(BufReader::new(file), source)?;
        if let Some(volume) = &mut contents.biomes {
            Arc::make_mut(volume).resolve(&source.biomes()?);
        }
        contents.holder(|state| blocks.state(source, state, "<schematic>"))
    }

    pub fn save(
        &self,
        name: &str,
        force: bool,
        format: Sponge,
        clip: &ClipboardHolder,
        source: &mut Context,
        blocks: &mut BlockCatalog,
    ) -> Result<bool> {
        let (path, overwrite) = self.target(name, force)?;
        let data = clip.baked(source, blocks)?;
        let contents = clip.export(&data, |state| Ok(blocks.info(source, state)?.name.clone()))?;
        self.store(&path, overwrite, format, &contents)?;
        Ok(overwrite)
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        let path = self.existing(name)?;
        if !allowed_characters(name) {
            return Err(Error::InvalidFilename(name.into()));
        }
        self.0
            .remove_file(path)
            .map_err(|_| Error::message(format!("Deletion of {name} failed! Is it read-only?")))
    }

    // Completion needs only names. Keep the exact same directory, type and
    // filename checks as listing without reading the timestamp of every file.
    pub fn suggestions(&self, accept: impl Fn(&str) -> bool) -> Result<Vec<String>> {
        let mut names = Vec::new();
        self.visit(|name, _| {
            if accept(&name) {
                names.push(name);
            }
            Ok(())
        })?;
        Ok(names)
    }

    pub fn list(&self) -> Result<Vec<FileInfo>> {
        let mut files = Vec::new();
        self.visit(|name, entry| {
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .map_err(problem)?
                .into_std();
            files.push(FileInfo { name, modified });
            Ok(())
        })?;
        Ok(files)
    }

    fn visit(
        &self,
        mut visit: impl FnMut(String, &cap_std::fs::DirEntry) -> Result<()>,
    ) -> Result<()> {
        let mut directories = vec![(PathBuf::new(), self.0.try_clone().map_err(problem)?)];
        while let Some((prefix, dir)) = directories.pop() {
            for entry in dir.entries().map_err(problem)? {
                let entry = entry.map_err(problem)?;
                let path = prefix.join(entry.file_name());
                let name = path.to_string_lossy().replace('\\', "/");
                if !valid_relative_name(&name) || !allowed_characters(&name) {
                    continue;
                }
                let kind = entry.file_type().map_err(problem)?;
                if kind.is_dir() {
                    directories.push((path, entry.open_dir().map_err(problem)?));
                } else if kind.is_file() && recognized(&path) {
                    visit(name, &entry)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{math::BlockVector3 as Point, regions::CuboidRegion};

    fn sample() -> Schematic {
        Schematic {
            region: CuboidRegion::new(Point::ZERO, Point::ZERO),
            origin: Point::ZERO,
            palette: vec!["minecraft:stone".into()],
            cells: vec![0],
            biomes: None,
            entities: Default::default(),
            occupants: Vec::new(),
        }
    }

    #[test]
    fn configured_folders_share_no_files_across_reloads() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        let custom = Folder::within(&root, "./maps/shared builds/").unwrap();
        let (name, overwrite) = custom.target("copy", false).unwrap();
        custom
            .store(&name, overwrite, Sponge::V3, &sample())
            .unwrap();
        assert!(root.exists("worldedit/maps/shared builds/copy.schem"));
        assert!(!root.exists("worldedit/schematics"));
        let standard = Folder::within(&root, "schematics").unwrap();
        assert!(standard.validate_name("copy.schem").is_err());
        assert!(standard.list().unwrap().is_empty());
        let reopened = Folder::within(&root, "maps/shared builds").unwrap();
        assert_eq!(reopened.list().unwrap()[0].name, "copy.schem");
        assert!(reopened.target("copy", false).is_err());
        assert!(reopened.target("copy", true).unwrap().1);
        assert!(reopened.validate_name("copy.schem").is_ok());
        assert!(standard.delete("copy.schem").is_err());
        assert!(reopened.validate_name("copy.schem").is_ok());
    }

    #[test]
    fn invalid_save_directories_cannot_create_partial_paths_or_use_the_default() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        for path in [
            "",
            ".",
            "./",
            "/",
            "../maps",
            "/maps",
            "part/../maps",
            "part//maps",
            ".hidden",
            "vol:maps",
            "part\\maps",
            "bad\0path",
        ] {
            assert!(Folder::within(&root, path).is_err(), "{path:?}");
        }
        assert!(!root.exists("worldedit"));
        root.create_dir("worldedit").unwrap();
        root.write("worldedit/regular", b"keep").unwrap();
        assert!(Folder::within(&root, "regular/maps").is_err());
        assert_eq!(root.read("worldedit/regular").unwrap(), b"keep");
        #[cfg(unix)]
        {
            root.create_dir("worldedit/other").unwrap();
            std::os::unix::fs::symlink("other", tmp.path().join("worldedit/alias")).unwrap();
            assert!(Folder::within(&root, "alias/maps").is_err());
            assert!(!root.exists("worldedit/other/maps"));
        }
        assert!(!root.exists("worldedit/schematics"));
    }

    #[test]
    fn watcher_excludes_invalid_names_but_the_converter_reports_existing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        let folder = Folder::within(&root, "schematics").unwrap();
        let name = "🪓 wool.schem";
        folder.0.write(name, b"not a schematic").unwrap();
        assert!(folder.validate_name(name).is_ok());
        assert!(folder.list().unwrap().is_empty());
        assert!(matches!(
            folder.target(name, true),
            Err(Error::InvalidFilename(_))
        ));
        assert!(matches!(
            folder.delete(name),
            Err(Error::InvalidFilename(_))
        ));
        assert!(folder.validate_name(name).is_ok());
        assert!(allowed_characters("folder/Player's house [1]+{roof}.schem"));
        for rejected in ["é.schem", "world&edit.schem", "x#2.schem"] {
            assert!(!allowed_characters(rejected));
        }
    }

    #[test]
    fn invalid_names_and_aliases_never_touch_non_schematic_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        let folder = Folder::within(&root, "schematics").unwrap();
        for name in [
            "",
            "../a",
            "/etc/foo",
            "x/../a",
            "x\\..\\a",
            "C:outside",
            "z//q",
            "a\0b",
        ] {
            assert!(folder.target(name, true).is_err());
            assert!(folder.delete(name).is_err());
        }
        folder.0.write("secret.txt", "untouched").unwrap();
        assert!(folder.delete("secret.txt").is_err());
        assert!(folder.list().unwrap().is_empty());
        #[cfg(unix)]
        {
            root.create_dir("elsewhere").unwrap();
            std::os::unix::fs::symlink(
                "../../elsewhere",
                tmp.path().join("worldedit/schematics/link"),
            )
            .unwrap();
            assert!(
                folder
                    .store(Path::new("link/escape.schem"), false, Sponge::V3, &sample())
                    .is_err()
            );
            assert!(!root.exists("elsewhere/escape.schem"));
        }
    }

    #[test]
    fn failed_overwrite_preserves_previous_file_and_cleans_staging() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        let folder = Folder::within(&root, "schematics").unwrap();
        let (path, overwrite) = folder.target("folder/example", false).unwrap();
        assert!(!overwrite);
        folder.store(&path, false, Sponge::V3, &sample()).unwrap();
        assert!(folder.target("folder/example.schem", false).is_err());
        assert!(folder.store(&path, false, Sponge::V3, &sample()).is_err());
        assert!(folder.target("folder/example", true).unwrap().1);
        let previous = folder.0.read(&path).unwrap();
        let mut invalid = sample();
        invalid.region.pos2 = Point::new(65_535, 0, 0);
        assert!(folder.store(&path, true, Sponge::V2, &invalid).is_err());
        assert_eq!(folder.0.read(&path).unwrap(), previous);
        assert_eq!(folder.list().unwrap().len(), 1);
        assert_eq!(folder.0.read_dir("folder").unwrap().count(), 1);
        folder.delete("folder/example.schem").unwrap();
        assert!(folder.list().unwrap().is_empty());
    }
}

#[cfg(test)]
mod completions {
    use super::*;
    use crate::internal::command::longer_prefix;

    #[test]
    fn original_case_spaces_and_legacy_format_are_preserved() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        for name in [
            "MixedCase.schem",
            "Two Cubes.schem",
            "Kit.schem",
            "MixedCase.txt",
            ".secret.schem",
        ] {
            dir.write(name, b"").unwrap();
        }
        dir.create_dir("Sub").unwrap();
        dir.write("Sub/Q.schematic", b"").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(tmp.path().join("Kit.schem"), tmp.path().join("alias.schem"))
            .unwrap();
        let folder = Folder(dir);
        let suggestions = |input: &str| folder.suggestions(longer_prefix(input)).unwrap();
        for input in ["m", "M", "MiX"] {
            assert_eq!(suggestions(input), ["MixedCase.schem"]);
        }
        for input in ["T", "two", "Two C"] {
            assert_eq!(suggestions(input), ["Two Cubes.schem"]);
        }
        for input in ["K", "Kİ", "Kı"] {
            assert_eq!(suggestions(input), ["Kit.schem"]);
        }
        for input in [
            "MixedCase.schem",
            "mixedcase.schem",
            "😀",
            "kit.schematic",
            "alias",
            "..",
        ] {
            assert!(suggestions(input).is_empty());
        }
        assert_eq!(suggestions("sub/q"), ["Sub/Q.schematic"]);
        let mut listed = folder
            .list()
            .unwrap()
            .into_iter()
            .map(|file| file.name)
            .collect::<Vec<_>>();
        let mut all = suggestions("");
        listed.sort();
        all.sort();
        assert_eq!(all, listed);
        assert_eq!(all.len(), 4);
        assert!(folder.validate_name("MixedCase.schem").is_ok());
        #[cfg(target_os = "linux")]
        assert!(folder.validate_name("mixedcase.schem").is_err());
    }
}
