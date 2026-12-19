use rustyfyx_world::{ChunkKey, LocalPos, World, wire::*};

#[test]
fn two_wire_formats_apply_to_one_world() {
    let mut w = World::default();
    let single = BlockUpdate {
        block: [-1, -1, -1],
        state: 128,
    };
    let mut bytes = vec![255; 8];
    bytes.extend([128, 1]);
    assert_eq!(single.encode().unwrap(), bytes);
    BlockUpdate::decode(&bytes).unwrap().apply(&mut w);
    assert_eq!(w.state([-1; 3]), 128);

    let batch = SectionUpdate {
        key: ChunkKey::of([-1; 3]),
        changes: vec![
            (LocalPos::of([-1; 3]), 0),
            (LocalPos::of([-16, -15, -14]), 1),
        ],
    };
    let mut bytes = vec![255; 8];
    // count=2, remove local 0xfff, insert state 1 at local 0x021.
    bytes.extend([2, 0xff, 0x1f, 0xa1, 0x20]);
    assert_eq!(batch.encode().unwrap(), bytes);
    SectionUpdate::decode(&bytes).unwrap().apply(&mut w);
    assert_eq!(w.state([-1; 3]), 0);
    assert_eq!(w.state([-16, -15, -14]), 1);
    assert_eq!(w.surface().count(), 6);
}
#[test]
fn invalid_or_truncated_bodies_are_rejected() {
    let batch = SectionUpdate {
        key: ChunkKey::default(),
        changes: vec![(LocalPos::of([0; 3]), 17)],
    };
    let mut bytes = batch.encode().unwrap();
    for end in 0..bytes.len() {
        assert_eq!(SectionUpdate::decode(&bytes[..end]), Err(Error::Truncated));
    }
    bytes.push(0);
    assert_eq!(SectionUpdate::decode(&bytes), Err(Error::TrailingBytes));
    let mut invalid = vec![0; 8];
    write_var_int(&mut invalid, 4097);
    assert_eq!(SectionUpdate::decode(&invalid), Err(Error::InvalidCount));
    assert_eq!(read_var_long(&mut &[255; 10][..]), Err(Error::Overflow));
    assert_eq!(
        read_var_int(&mut &[255, 255, 255, 255, 16][..]),
        Err(Error::Overflow)
    );
}
#[test]
fn whole_section_update_preserves_every_id_and_location() {
    let key = ChunkKey::new([-123, 456, -321]).unwrap();
    let batch = SectionUpdate {
        key,
        changes: (0..4096)
            .map(|i| (LocalPos::from_index(i).unwrap(), 1 + i as u32))
            .collect(),
    };
    let decoded = SectionUpdate::decode(&batch.encode().unwrap()).unwrap();
    assert_eq!(decoded, batch);
    let mut w = World::default();
    decoded.apply(&mut w);
    assert_eq!(w.surface().count(), 1536);
    for (p, state) in batch.changes {
        assert_eq!(w.state(key.block(p)), state);
    }
}
