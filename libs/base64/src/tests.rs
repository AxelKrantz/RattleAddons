use super::hex;
use super::*;

/// A small LCG, so that the property tests are repeatable and need no crate.
struct Random(u64);

impl Random {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }

    fn below(&mut self, limit: u32) -> u32 {
        self.next_u32() % limit
    }

    fn bytes(&mut self, length: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(length);
        let mut index = 0;
        while index < length {
            out.push(self.next_u32() as u8);
            index += 1;
        }
        out
    }
}

// RFC 4648 section 10.
const RFC_VECTORS: [(&str, &str); 7] = [
    ("", ""),
    ("f", "Zg=="),
    ("fo", "Zm8="),
    ("foo", "Zm9v"),
    ("foob", "Zm9vYg=="),
    ("fooba", "Zm9vYmE="),
    ("foobar", "Zm9vYmFy"),
];

const RFC_HEX: [(&str, &str); 7] = [
    ("", ""),
    ("f", "66"),
    ("fo", "666F"),
    ("foo", "666F6F"),
    ("foob", "666F6F62"),
    ("fooba", "666F6F6261"),
    ("foobar", "666F6F626172"),
];

// Made by Python's `base64` module from random bytes: (hex, standard padded, URL-safe unpadded).
const ORACLE: [(&str, &str, &str); 12] = [
    ("a5", "pQ==", "pQ"),
    ("4dca", "Tco=", "Tco"),
    ("182530", "GCUw", "GCUw"),
    ("bb1d6d13", "ux1tEw==", "ux1tEw"),
    ("2cded6237b", "LN7WI3s=", "LN7WI3s"),
    ("2ed91e3f721fcb", "LtkeP3Ifyw==", "LtkeP3Ifyw"),
    ("1971174494d6493c9d5c3460be31201e", "GXEXRJTWSTydXDRgvjEgHg==", "GXEXRJTWSTydXDRgvjEgHg"),
    (
        "69fedaa0eee8b9997f5c7c2999fdafe593253cd654af4dfad71427a0aeb3fe",
        "af7aoO7ouZl/XHwpmf2v5ZMlPNZUr0361xQnoK6z/g==",
        "af7aoO7ouZl_XHwpmf2v5ZMlPNZUr0361xQnoK6z_g",
    ),
    (
        "e9232f8af2211f9ee491c5b10becb5563bfc1e6f93427ecbc8fe2955e5cd8e46",
        "6SMvivIhH57kkcWxC+y1Vjv8Hm+TQn7LyP4pVeXNjkY=",
        "6SMvivIhH57kkcWxC-y1Vjv8Hm-TQn7LyP4pVeXNjkY",
    ),
    (
        "dc8ed4b7c2764d2a5a4d767706f85d8690024ad6bda3401be9c8cbccc935f6cd1f",
        "3I7Ut8J2TSpaTXZ3BvhdhpACSta9o0Ab6cjLzMk19s0f",
        "3I7Ut8J2TSpaTXZ3BvhdhpACSta9o0Ab6cjLzMk19s0f",
    ),
    (
        "61226ae15338ae1a34004d33ba0d246ac04c81b1baf23e3bf9eef5f79f2b4934af87f5520b69b94b0d982e85bb55b672a872637acd7466fcb60e0e8ff18463b0",
        "YSJq4VM4rho0AE0zug0kasBMgbG68j47+e71958rSTSvh/VSC2m5Sw2YLoW7VbZyqHJjes10Zvy2Dg6P8YRjsA==",
        "YSJq4VM4rho0AE0zug0kasBMgbG68j47-e71958rSTSvh_VSC2m5Sw2YLoW7VbZyqHJjes10Zvy2Dg6P8YRjsA",
    ),
    (
        "e4b2ba29703474f064ac68f700f5b02b3dc666f45bdeaa2ccaedcd2b5157410e4dee4af2b34f430a073447de636c0e806c957ba684d6431fb5ead7424d09e15d024c5848f23d1fa6f7361d7f618d1532e70e20e2a6668de7f47e8467e546d53ec8e2a125",
        "5LK6KXA0dPBkrGj3APWwKz3GZvRb3qosyu3NK1FXQQ5N7krys09DCgc0R95jbA6AbJV7poTWQx+16tdCTQnhXQJMWEjyPR+m9zYdf2GNFTLnDiDipmaN5/R+hGflRtU+yOKhJQ==",
        "5LK6KXA0dPBkrGj3APWwKz3GZvRb3qosyu3NK1FXQQ5N7krys09DCgc0R95jbA6AbJV7poTWQx-16tdCTQnhXQJMWEjyPR-m9zYdf2GNFTLnDiDipmaN5_R-hGflRtU-yOKhJQ",
    ),
];

#[test]
fn rfc_vectors() {
    for (plain, encoded) in RFC_VECTORS {
        assert_eq!(encode(plain.as_bytes()), encoded);
        assert_eq!(decode(encoded), Ok(plain.as_bytes().to_vec()));
    }
}

#[test]
fn rfc_hex_vectors() {
    for (plain, encoded) in RFC_HEX {
        assert_eq!(hex::encode_upper(plain.as_bytes()), encoded);
        assert_eq!(hex::decode(encoded), Ok(plain.as_bytes().to_vec()));
    }
}

#[test]
fn oracle_vectors() {
    for (digits, standard, url) in ORACLE {
        let plain = hex::decode(digits).unwrap();
        assert_eq!(hex::encode(plain.as_slice()), digits);
        assert_eq!(encode(plain.as_slice()), standard);
        assert_eq!(encode_url(plain.as_slice()), url);
        assert_eq!(decode(standard), Ok(plain.clone()));
        assert_eq!(decode_url(url), Ok(plain));
    }
}

#[test]
fn every_byte_value() {
    let mut all = Vec::new();
    let mut byte = 0;
    while byte < 256 {
        all.push(byte as u8);
        byte += 1;
    }
    let text = encode(all.as_slice());
    assert_eq!(text.len(), 344);
    assert_eq!(decode(text.as_str()), Ok(all.clone()));
    assert_eq!(hex::decode(hex::encode(all.as_slice()).as_str()), Ok(all.clone()));
    assert_eq!(hex::decode(hex::encode_upper(all.as_slice()).as_str()), Ok(all));
}

#[test]
fn round_trips() {
    let mut random = Random(1);
    let mut length = 0;
    while length < 300 {
        let plain = random.bytes(length);
        for alphabet in [Alphabet::Standard, Alphabet::UrlSafe] {
            for pad in [true, false] {
                let text = encode_config(plain.as_slice(), alphabet, pad);
                assert_eq!(text.len(), encoded_len(length, pad));
                assert_eq!(decode_config(text.as_str(), alphabet, pad), Ok(plain.clone()));
            }
        }
        assert_eq!(hex::decode(hex::encode(plain.as_slice()).as_str()), Ok(plain));
        length += 1;
    }
}

#[test]
fn padding_is_strict() {
    assert_eq!(decode("Zg"), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Zg="), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Zg==="), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Z==="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode("===="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode("Zg==Zg=="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode("Z=g="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode_url("Zg=="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode_url("Zg"), Ok(b"f".to_vec()));
    assert_eq!(decode_url("Z"), Err(DecodeError::InvalidLength));
    assert_eq!(decode_url("Zm9vY"), Err(DecodeError::InvalidLength));
}

#[test]
fn wrong_alphabet_and_bytes() {
    assert_eq!(decode("-_=="), Err(DecodeError::InvalidByte(0, b'-')));
    assert_eq!(decode_url("+/"), Err(DecodeError::InvalidByte(0, b'+')));
    assert_eq!(decode("Zm9v\nYg=="), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Zm 9"), Err(DecodeError::InvalidByte(2, b' ')));
    assert_eq!(decode("Zm9\u{e9}"), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Zm\u{e9}"), Err(DecodeError::InvalidByte(2, 0xc3)));
}

#[test]
fn last_symbol_must_be_canonical() {
    assert_eq!(decode("Zh=="), Err(DecodeError::InvalidLastSymbol(1, b'h')));
    assert_eq!(decode("Zm9="), Err(DecodeError::InvalidLastSymbol(2, b'9')));
    assert_eq!(decode_url("Zh"), Err(DecodeError::InvalidLastSymbol(1, b'h')));
}

/// Every 2- and 3-symbol text decodes exactly when it is the encoding of what it decodes to.
#[test]
fn short_tails_are_unique() {
    let table = STANDARD_SYMBOLS;
    let mut first = 0;
    while first < 64 {
        let mut second = 0;
        while second < 64 {
            let mut text = String::new();
            text.push(table[first] as char);
            text.push(table[second] as char);
            let two = decode_config(text.as_str(), Alphabet::Standard, false);
            match two {
                Ok(plain) => assert_eq!(encode_config(plain.as_slice(), Alphabet::Standard, false), text),
                Err(error) => assert_eq!(error, DecodeError::InvalidLastSymbol(1, table[second])),
            }
            let mut third = 0;
            while third < 64 {
                let mut longer = text.clone();
                longer.push(table[third] as char);
                longer.push('=');
                match decode(longer.as_str()) {
                    Ok(plain) => {
                        assert_eq!(plain.len(), 2);
                        assert_eq!(encode(plain.as_slice()), longer);
                    }
                    Err(error) => assert_eq!(error, DecodeError::InvalidLastSymbol(2, table[third])),
                }
                third += 1;
            }
            second += 1;
        }
        first += 1;
    }
}

/// Random texts over the symbols and `=`: whatever decodes encodes back to the same text.
#[test]
fn random_texts_decode_only_if_canonical() {
    let symbols = b"AZaz09+/-_=Qgw";
    let mut random = Random(2);
    let mut decoded = 0;
    let mut round = 0;
    while round < 20000 {
        let length = random.below(13) as usize;
        let mut text = String::new();
        let mut index = 0;
        while index < length {
            text.push(symbols[random.below(symbols.len() as u32) as usize] as char);
            index += 1;
        }
        for alphabet in [Alphabet::Standard, Alphabet::UrlSafe] {
            for pad in [true, false] {
                if let Ok(plain) = decode_config(text.as_str(), alphabet, pad) {
                    assert_eq!(encode_config(plain.as_slice(), alphabet, pad), text);
                    decoded += 1;
                }
            }
        }
        round += 1;
    }
    assert!(decoded > 1000);
}

#[test]
fn hex_errors() {
    assert_eq!(hex::decode("abc"), Err(hex::HexError::OddLength));
    assert_eq!(hex::decode("zz"), Err(hex::HexError::InvalidByte(0, b'z')));
    assert_eq!(hex::decode("0g"), Err(hex::HexError::InvalidByte(1, b'g')));
    assert_eq!(hex::decode("aB0f"), Ok(vec![0xab, 0x0f]));
    assert_eq!(hex::decode("\u{e9}"), Err(hex::HexError::InvalidByte(0, 0xc3)));
    assert_eq!(hex::encode(b"\x00\xff\x10"), "00ff10");
    assert_eq!(hex::encode_upper(b"\x00\xff\x10"), "00FF10");
}

#[test]
fn errors_display() {
    assert_eq!(DecodeError::InvalidByte(3, 32).to_string(), "invalid byte 32 at offset 3");
    assert_eq!(DecodeError::InvalidLength.to_string(), "invalid length");
    assert_eq!(hex::HexError::OddLength.to_string(), "odd number of hex digits");
}
