// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit selection events. Generate updates only for an opted-in client.
//! The CUI codec sends one raw UTF-8 event per custom payload.
use super::{
    CuboidRegion, Point, SelectionMode, Selector,
    round::{Kind, Round},
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Revision {
    mode: SelectionMode,
    setup_epoch: u32,
    round_epoch: u32,
    primary: Option<Point>,
    secondary: Option<Point>,
    vertices: usize,
}

const MAX_MESSAGES: usize = 1024;

impl Selector {
    pub(crate) fn revision(&self) -> Revision {
        Revision {
            mode: self.mode,
            setup_epoch: self.setup_epoch,
            round_epoch: self.round_epoch,
            primary: self.primary,
            secondary: self.secondary,
            vertices: self.polygon.as_ref().map_or(0, |p| p.len())
                + self.hull.as_ref().map_or(0, |h| h.counts().0),
        }
    }

    fn cui_type(&self, version: i32) -> &'static str {
        match self.mode {
            SelectionMode::Polygon { .. } => "polygon2d",
            SelectionMode::Round(Kind::Cylinder) if version >= 1 => "cylinder",
            SelectionMode::Round(_) if version >= 1 => "ellipsoid",
            SelectionMode::Convex if version >= 3 => "polyhedron",
            _ => "cuboid",
        }
    }

    pub(crate) fn events(&self, version: i32, previous: Option<Revision>) -> Vec<String> {
        let next = self.revision();
        if previous == Some(next) {
            return Vec::new();
        }
        let shape = self.cui_type(version);
        let setup = previous
            .is_none_or(|prior| prior.mode != self.mode || prior.setup_epoch != self.setup_epoch)
            || (self.primary.is_none() && self.secondary.is_none());
        let mut events = Vec::new();
        let reset = || format!("s|{shape}");
        if setup {
            events.push(reset());
        }
        match self.mode {
            SelectionMode::Cuboid | SelectionMode::Extend => {
                let volume = match (self.primary, self.secondary) {
                    (Some(a), Some(b)) => CuboidRegion::new(a, b).volume() as i64,
                    _ => -1,
                };
                let delta = previous.filter(|prior| {
                    !setup
                        && self.mode == SelectionMode::Cuboid
                        && (prior.primary != self.primary) != (prior.secondary != self.secondary)
                        && (self.primary.is_some() || prior.primary.is_none())
                        && (self.secondary.is_some() || prior.secondary.is_none())
                });
                if !setup && delta.is_none() {
                    events.push(reset());
                }
                if let Some(at) = self.primary
                    && delta.is_none_or(|p| p.primary != Some(at))
                {
                    events.push(point(0, at, volume));
                }
                if let Some(at) = self.secondary
                    && delta.is_none_or(|p| p.secondary != Some(at))
                {
                    events.push(point(1, at, volume));
                }
            }
            SelectionMode::Round(kind) => {
                let region = self.round.unwrap_or_else(|| Round::new(kind, Point::ZERO));
                let center = region.primary();
                let radius = region.radius();
                let bounds = region.bounds();
                if shape == "cuboid" {
                    if kind != Kind::Cylinder || self.secondary.is_some() {
                        legacy(&mut events, bounds, region.volume());
                    }
                } else if kind == Kind::Cylinder {
                    events.push(format!(
                        "cyl|{}|{}|{}|{}.0|{}.0",
                        center.x, center.y, center.z, radius.x, radius.z
                    ));
                    events.push(vertical(bounds));
                } else {
                    for (id, p) in [center, radius].into_iter().enumerate() {
                        events.push(format!("e|{id}|{}|{}|{}", p.x, p.y, p.z));
                    }
                }
            }
            SelectionMode::Polygon { extend } => {
                if next.vertices + 2 > MAX_MESSAGES {
                    return Vec::new();
                }
                let append = previous.is_some_and(|prior| {
                    !setup && !extend && prior.vertices > 0 && prior.vertices + 1 == next.vertices
                });
                if !setup && !append {
                    events.push(reset());
                }
                if let Some(polygon) = &self.polygon {
                    let skip = if append { polygon.len() - 1 } else { 0 };
                    let volume = polygon.volume();
                    for (id, (x, z)) in polygon.vertices().iter().enumerate().skip(skip) {
                        events.push(format!("p2|{id}|{x}|{z}|{volume}"));
                    }
                    events.push(vertical(polygon.bounds()));
                } else {
                    events.push("mm|0|0".into());
                }
            }
            SelectionMode::Convex => {
                if !setup && next.vertices <= 1 {
                    events.push(reset());
                }
                if let Some(hull) = &self.hull {
                    let volume = hull.preview_bounds().map_or(0, CuboidRegion::volume);
                    if shape == "cuboid" {
                        if let Some(bounds) = hull.bounds() {
                            legacy(&mut events, bounds, volume);
                        }
                    } else {
                        let (vertices, faces) = hull.counts();
                        if vertices + faces + 1 > MAX_MESSAGES {
                            return Vec::new();
                        }
                        let mut ids = HashMap::with_capacity(vertices);
                        for (id, at) in hull.vertices().into_iter().enumerate() {
                            ids.insert(at, id);
                            events.push(point(id, at, volume as i64));
                        }
                        for [a, b, c] in hull.faces() {
                            let (Some(i), Some(j), Some(k)) =
                                (ids.get(&a), ids.get(&b), ids.get(&c))
                            else {
                                continue;
                            };
                            events.push(format!("poly|{i}|{j}|{k}"));
                        }
                    }
                }
            }
        }
        events
    }
}
fn point(id: usize, at: Point, volume: i64) -> String {
    format!("p|{id}|{}|{}|{}|{volume}", at.x, at.y, at.z)
}
fn vertical(bounds: CuboidRegion) -> String {
    format!("mm|{}|{}", bounds.min().y, bounds.max().y)
}
fn legacy(events: &mut Vec<String>, bounds: CuboidRegion, volume: u64) {
    events.push(point(0, bounds.min(), volume as i64));
    events.push(point(1, bounds.max(), volume as i64));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuboid_handshake_incremental_corners_and_clear() {
        let mut selector = Selector::default();
        assert_eq!(selector.events(-1, None), ["s|cuboid"]);
        let a = selector.revision();
        selector.update(false, Point::new(-1, 160, 3));
        assert_eq!(selector.events(4, Some(a)), ["p|0|-1|160|3|-1"]);
        let b = selector.revision();
        selector.update(true, Point::new(1, 161, 4));
        assert_eq!(selector.events(4, Some(b)), ["p|1|1|161|4|12"]);
        assert_eq!(
            selector.events(4, None),
            ["s|cuboid", "p|0|-1|160|3|12", "p|1|1|161|4|12"]
        );
        let c = selector.revision();
        selector.clear();
        assert_eq!(selector.events(4, Some(c)), ["s|cuboid"]);
    }
}
