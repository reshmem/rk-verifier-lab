use crate::verifier::domain::Block;
// A match consumes the complete descriptor, including wiring, outputs, flags
// and constants. Rebuild the field from the matched algebra, independent of
// changes in the host scalar field. Unrecognized programs stay interpreted.
pub(super) fn recognize(b: &Block, desc: &[u8]) -> Option<Box<crate::field::Field>> {
    let p = b.modulus;
    if !matches!(p, 2147483647 | 2013265921 | 2130706433)
        || ![1, 2, 4].contains(&b.left_width)
        || ![1, 2, 4].contains(&b.right_width)
        || b.state_width != b.left_width.max(b.right_width)
    {
        return None;
    }
    for tower in [true, false] {
        if !tower && (p == 2147483647 || b.left_width == 2 || b.right_width == 2) {
            continue;
        }
        if crate::templates::program(p, tower, b.left_width, b.right_width, b.mask(), true) != desc
        {
            continue;
        }
        let mut levels = vec![];
        let mut level = |degree: u8, c: &[u32]| {
            levels.push(degree);
            for x in c {
                levels.extend(x.to_le_bytes())
            }
        };
        let nr = match p {
            2147483647 => p - 1,
            2130706433 => 3,
            _ => p - 11,
        };
        if tower {
            level(2, &[nr, 0]);
            level(2, &[if p == 2147483647 { 2 } else { 0 }, 1, 0, 0]);
        } else {
            level(4, &[nr, 0, 0, 0]);
        }
        return crate::field::Field::define(&p.to_le_bytes(), &levels)
            .ok()
            .map(Box::new);
    }
    None
}
