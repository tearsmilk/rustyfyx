//! Java 26.3 packet bodies. Callers handle transport framing and state registries.
use crate::{
    ChunkKey, LocalPos, Position, VOLUME, World,
    java::{BlockPos, SectionPos},
    java_block,
};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Overflow,
    InvalidCount,
    InvalidState,
    OutOfRange,
    TrailingBytes,
}

fn take<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], Error> {
    let (a, b) = input.split_at_checked(N).ok_or(Error::Truncated)?;
    *input = b;
    Ok(a.try_into().unwrap())
}

fn read_unsigned(input: &mut &[u8], bits: u32) -> Result<u64, Error> {
    let mut result = 0;
    for shift in (0..bits).step_by(7) {
        let [b] = take(input)?;
        let payload = u64::from(b & 127);
        if bits - shift < 7 && payload >= (1 << (bits - shift)) {
            return Err(Error::Overflow);
        }
        result |= payload << shift;
        if b & 128 == 0 {
            return Ok(result);
        }
    }
    Err(Error::Overflow)
}
pub fn read_var_int(input: &mut &[u8]) -> Result<i32, Error> {
    Ok(read_unsigned(input, 32)? as i32)
}
pub fn read_var_long(input: &mut &[u8]) -> Result<i64, Error> {
    Ok(read_unsigned(input, 64)? as i64)
}
pub fn write_var_int(out: &mut Vec<u8>, n: i32) {
    write_var_long(out, i64::from(n as u32));
}
pub fn write_var_long(out: &mut Vec<u8>, n: i64) {
    let mut v = n as u64;
    while v >= 128 {
        out.push((v as u8 & 127) | 128);
        v >>= 7;
    }
    out.push(v as u8);
}
fn finish(input: &[u8]) -> Result<(), Error> {
    if input.is_empty() {
        Ok(())
    } else {
        Err(Error::TrailingBytes)
    }
}

/// ClientboundBlockUpdatePacket, before mapping IDs into registry objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockUpdate {
    pub block: Position,
    pub state: u32,
}
impl BlockUpdate {
    pub fn encode(self) -> Result<Vec<u8>, Error> {
        let p = java_block(self.block).ok_or(Error::OutOfRange)?;
        let mut bytes = p.pack().to_be_bytes().to_vec();
        write_var_int(
            &mut bytes,
            self.state.try_into().map_err(|_| Error::InvalidState)?,
        );
        Ok(bytes)
    }
    pub fn decode(mut input: &[u8]) -> Result<Self, Error> {
        let block = BlockPos::unpack(i64::from_be_bytes(take(&mut input)?))
            .0
            .map(i64::from);
        let state = read_var_int(&mut input)?
            .try_into()
            .map_err(|_| Error::InvalidState)?;
        finish(input)?;
        Ok(Self { block, state })
    }
    pub fn apply(self, world: &mut World) {
        world.set_state(self.block, self.state);
    }
}

/// ClientboundSectionBlocksUpdatePacket. Decode completely before mutating the world.
#[derive(Debug, PartialEq, Eq)]
pub struct SectionUpdate {
    pub key: ChunkKey,
    pub changes: Vec<(LocalPos, u32)>,
}
impl SectionUpdate {
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        if self.changes.len() > VOLUME {
            return Err(Error::InvalidCount);
        }
        let s = self.key.java_section().ok_or(Error::OutOfRange)?;
        let mut bytes = s.pack().to_be_bytes().to_vec();
        write_var_int(&mut bytes, self.changes.len() as i32);
        for &(local, state) in &self.changes {
            if state > i32::MAX as u32 {
                return Err(Error::InvalidState);
            }
            write_var_long(
                &mut bytes,
                (i64::from(state) << 12) | i64::from(local.pack()),
            );
        }
        Ok(bytes)
    }
    pub fn decode(mut input: &[u8]) -> Result<Self, Error> {
        let s = SectionPos::unpack(i64::from_be_bytes(take(&mut input)?));
        let key = ChunkKey::new(s.0.map(i64::from)).ok_or(Error::OutOfRange)?;
        let count = read_var_int(&mut input)?;
        if !(0..=VOLUME as i32).contains(&count) {
            return Err(Error::InvalidCount);
        }
        let mut changes = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let item = read_var_long(&mut input)?;
            let state = item >> 12;
            if !(0..=i64::from(i32::MAX)).contains(&state) {
                return Err(Error::InvalidState);
            }
            changes.push((
                LocalPos::from_packed(item as u16 & 4095).unwrap(),
                state as u32,
            ));
        }
        finish(input)?;
        Ok(Self { key, changes })
    }
    pub fn apply(&self, world: &mut World) {
        for &(local, state) in &self.changes {
            world.set_state(self.key.block(local), state);
        }
    }
}
