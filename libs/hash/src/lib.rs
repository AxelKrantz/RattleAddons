//! Checksums and a cryptographic hash: SHA-256 (FIPS 180-4), CRC-32 (the IEEE polynomial of zlib, PNG and gzip) and
//! Adler-32 (RFC 1950, zlib's own checksum).
//!
//! Each has a one-shot function and a hasher that takes the input in pieces: `new`, then `update` any number of times,
//! then `finalize`. Both give the same result however the input is split.
//!
//! In the dialect an overflowing `+` panics, so the arithmetic that is meant to wrap says so with `wrapping_add`.

/// The SHA-256 of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize()
}

/// The CRC-32 of `data`, as zlib's `crc32` gives it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut hasher = Crc32::new();
    hasher.update(data);
    hasher.finalize()
}

/// The Adler-32 of `data`, as zlib's `adler32` gives it.
pub fn adler32(data: &[u8]) -> u32 {
    let mut hasher = Adler32::new();
    hasher.update(data);
    hasher.finalize()
}

/// Lowercase hex of a digest, as `shasum` prints it.
pub fn to_hex(bytes: &[u8]) -> String {
    let digits = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for index in 0..bytes.len() {
        let byte = bytes[index];
        text.push(digits[(byte >> 4) as usize] as char);
        text.push(digits[(byte & 15) as usize] as char);
    }
    text
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01,
    0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
    0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
    0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08,
    0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const INITIAL: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];

/// SHA-256, fed in pieces.
#[derive(Clone, Debug)]
pub struct Sha256 {
    state: [u32; 8],
    /// Input not yet compressed, always fewer than 64 bytes.
    block: [u8; 64],
    filled: usize,
    /// Bytes taken so far. The standard limits a message to 2^64 bits, which this wraps past.
    length: u64,
}

impl Sha256 {
    pub fn new() -> Sha256 {
        Sha256 { state: INITIAL, block: [0; 64], filled: 0, length: 0 }
    }

    pub fn update(&mut self, data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);
        for index in 0..data.len() {
            self.block[self.filled] = data[index];
            self.filled += 1;
            if self.filled == 64 {
                compress(&mut self.state, &self.block);
                self.filled = 0;
            }
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let bits = self.length.wrapping_mul(8);
        self.block[self.filled] = 0x80;
        self.filled += 1;
        if self.filled > 56 {
            while self.filled < 64 {
                self.block[self.filled] = 0;
                self.filled += 1;
            }
            compress(&mut self.state, &self.block);
            self.filled = 0;
        }
        while self.filled < 56 {
            self.block[self.filled] = 0;
            self.filled += 1;
        }
        let tail = bits.to_be_bytes();
        for index in 0..8 {
            self.block[56 + index] = tail[index];
        }
        compress(&mut self.state, &self.block);
        let mut digest = [0u8; 32];
        for word in 0..8 {
            let bytes = self.state[word].to_be_bytes();
            for index in 0..4 {
                digest[word * 4 + index] = bytes[index];
            }
        }
        digest
    }
}

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for t in 0..16 {
        w[t] = u32::from_be_bytes([block[t * 4], block[t * 4 + 1], block[t * 4 + 2], block[t * 4 + 3]]);
    }
    for t in 16..64 {
        let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
        let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
        w[t] = w[t - 16].wrapping_add(s0).wrapping_add(w[t - 7]).wrapping_add(s1);
    }
    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];
    let mut f = state[5];
    let mut g = state[6];
    let mut h = state[7];
    for t in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choose = (e & f) ^ (!e & g);
        let t1 = h.wrapping_add(s1).wrapping_add(choose).wrapping_add(K[t]).wrapping_add(w[t]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(majority);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

/// CRC-32 with the reflected polynomial 0xEDB88320, initial value and final XOR 0xFFFFFFFF, fed in pieces. The
/// lookup table is built by `new`.
#[derive(Clone, Debug)]
pub struct Crc32 {
    table: [u32; 256],
    value: u32,
}

impl Crc32 {
    pub fn new() -> Crc32 {
        let mut table = [0u32; 256];
        for n in 0..256 {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
            }
            table[n] = c;
        }
        Crc32 { table, value: 0xFFFFFFFF }
    }

    pub fn update(&mut self, data: &[u8]) {
        let mut c = self.value;
        for index in 0..data.len() {
            c = self.table[((c ^ data[index] as u32) & 0xFF) as usize] ^ (c >> 8);
        }
        self.value = c;
    }

    pub fn finalize(self) -> u32 {
        self.value ^ 0xFFFFFFFF
    }
}

const ADLER_MOD: u32 = 65521;

/// Adler-32, fed in pieces.
#[derive(Clone, Copy, Debug)]
pub struct Adler32 {
    a: u32,
    b: u32,
}

impl Adler32 {
    pub fn new() -> Adler32 {
        Adler32 { a: 1, b: 0 }
    }

    pub fn update(&mut self, data: &[u8]) {
        // Both stay below 65521, so neither sum below can overflow a u32.
        for index in 0..data.len() {
            self.a = (self.a + data[index] as u32) % ADLER_MOD;
            self.b = (self.b + self.a) % ADLER_MOD;
        }
    }

    pub fn finalize(self) -> u32 {
        (self.b << 16) | self.a
    }
}

#[cfg(test)]
mod tests;
