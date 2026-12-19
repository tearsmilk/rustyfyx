//! BlockGetter.traverseBlocks: ordered traversal, not a shape collision test.
use crate::java::BlockPos;

/// Visits the first cell of the extended segment first. Returning Some stops traversal.
/// Both endpoints are extended by a small fraction of the segment length
/// before flooring, including on exact block boundaries.
pub fn traverse<T>(
    from: [f64; 3],
    to: [f64; 3],
    mut visit: impl FnMut(BlockPos) -> Option<T>,
) -> Option<T> {
    if from.map(f64::to_bits) == to.map(f64::to_bits) {
        return None;
    }
    let mut step = [0i32; 3];
    let mut next = [0.; 3];
    let mut delta = [0.; 3];
    let mut cell = [0i32; 3];
    for i in 0..3 {
        let a = from[i] - 1.0e-7 * (to[i] - from[i]);
        let b = to[i] - 1.0e-7 * (from[i] - to[i]);
        if ![a, b]
            .iter()
            .all(|v| v.is_finite() && v.floor() >= i32::MIN as f64 && v.floor() <= i32::MAX as f64)
        {
            return None;
        }
        cell[i] = a.floor() as i32;
        let d = b - a;
        step[i] = if d == 0. {
            0
        } else if d > 0. {
            1
        } else {
            -1
        };
        delta[i] = if step[i] == 0 {
            f64::MAX
        } else {
            f64::from(step[i]) / d
        };
        // With a stationary axis on an integer plane the first crossing is
        // zero. The Java callback can therefore see the same cell twice.
        let frac = a - a.floor();
        next[i] = delta[i] * if step[i] > 0 { 1. - frac } else { frac };
    }
    loop {
        if let Some(hit) = visit(BlockPos(cell)) {
            return Some(hit);
        }
        // Strict comparisons give Z, Y, X priority on simultaneous crossings.
        let mut axis = 2;
        for i in [1, 0] {
            if next[i] < next[axis] {
                axis = i;
            }
        }
        if next[axis] > 1. || !next[axis].is_finite() {
            return None;
        }
        cell[axis] = cell[axis].checked_add(step[axis])?;
        next[axis] += delta[axis];
    }
}
