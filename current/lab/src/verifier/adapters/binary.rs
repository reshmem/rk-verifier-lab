use crate::verifier::application::{BinaryField, Execution};

// Additional binary-field experiment on the original OpFieldDefine wire format.
// Literal descriptors only. Any unhandled width falls through to Ross.
impl Execution {
    pub(crate) fn define(&mut self, p: &[u8], desc: &[u8]) {
        self.binary = None;
        if !self.mode.recognizes() || p != [2] {
            return;
        }
        if desc == [&[128, 0x87][..], &[0u8; 15]].concat() {
            self.binary = Some(BinaryField::Gf128)
        } else if desc
            == [
                &[64, 0x1b][..],
                &[0; 7],
                &[3],
                &1u64.to_le_bytes(),
                &1u64.to_le_bytes(),
                &[0; 8],
            ]
            .concat()
        {
            self.binary = Some(BinaryField::Gf64Cubic)
        }
    }
}
pub(super) trait Elem: Copy + Default {
    fn read(x: &[u8]) -> Self;
    fn append(self, v: &mut Vec<u8>, w: usize);
    fn mul(self, y: Self) -> Self;
    fn add(self, y: Self) -> Self;
}
impl Elem for u128 {
    fn read(x: &[u8]) -> Self {
        Self::from_le_bytes(x.try_into().unwrap())
    }
    fn append(self, v: &mut Vec<u8>, _: usize) {
        v.extend(self.to_le_bytes())
    }
    fn add(self, y: Self) -> Self {
        self ^ y
    }
    fn mul(mut self, mut y: Self) -> Self {
        let mut z = 0;
        for _ in 0..128 {
            z ^= self & 0u128.wrapping_sub(y & 1);
            y >>= 1;
            self = (self << 1) ^ (0x87 & 0u128.wrapping_sub(self >> 127));
        }
        z
    }
}
impl Elem for [u64; 3] {
    fn read(x: &[u8]) -> Self {
        let mut a = [0; 3];
        for (i, w) in x.chunks_exact(8).enumerate() {
            a[i] = u64::from_le_bytes(w.try_into().unwrap())
        }
        a
    }
    fn append(self, v: &mut Vec<u8>, w: usize) {
        for x in &self[..w / 8] {
            v.extend(x.to_le_bytes())
        }
    }
    fn add(self, y: Self) -> Self {
        std::array::from_fn(|j| self[j] ^ y[j])
    }
    fn mul(self, y: Self) -> Self {
        let mut z = [0; 5];
        for i in 0..3 {
            for j in 0..3 {
                let (mut a, mut b) = (self[i], y[j]);
                for _ in 0..64 {
                    z[i + j] ^= a & 0u64.wrapping_sub(b & 1);
                    b >>= 1;
                    a = (a << 1) ^ (0x1b & 0u64.wrapping_sub(a >> 63));
                }
            }
        }
        [z[0] ^ z[3], z[1] ^ z[3] ^ z[4], z[2] ^ z[4]]
    }
}
pub(super) fn binary<E: Elem>(
    a: &[u8],
    b: &[u8],
    n: usize,
    m: usize,
    wa: usize,
    wb: usize,
    bits: Option<u64>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(m * wa.max(wb));
    for i in 0..m {
        let mut z = E::default();
        if let Some(q) = bits {
            z = E::read(&a[i * wa..][..wa]);
            for j in 0..n {
                if q >> j & 1 != 0 {
                    z = z.mul(E::read(&b[(i * n + j) * wb..][..wb]))
                }
            }
        } else {
            for j in 0..n {
                z = z.add(E::read(&a[(i * n + j) * wa..][..wa]).mul(E::read(&b[j * wb..][..wb])))
            }
        }
        z.append(&mut out, wa.max(wb));
    }
    out
}
