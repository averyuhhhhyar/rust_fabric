use super::*;
use crate::client::sections::LightPlane;

fn frame() -> Vec<i32> {
    let mut words = vec![MAGIC, -38, 7, -8, 1];
    words.extend(0..CELLS as i32);
    for section in 0..27 {
        words.push(if section == 13 { 3 } else { 2 });
        words.extend((0..64).map(|q| q + 64 * section));
        words.extend([section % 16, 16]);
        words.extend([i32::from_ne_bytes([0x21, 0x43, 0x65, 0x87]); 512]);
    }
    words
}

#[test]
fn owned_grids_use_x_then_z_then_y() {
    fn can_send<T: Send + Sync + 'static>() {}
    can_send::<Neighborhood>();
    let mut words = frame();
    let n = Neighborhood::decode(&words).unwrap();
    words.fill(-1);
    assert_eq!(n.center(), [-38, 7, -8]);
    for (i, &value) in n.states().iter().enumerate() {
        let i = i as i32;
        assert_eq!(value, i);
        assert_eq!(n.state([i % 20 - 2, i / 400 - 2, i / 20 % 20 - 2]), Some(i));
    }
    for i in 0..27 {
        let s = n.section([i % 3 - 1, i / 9 - 1, i / 3 % 3 - 1]).unwrap();
        assert_eq!(s.status == SectionStatus::Populated, i == 13);
        for (j, &id) in s.biomes().unwrap().iter().enumerate() {
            assert_eq!(id, i * 64 + j as i32);
        }
        assert!(s.lighting.has_skylight);
        assert_eq!(s.lighting.block, LightPlane::Uniform((i % 16) as u8));
        for j in 0..4096 {
            assert_eq!(s.lighting.sky.get(j), Some((j % 8) as u8 + 1));
        }
    }
    for v in [i32::MIN, -3, 18, i32::MAX] {
        assert!(n.state([0, v, 0]).is_none());
        assert!(n.section([v, 0, 0]).is_none());
    }
}

#[test]
fn missing_neighbors_preserve_status_and_lighting() {
    let mut words = vec![MAGIC, 0, -4, 0, 0];
    words.extend([-1; CELLS]);
    for i in 0..27 {
        words.extend([i32::from(i < 9), 5, -1]);
    }
    let n = Neighborhood::decode(&words).unwrap();
    assert_eq!(n.state([-2, -2, -2]), None);
    let below = n.section([1, -1, 1]).unwrap();
    assert_eq!(below.status, SectionStatus::OutsideBuildHeight);
    assert_eq!(below.lighting.block.get(17), Some(5));
    assert!(!below.lighting.has_skylight);
    assert_eq!(below.lighting.sky, LightPlane::Absent);
    assert_eq!(below.biomes(), None);
    assert_eq!(n.section([0; 3]).unwrap().status, SectionStatus::Unloaded);
    *words.last_mut().unwrap() = 0;
    assert!(Neighborhood::decode(&words).is_none());
    *words.last_mut().unwrap() = -1;
    words[5 + CELLS - 1] = 1;
    assert!(Neighborhood::decode(&words).is_none());
}

#[test]
fn malformed_data_cannot_publish_partial_snapshots() {
    let mut words = frame();
    for n in [0, 4, 5, CELLS + 4, CELLS + 5, CELLS + 6, words.len() - 1] {
        assert!(Neighborhood::decode(&words[..n]).is_none());
    }
    let start = 5 + CELLS;
    for (offset, value) in [
        (0, 0),
        (1, -(1 << 21)),
        (2, (1 << 19) - 1),
        (3, i32::MAX),
        (4, 2),
        (5, -1),
        (start, 4),
        (start + 1, -1),
        (start + 65, 17),
        (start + 66, -2),
    ] {
        let old = std::mem::replace(&mut words[offset], value);
        assert!(Neighborhood::decode(&words).is_none(), "word {offset}");
        words[offset] = old;
    }
    words.push(1);
    assert!(Neighborhood::decode(&words).is_none());
}

#[test]
fn every_plane_dense_fits_exactly() {
    let mut words = vec![MAGIC, (1 << 21) - 2, -(1 << 19) + 1, 0, 1];
    words.extend([7; CELLS]);
    for _ in 0..27 {
        words.push(3);
        words.extend([5; 64]);
        for _ in 0..2 {
            words.push(16);
            words.extend([-1; 512]);
        }
    }
    assert_eq!(words.len(), Neighborhood::MAX_WORDS);
    assert!(Neighborhood::decode(&words).is_some());
}
