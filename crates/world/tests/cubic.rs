use rustyfyx_world::{
    Chunk, ChunkKey, LocalPos, View, World, java_block,
    wire::{BlockUpdate, Error, SectionUpdate},
};
use std::collections::BTreeSet;

#[test]
fn signed_space_roundtrips_independently_on_every_axis() {
    for axis in 0..3 {
        for v in [
            i64::MIN,
            i64::MIN + 15,
            -(1 << 58) - 1,
            -513,
            -512,
            -17,
            -16,
            -1,
            0,
            1,
            15,
            16,
            511,
            512,
            (1 << 58) + 7,
            i64::MAX,
        ] {
            let mut p = [-1, 2, -3];
            p[axis] = v;
            let key = ChunkKey::of(p);
            assert_eq!(key.xyz()[axis], v.div_euclid(16));
            assert_eq!(key.block(LocalPos::of(p)), p);
            assert_eq!(ChunkKey::from_bytes(key.bytes()), Some(key));
            assert_eq!(
                key.region()[axis] * 32 + i64::from(key.region_local()[axis]),
                key.xyz()[axis]
            );
        }
    }
    assert!(ChunkKey::new([0, ChunkKey::MAX + 1, 0]).is_none());
    assert!(ChunkKey::new([ChunkKey::MIN - 1, 0, 0]).is_none());
}

#[test]
fn local_index_and_wire_order_are_distinct_bijections() {
    for index in 0..4096 {
        let local = LocalPos::from_index(index).unwrap();
        assert_eq!(local.index(), index);
        assert_eq!(LocalPos::from_packed(local.pack()), Some(local));
        let [x, y, z] = local.xyz();
        assert_eq!(local.pack() as i32, x * 256 + z * 16 + y);
    }
    assert_eq!(LocalPos::of([-2, 19, 36]).pack(), 0xe43);
    assert_eq!(LocalPos::of([-2, 19, 36]).index(), 0x34e);
    assert!(LocalPos::from_index(4096).is_none());
    assert!(LocalPos::from_packed(4096).is_none());
}

#[test]
fn stacked_cubes_keep_ids_and_mesh_seams_after_eviction() {
    for axis in 0..3 {
        for y in [-(1_i64 << 57), 0, 1 << 57] {
            let mut a = [y; 3];
            let b = a;
            a[axis] -= 1;
            let low = ChunkKey::of(a);
            let high = ChunkKey::of(b);
            let mut w = World::default();
            w.set_state(a, 30583);
            w.set_state(b, 51);
            assert_eq!(w.chunk_count(), 2);
            assert_eq!(w.chunk_surface(low).count(), 5);
            assert_eq!(w.chunk_surface(high).count(), 5);
            let bytes = w.unload(low).unwrap().encode();
            assert_eq!(w.state(b), 51);
            assert_eq!(w.chunk_surface(high).count(), 6);
            w.load(Chunk::decode(&bytes).unwrap());
            assert_eq!(w.state(a), 30583);
            assert_eq!(w.surface().count(), 10);
            assert_eq!(w.state([0; 3]), if y == 0 { 51 } else { 0 });
        }
    }
}

#[test]
fn snapshot_expands_without_losing_previous_states() {
    let key = ChunkKey::new([31, -999999999, 7]).unwrap();
    let mut c = Chunk::new(key);
    for i in 0..4096 {
        let p = LocalPos::from_index(i).unwrap();
        assert_eq!(c.set(p, 1 << (i % 32)), 0);
    }
    assert_eq!(c.occupied(), 4096);
    let mut bytes = c.encode();
    let d = Chunk::decode(&bytes).unwrap();
    assert_eq!(d.key(), key);
    for i in 0..4096 {
        assert_eq!(d.get(LocalPos::from_index(i).unwrap()), 1 << (i % 32));
    }
    assert_eq!(d.voxels().count(), 4096);
    for len in [0, 4, 27, 28, 29, bytes.len() - 1] {
        assert!(Chunk::decode(&bytes[..len]).is_none());
    }
    bytes[28] = 0;
    assert!(Chunk::decode(&bytes).is_none());
    bytes[28] = 32;
    bytes[0] = 0;
    assert!(Chunk::decode(&bytes).is_none());
}

#[test]
fn view_changes_are_exact_and_duplicate_free() {
    let a = View::new(ChunkKey::default(), [2, 1, 3]);
    let old = BTreeSet::from_iter(a.keys());
    assert_eq!(old.len(), 5 * 3 * 7);
    for x in [-4, 0, 1, 10] {
        for y in [-7, -1, 0, 1, 4] {
            for z in [-6, -1, 0, 5] {
                let b = View::new(ChunkKey::new([x, y, z]).unwrap(), [1, 2, 2]);
                let new = BTreeSet::from_iter(b.keys());
                let leaving: Vec<_> = a.excluding(b).collect();
                assert_eq!(leaving.len(), old.difference(&new).count());
                assert_eq!(
                    BTreeSet::from_iter(leaving),
                    old.difference(&new).copied().collect()
                );
                assert_eq!(
                    BTreeSet::from_iter(b.excluding(a)),
                    new.difference(&old).copied().collect()
                );
            }
        }
    }
    let top = View::new(ChunkKey::new([ChunkKey::MAX; 3]).unwrap(), [1; 3]);
    assert_eq!(top.keys().count(), 8);
    let above = View::new(ChunkKey::new([0, 1, 0]).unwrap(), [2, 1, 3]);
    assert_eq!(above.excluding(a).count(), 35);
    assert!(above.excluding(a).all(|key| key.xyz()[1] == 2));
}

#[test]
fn high_altitude_rays_preserve_sub_block_precision() {
    let mut w = World::default();
    for y in [1 << 56, -(1 << 56)] {
        let anchor = [3, y, 7];
        let target = [3, y + 1, 7];
        w.set_state(target, 21);
        assert_eq!(
            w.first_solid(anchor, [0.25, 0.25, 0.25], [0.25, 1.25, 0.25]),
            Some(target)
        );
        assert_eq!(
            w.first_solid(anchor, [0.25, 0.25, 0.25], [0.25, 0.99, 0.25]),
            None
        );
        assert_eq!(
            w.first_solid(anchor, [0.25, 1.25, 0.25], [0.25, 1.25, 0.25]),
            None
        );
    }
}

#[test]
fn java_export_never_truncates_native_positions() {
    for p in [[-33554432, -2048, -33554432], [33554431, 2047, 33554431]] {
        assert!(java_block(p).is_some());
    }
    for p in [
        [33554432, 0, 0],
        [0, 2048, 0],
        [0, -2049, 0],
        [0, 0, -33554433],
        [i64::MIN; 3],
    ] {
        assert_eq!(
            BlockUpdate { block: p, state: 1 }.encode(),
            Err(Error::OutOfRange)
        );
    }
    for p in [
        [0, 524288, 0],
        [-2097153, 0, 0],
        [0, -524289, 0],
        [0, 0, 2097152],
        [ChunkKey::MAX; 3],
    ] {
        assert_eq!(
            SectionUpdate {
                key: ChunkKey::new(p).unwrap(),
                changes: vec![]
            }
            .encode(),
            Err(Error::OutOfRange)
        );
    }
}

#[test]
fn distant_mesh_is_identical_at_both_ends_of_each_axis() {
    let build = |k: ChunkKey| {
        let mut w = World::default();
        for p in [[0, 0, 0], [1, 0, 0], [15, 15, 15]] {
            w.set(k.block(LocalPos::of(p)), true);
        }
        let mesh = w.local_mesh(k).collect::<Vec<_>>();
        assert_eq!(mesh.len(), 16);
        assert!(mesh.iter().flatten().flatten().all(|v| *v <= 16));
        mesh
    };
    let reference = build(ChunkKey::default());
    for key in [ChunkKey::MIN, ChunkKey::MAX] {
        assert_eq!(build(ChunkKey::new([key; 3]).unwrap()), reference);
    }
}
