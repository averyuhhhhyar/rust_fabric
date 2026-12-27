//! Live voxel snapshots and asynchronous surface extraction. Only owned
//! numbers cross the client, worker and render thread boundaries.
mod geometry;
mod index;
mod lights;
mod material;

use fabric::client::sections::{BlockInfo, Change, LeafCoverage, Stream};

use crate::mesh::Mesh;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    sync::{Arc, Mutex, mpsc},
    thread,
};

pub use index::Index;
type Pos = [i32; 3];
type Cells = [u32; 4096];
const AXES: [Pos; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];

// A side touching water also reads the cell above that water. At a section
// corner the dependent mesh is one level down and one section across.
const BELOW: [Pos; 4] = [[-1, -1, 0], [1, -1, 0], [0, -1, -1], [0, -1, 1]];

fn seam_changed(before: &Cells, after: &Cells, step: Pos) -> bool {
    let span = |direction| match direction {
        -1 => 0..1,
        1 => 15..16,
        _ => 0..16,
    };
    let columns = span(step[0]);
    for y in span(step[1]) {
        for z in span(step[2]) {
            let start = offset([columns.start, y, z]);
            let row = start..start + columns.len();
            if before[row.clone()] != after[row] {
                return true;
            }
        }
    }
    false
}

#[derive(Default)]
struct Region {
    cells: BTreeMap<Pos, Arc<Cells>>,
    masks: Vec<u32>,
    dirty: BTreeSet<Pos>,
    epoch: u64,
}

impl Region {
    const fn new() -> Self {
        Self {
            cells: BTreeMap::new(),
            masks: Vec::new(),
            dirty: BTreeSet::new(),
            epoch: 0,
        }
    }

    // Several block states can share a model. Keep the same one-based
    // mask ID for the entire world generation, including cached BLASes.
    fn intern(&mut self, faces: [[u32; 8]; 6]) -> Option<u32> {
        let words = faces.as_flattened();
        if words.iter().all(|&word| word == 0) {
            return None;
        }
        let (saved, tail) = self.masks.as_chunks::<48>();
        debug_assert!(tail.is_empty());
        if let Some(index) = saved.iter().position(|item| item == words) {
            return Some(index as u32 + 1);
        }
        let count = saved.len();
        if count == material::LEAF_LIMIT {
            return None;
        }
        self.masks.extend_from_slice(words);
        Some(count as u32 + 1)
    }

    fn update(&mut self, at: Pos, data: Option<Arc<Cells>>) {
        const AIR: &Cells = &[0; 4096];
        let previous = self.cells.get(&at);
        if previous == data.as_ref() {
            return;
        }
        let before = previous.map_or(AIR, Arc::as_ref);
        let after = data.as_deref().unwrap_or(AIR);
        self.dirty.insert(at);
        // An interior edit only needs a new BLAS for its own section.
        for step in AXES.into_iter().chain(BELOW) {
            let neighbor = std::array::from_fn(|i| at[i] + step[i]);
            if self.cells.contains_key(&neighbor)
                && !self.dirty.contains(&neighbor)
                && seam_changed(before, after, step)
            {
                self.dirty.insert(neighbor);
            }
        }
        if let Some(data) = data {
            self.cells.insert(at, data);
        } else {
            self.cells.remove(&at);
        }
    }

    fn changes(&mut self) -> Self {
        Self {
            epoch: self.epoch,
            cells: self.cells.clone(),
            masks: self.masks.clone(),
            dirty: std::mem::take(&mut self.dirty),
        }
    }

    fn sample(&self, at: Pos, local: Pos) -> u32 {
        let section = std::array::from_fn(|i| at[i] + (local[i] >> 4));
        self.cells
            .get(&section)
            .map_or(0, |cells| cells[offset(local.map(|v| v & 15))])
    }
}

fn offset([x, y, z]: Pos) -> usize {
    (x | z << 4 | y << 8) as usize
}

static WORLD: Mutex<Region> = Mutex::new(Region::new());

fn current() -> std::sync::MutexGuard<'static, Region> {
    WORLD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn install() {
    Stream {
        radius: 2,
        per_tick: 10,
        map: material::classify,
        changed: update,
    }
    .install_with_leaf_coverage(classify_leaf);
}

fn classify_leaf(info: BlockInfo<'_>, coverage: LeafCoverage<'_>) -> u32 {
    match current().intern(coverage.faces()) {
        Some(index) => material::leaf(index, info.water_height),
        None => material::classify(info),
    }
}

fn update(change: Change) {
    let mut region = current();
    match change {
        Change::Reset => {
            *region = Region {
                epoch: region.epoch.wrapping_add(1),
                ..Region::new()
            };
        }
        Change::Remove(at) => region.update(at, None),
        Change::Replace(at, cells) => {
            let visible = cells.iter().any(|&cell| cell != 0);
            region.update(at, visible.then_some(cells));
        }
    }
}

struct Surface {
    mesh: Mesh,
    // Two triangles per quad. The shader indexes by primitive_index / 2.
    faces: Vec<u32>,
}

struct Changes {
    epoch: u64,
    sections: Vec<(Pos, Option<Surface>, Option<Surface>)>,
    masks: Vec<u32>,
    lights: lights::Grid,
}

struct Worker {
    submit: Option<mpsc::SyncSender<Region>>,
    receive: mpsc::Receiver<Changes>,
    handle: Option<thread::JoinHandle<()>>,
    pending: bool,
}

impl Worker {
    fn start() -> io::Result<Self> {
        let (submit, work) = mpsc::sync_channel::<Region>(1);
        let (done, receive) = mpsc::sync_channel(1);
        let handle = thread::Builder::new()
            .name("raytrace-terrain".into())
            .spawn(move || {
                let mut sources = lights::Sources::default();
                while let Ok(region) = work.recv() {
                    let sections = region
                        .dirty
                        .iter()
                        .map(|&at| {
                            (
                                at,
                                Surface::extract(&region, at),
                                Surface::leaves(&region, at),
                            )
                        })
                        .collect();
                    if done
                        .send(Changes {
                            epoch: region.epoch,
                            sections,
                            lights: sources.rebuild(&region),
                            masks: region.masks,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        let mut region = current();
        let Region { dirty, cells, .. } = &mut *region;
        dirty.extend(cells.keys().copied());
        Ok(Self {
            submit: Some(submit),
            receive,
            handle: Some(handle),
            pending: false,
        })
    }

    // Exactly one batch in flight. While it runs, newer writes to the same
    // section coalesce. Never wait for a meshing worker on a live frame.
    fn poll(&mut self, epoch: u64, region: &mut Region) -> io::Result<Option<Changes>> {
        let result = match self.receive.try_recv() {
            Ok(value) => {
                self.pending = false;
                Some(value)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => return Err(io::ErrorKind::BrokenPipe.into()),
        };
        if !self.pending && !region.dirty.is_empty() {
            let queue = self.submit.as_ref().ok_or(io::ErrorKind::BrokenPipe)?;
            if let Err(failed) = queue.try_send(region.changes()) {
                let (work, error) = match failed {
                    mpsc::TrySendError::Disconnected(work) => (work, io::ErrorKind::BrokenPipe),
                    mpsc::TrySendError::Full(work) => (work, io::ErrorKind::WouldBlock),
                };
                region.dirty = work.dirty;
                return Err(error.into());
            }
            self.pending = true;
        }
        if epoch != region.epoch {
            // Never draw the previous dimension while its replacement loads.
            return Ok(Some(Changes {
                epoch: region.epoch,
                sections: Vec::new(),
                masks: Vec::new(),
                lights: lights::Grid::default(),
            }));
        }
        Ok(result.filter(|v| v.epoch == region.epoch))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.submit.take());
        if let Some(worker) = self.handle.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels() -> (Worker, mpsc::Receiver<Region>, mpsc::SyncSender<Changes>) {
        let (submit, work) = mpsc::sync_channel(1);
        let (done, receive) = mpsc::sync_channel(1);
        let worker = Worker {
            submit: Some(submit),
            receive,
            handle: None,
            pending: false,
        };
        (worker, work, done)
    }

    #[test]
    fn masks_keep_stable_indices_across_snapshots_and_refuse_overflow() {
        let mut region = Region::new();
        assert_eq!(region.intern([[0; 8]; 6]), None);
        let mut faces = [[0; 8]; 6];
        faces[5][7] = 1;
        assert_eq!(region.intern(faces), Some(1));
        assert_eq!(region.intern(faces), Some(1));
        let snapshot = region.changes();
        faces[2][1] = 2;
        assert_eq!(region.intern(faces), Some(2));
        assert_eq!(region.masks[48 + 17], 2);
        assert_eq!(snapshot.masks.len(), 48);
        assert_eq!(snapshot.masks[47], 1);
        region.masks.resize(material::LEAF_LIMIT * 48, 0);
        assert_eq!(region.intern(faces), Some(2));
        faces[1][3] = 3;
        assert_eq!(region.intern(faces), None);
    }

    #[test]
    fn a_failed_worker_reports_an_error_and_preserves_queued_edits() {
        let (mut worker, work, done) = channels();
        let mut region = Region::new();
        region.update([0; 3], Some(Arc::new([1; 4096])));
        drop(work);
        assert!(worker.poll(0, &mut region).is_err());
        assert!(region.dirty.contains(&[0; 3]));
        drop(done);
        assert!(worker.poll(0, &mut region).is_err());
    }

    #[test]
    fn world_reset_discards_the_old_mesh_and_coalesces_edits_during_rebuild() {
        let (mut worker, work, done) = channels();
        let mut region = Region::new();
        region.update([0; 3], Some(Arc::new([1; 4096])));
        assert!(worker.poll(0, &mut region).unwrap().is_none());
        let previous = work.try_recv().unwrap();

        region = Region {
            epoch: 1,
            ..Region::new()
        };
        region.update([0; 3], Some(Arc::new([2; 4096])));
        let reset = worker.poll(0, &mut region).unwrap().unwrap();
        assert_eq!(reset.epoch, 1);
        assert!(reset.sections.is_empty());
        region.update([0; 3], Some(Arc::new([3; 4096])));
        assert!(work.try_recv().is_err());

        done.try_send(Changes {
            epoch: previous.epoch,
            sections: vec![([0; 3], None, None)],
            masks: Vec::new(),
            lights: lights::Grid::default(),
        })
        .unwrap();
        assert!(worker.poll(1, &mut region).unwrap().is_none());
        let replacement = work.try_recv().unwrap();
        assert_eq!(replacement.epoch, 1);
        assert_eq!(replacement.cells[&[0; 3]][0], 3);
        assert!(region.dirty.is_empty());
    }

    #[test]
    fn changing_or_unloading_a_section_invalidates_both_sides_of_its_seam() {
        let mut region = Region::new();
        let left = [-1, 0, 0];
        let right = [0; 3];
        let data = Arc::new([0x01778899; 4096]);
        region.update(left, Some(data.clone()));
        assert_eq!(region.changes().dirty, BTreeSet::from([left]));
        region.update(right, Some(data.clone()));
        assert_eq!(region.changes().dirty, BTreeSet::from([left, right]));
        region.update(right, Some(data));
        assert!(region.dirty.is_empty());
        region.update(right, None);
        assert_eq!(region.dirty, BTreeSet::from([left, right]));
    }

    #[test]
    fn only_edited_faces_and_lower_edges_invalidate_neighbor_meshes() {
        let mut region = Region::new();
        let center = [0; 3];
        let solid = Arc::new([0x01778899; 4096]);
        for at in AXES.into_iter().chain(BELOW) {
            region.update(at, Some(solid.clone()));
        }
        region.changes();
        // Cover the interior, every face, every edge and every corner.
        for i in 0..27 {
            let local = [i % 3, i / 3 % 3, i / 9].map(|n| [0, 7, 15][n]);
            let mut expected = BTreeSet::from([center]);
            for step in AXES.into_iter().chain(BELOW) {
                let section = std::array::from_fn(|i| (local[i] + step[i]) >> 4);
                if section == step {
                    expected.insert(section);
                }
            }
            for value in [0x28ccddff, 0x24ccddff, 0] {
                let data = (value != 0).then(|| {
                    let mut cells = [0; 4096];
                    cells[offset(local)] = value;
                    Arc::new(cells)
                });
                region.update(center, data);
                assert_eq!(region.changes().dirty, expected, "cell {local:?}");
            }
        }
    }
}
