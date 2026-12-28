// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! ChunkCommands deletion requests. Never accept a path from untrusted
//! JSON as authority. The game supplies the active server root, dimensions
//! and, at enqueue time only, the exact world of this command.
use super::{Call, PRIMARY, chunks, order, rich};
use crate::command::feedback::{GRAY, LINK};
use fabric::{
    java::{JObject, Java},
    server::chat::{Click, RichSpan},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Error, ErrorKind, Result},
    path::{Path, PathBuf},
};

mod files;
mod regions;
#[cfg(test)]
mod tests;

type Point = [i32; 2];
const LIMIT: usize = 65536;
const MAX_REQUEST: u64 = 4 << 20;
const REQUEST: &str = "delete_chunks.json";
const SECRET: &str = ".worldedit-delete.key";

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ChunkRequest",
    name = "live",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;)Ljava/lang/String;"
)]
fn live(java: &mut Java, level: &JObject<'_>) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ChunkRequest",
    name = "startup",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;)Ljava/lang/String;"
)]
fn startup(java: &mut Java, server: &JObject<'_>) -> fabric::Result<String> {}

#[fabric::java_method(class = "dev.rustfabric.worldedit.ChunkRequest", name = "authenticate")]
fn authenticate(java: &mut Java, key: &str, body: &str, expected: &str) -> fabric::Result<String> {}

type Sign<'a> = dyn FnMut(&str, &str, &str) -> Result<String> + 'a;

fn signing(java: &mut Java<'_, '_>) -> impl FnMut(&str, &str, &str) -> Result<String> {
    |key, body, expected| {
        authenticate(java, key, body, expected)
            .map_err(|_| Error::other("request authentication failed"))
    }
}

fn require(ok: bool, reason: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::new(ErrorKind::InvalidData, reason))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    batches: Vec<Batch>,
    #[serde(rename = "_rustfabric")]
    signature: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Batch {
    world_path: PathBuf,
    backup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    deletion_predicates: Option<[Before; 1]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chunks: Option<Vec<Point>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_chunk: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_chunk: Option<Point>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    property: String,
    comparison: String,
    value: String,
}

impl Batch {
    fn new(world_path: PathBuf, before: Option<i32>) -> Self {
        Self {
            world_path,
            backup: true,
            chunks: None,
            min_chunk: None,
            max_chunk: None,
            deletion_predicates: before.map(|time| {
                [Before {
                    property: "modification".into(),
                    comparison: "<".into(),
                    value: time.to_string(),
                }]
            }),
        }
    }
    fn cutoff(&self) -> Result<Option<i32>> {
        let Some([p]) = &self.deletion_predicates else {
            return Ok(None);
        };
        require(
            p.property == "modification" && p.comparison == "<",
            "invalid modification predicate",
        )?;
        p.value.parse::<i32>().map(Some).map_err(Error::other)
    }
    fn count(&self) -> Result<usize> {
        self.cutoff()?;
        require(self.backup, "only backed up requests are supported")?;
        let valid = |p: &Point| p.iter().all(|n| (-1_875_000..1_875_000).contains(n));
        let count = match (&self.chunks, self.min_chunk, self.max_chunk) {
            (Some(rows), None, None) if rows.iter().all(valid) => rows.len(),
            (None, Some(lo), Some(hi))
                if valid(&lo) && valid(&hi) && lo[0] <= hi[0] && lo[1] <= hi[1] =>
            {
                ((hi[0] - lo[0] + 1) as usize).saturating_mul((hi[1] - lo[1] + 1) as usize)
            }
            _ => return Err(Error::other("invalid chunk coordinates")),
        };
        require((1..=LIMIT).contains(&count), "select 1 to 65,536 chunks")?;
        Ok(count)
    }
}

impl Request {
    fn total(&self) -> Result<usize> {
        require(
            (1..=256).contains(&self.batches.len()),
            "too many pending selections",
        )?;
        let mut count = 0;
        for batch in &self.batches {
            count += batch.count()?;
            require(count <= LIMIT, "more than 65,536 pending chunks")?;
        }
        Ok(count)
    }
}

// Resolve only dimension paths supplied by the current server. The
// signed identity also detects directory replacement between restarts.
struct Profile {
    config: files::Dir,
    world: files::Dir,
    root: PathBuf,
    dimensions: BTreeMap<PathBuf, PathBuf>,
}

// Keep exactly the directory handles authenticated during startup.
// Reopening a dimension after verifying its identity would allow a
// directory replacement to redirect a valid request.
struct Target {
    dimension: files::Dir,
    region: Option<files::Dir>,
}

type Targets = BTreeMap<PathBuf, Target>;

impl Profile {
    fn open(config: files::Dir, scope: &str) -> Result<Self> {
        let mut paths = scope.lines().map(Path::new);
        let root = paths
            .next()
            .ok_or_else(|| Error::other("server is not available"))?;
        let world = files::Dir::absolute(root)?;
        let mut dimensions = BTreeMap::new();
        for path in paths {
            let relative = path.strip_prefix(root).map_err(Error::other)?;
            require(
                relative.starts_with("dimensions")
                    && relative.components().count() >= 3
                    && dimensions
                        .insert(path.to_owned(), relative.to_owned())
                        .is_none(),
                "ambiguous dimension path",
            )?;
        }
        require(!dimensions.is_empty(), "no active dimension storage")?;
        Ok(Self {
            config,
            world,
            root: root.to_owned(),
            dimensions,
        })
    }

    fn dimension(&self, path: &Path) -> Result<files::Dir> {
        let relative = self
            .dimensions
            .get(path)
            .ok_or_else(|| Error::other("foreign dimension or server"))?;
        self.world.child(relative)
    }

    fn sign(
        &self,
        request: &Request,
        key: &str,
        sign: &mut Sign<'_>,
        pinned: &mut Targets,
    ) -> Result<String> {
        request.total()?;
        for batch in &request.batches {
            if let std::collections::btree_map::Entry::Vacant(entry) =
                pinned.entry(batch.world_path.clone())
            {
                let dimension = self.dimension(&batch.world_path)?;
                let region = match dimension.child(Path::new("region")) {
                    Err(e) if e.kind() == ErrorKind::NotFound => None,
                    other => Some(other?),
                };
                entry.insert(Target { dimension, region });
            }
        }
        let mut dirs = BTreeMap::new();
        for (path, owner) in pinned {
            let dimension = owner.dimension.identity()?;
            let region = owner
                .region
                .as_ref()
                .map(files::Dir::identity)
                .transpose()?;
            dirs.insert(path, (dimension, region));
        }
        let body = serde_json::to_string(&(
            "WorldEdit/delete_chunks/1",
            &self.root,
            self.world.identity()?,
            self.config.identity()?,
            dirs,
            &request.batches,
        ))?;
        let mac = sign(key, &body, &request.signature)?;
        require(
            files::hex(&mac) && (request.signature.is_empty() || request.signature == mac),
            "request authentication failed",
        )?;
        Ok(mac)
    }

    fn pending(
        &self,
        key: &str,
        sign: &mut Sign<'_>,
        pinned: &mut Targets,
    ) -> Result<(Request, files::Stamp)> {
        let (bytes, stamp) = self.config.read(REQUEST, MAX_REQUEST)?;
        let request: Request = serde_json::from_slice(&bytes)?;
        require(files::hex(&request.signature), "missing authentication")?;
        self.sign(&request, key, sign, pinned)?;
        Ok((request, stamp))
    }

    fn enqueue(&self, batch: Batch, sign: &mut Sign<'_>) -> Result<(usize, usize)> {
        let count = batch.count()?;
        let _lock = self.config.lock()?;
        let _owner = self.world.lock()?;
        let mut pinned = Targets::new();
        require(
            !self.config.exists(".delete_chunks.processing")?
                && !self.world.exists(".worldedit-delete.claimed")?
                && !self.config.exists(files::STAGE)?,
            "previous request requires recovery",
        )?;
        let (mut request, prior, key) = if self.config.exists(REQUEST)? {
            let key = self.world.secret()?.0;
            let (req, stamp) = self.pending(&key, sign, &mut pinned)?;
            (req, Some(stamp), key)
        } else {
            require(
                !self.world.exists(SECRET)?,
                "another or incomplete deletion request exists",
            )?;
            let key = sign("", "", "")?;
            require(files::hex(&key), "invalid request key")?;
            (
                Request {
                    batches: Vec::new(),
                    signature: String::new(),
                },
                None,
                key,
            )
        };
        request.batches.push(batch);
        request.signature.clear();
        request.signature = self.sign(&request, &key, sign, &mut pinned)?;
        let total = request.total()?;
        regions::groups(&request)?;
        let bytes = serde_json::to_vec_pretty(&request)?;
        require(
            bytes.len() as u64 <= MAX_REQUEST,
            "deletion request too large",
        )?;
        if prior.is_none() {
            self.world.save(SECRET, key.as_bytes())?;
        }
        self.config.publish(&bytes, prior)?;
        Ok((count, total))
    }
}

fn problem(e: io::Error) -> crate::Error {
    crate::Error::message(format!("Failed to write chunk list: {e}"))
}

pub(super) fn schedule(call: &mut Call, before: Option<i32>) -> crate::Result<()> {
    let selection = call.selection()?;
    let config = call.source.config_dir()?;
    let scope = call.source.with_level_java(live)?;
    let (path, scope) = scope
        .split_once('\n')
        .ok_or_else(|| crate::Error::message("Couldn't find world folder for this world."))?;
    let mut batch = Batch::new(path.into(), before);
    if selection.is_cuboid() {
        let lo = selection.bounds.min();
        let hi = selection.bounds.max();
        batch.min_chunk = Some([lo.x >> 4, lo.z >> 4]);
        batch.max_chunk = Some([hi.x >> 4, hi.z >> 4]);
    } else {
        let mut cells = chunks(&selection)?;
        if cells.len() > LIMIT {
            return Err(crate::Error::message("Too many selected chunks."));
        }
        order::visit(call.source, &mut cells)?;
        batch.chunks = Some(cells.into_iter().map(|p| [p.y, p.z]).collect());
    }
    let profile =
        Profile::open(files::Dir::config(&config).map_err(problem)?, scope).map_err(problem)?;
    let (count, total) = call
        .source
        .with_java(|java| Ok(profile.enqueue(batch, &mut signing(java))))?
        .map_err(problem)?;
    let message =
        format!("{count} chunk(s) have been marked for deletion the next time the server starts.");
    call.source.reply_rich(&[RichSpan::new(&message)])?;
    if total != count {
        call.source.reply(
            &format!("{total} chunks total marked for deletion. (May have overlaps)."),
            GRAY,
        )?;
    }
    call.source.reply_rich(&[
        rich(
            "You can mark more chunks for deletion, or to stop now, run: ",
            PRIMARY,
        ),
        rich("/stop", LINK).click(Click::Suggest("/stop")),
    ])?;
    Ok(())
}

pub(crate) fn consume(java: &mut Java, server: &JObject<'_>, config: &Path) {
    let mut run = || -> Result<()> {
        let dir = match files::Dir::config(config) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        if !dir.exists(REQUEST)? {
            return Ok(());
        }
        let scope = startup(java, server).map_err(|_| Error::other("missing startup context"))?;
        let profile = Profile::open(dir, &scope)?;
        let count = profile.consume(&mut signing(java))?;
        eprintln!("RustEdit processed {count} matching chunks.");
        Ok(())
    };
    if let Err(e) = run() {
        eprintln!(
            "RustEdit did not complete pending chunk deletion. Check the manifest, region backups and startup log. {e}"
        );
    }
}
