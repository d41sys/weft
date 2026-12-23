//! Reed-Solomon check words over the binary fields GF(2^m) the matrix codes use.

/// GF(2^m) as tables of powers and logarithms of its generator 2.
pub(crate) struct Field {
    exp: Vec<u16>,
    log: Vec<u16>,
}

impl Field {
    /// The field of `size` elements (a power of two) reduced by `poly`.
    pub(crate) fn new(size: usize, poly: u32) -> Field {
        let mut exp = vec![0u16; (size - 1) * 2];
        let mut log = vec![0u16; size];
        let mut x = 1u32;
        for i in 0..size - 1 {
            exp[i] = x as u16;
            exp[i + size - 1] = x as u16;
            log[x as usize] = i as u16;
            x <<= 1;
            if x >= size as u32 {
                x ^= poly;
            }
        }
        Field { exp, log }
    }

    fn mul(&self, a: u16, b: u16) -> u16 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] as usize + self.log[b as usize] as usize]
        }
    }

    /// The `count` check words of `data`, whose generator polynomial has the roots
    /// `2^first ..= 2^(first + count - 1)`.
    pub(crate) fn check(&self, data: &[u16], count: usize, first: usize) -> Vec<u16> {
        let order = self.log.len() - 1;
        // The generator, highest power first, without its leading 1.
        let mut gen_poly = vec![0u16; count];
        if count == 0 {
            return gen_poly;
        }
        gen_poly[count - 1] = 1;
        for i in 0..count {
            let root = self.exp[(first + i) % order];
            for j in 0..count {
                gen_poly[j] = self.mul(gen_poly[j], root);
                if j + 1 < count {
                    gen_poly[j] ^= gen_poly[j + 1];
                }
            }
        }
        let mut rem = vec![0u16; count];
        for &d in data {
            let factor = d ^ rem[0];
            rem.rotate_left(1);
            rem[count - 1] = 0;
            for (r, &g) in rem.iter_mut().zip(&gen_poly) {
                *r ^= self.mul(g, factor);
            }
        }
        rem
    }
}
