use super::*;

fn from_hex(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < bytes.len() {
        out.push(digit(bytes[index]) * 16 + digit(bytes[index + 1]));
        index += 2;
    }
    out
}

fn digit(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        _ => byte - b'a' + 10,
    }
}

// The SHA-256 examples that NIST publishes for FIPS 180-4: the empty, 24-, 448- and 896-bit messages. (message, digest).
const NIST: [(&str, &str); 4] = [
    ("", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
    ("abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
    (
        "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
    ),
    (
        "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
    ),
];

#[test]
fn nist_vectors() {
    for (message, digest) in NIST {
        assert_eq!(to_hex(&sha256(message.as_bytes())), digest);
    }
}

#[test]
fn one_million_a() {
    let data = vec![b'a'; 1000000];
    assert_eq!(to_hex(&sha256(&data)), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    // The same, fed 1000 bytes at a time.
    let mut hasher = Sha256::new();
    for _ in 0..1000 {
        hasher.update(&data[..1000]);
    }
    assert_eq!(to_hex(&hasher.finalize()), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    // Python's zlib.
    assert_eq!(crc32(&data), 0xdc25bfbc);
    assert_eq!(adler32(&data), 0x15d870f9);
}

#[test]
fn check_values() {
    // The CRC catalogue's check value for CRC-32/ISO-HDLC, and Wikipedia's Adler-32 example.
    assert_eq!(crc32(b"123456789"), 0xCBF43926);
    assert_eq!(adler32(b"Wikipedia"), 0x11E60398);
    assert_eq!(crc32(b""), 0);
    assert_eq!(adler32(b""), 1);
}

#[test]
fn adler_largest_sums() {
    // 100,000 bytes of 0xFF, where both sums wrap the modulus most often. From Python's zlib and hashlib.
    let data = vec![0xFFu8; 100000];
    assert_eq!(adler32(&data), 0x149a302c);
    assert_eq!(crc32(&data), 0x68c6cec4);
    assert_eq!(to_hex(&sha256(&data)), "be87f6dbe42cdf682276fbecab3636fbfcaa008cf454d635dd77872b50d940aa");
}

// Random bytes, with lengths around SHA-256's block and padding edges, hashed by Python's hashlib (checked against
// `shasum -a 256`), zlib.crc32 and zlib.adler32: (input hex, SHA-256, CRC-32, Adler-32).
const ORACLE: [(&str, &str, u32, u32); 14] = [
    ("7c", "cbe5cfdf7c2118a9c3d78ef1d684f3afa089201352886449a06a6511cfef74a7", 0x8bb1d29a, 0x007d007d),
    ("0ed0a8", "845a474d34d7138166eacda97f2ce86e1aca8f52dd3dce9f0da7c759d24c0675", 0xacea1add, 0x02750187),
    ("25c7108a5d2d5bbbef3be26f8a8b305920fce6a09613b53b272d9ad8bff431", "7959b8c22417518b83bf6a933905040f78c1371ed5da1360013cc918b9e3c4ca", 0x16b74403, 0xe7370f25),
    ("1cdd1f5859535228b29bffacaeb33359c98fc5e467148c1459c24a693a8015f6a5aa2b3163f4ede72d59defa8fcfb3db745a5e95d8f4c5", "95dafc59457898d4289f6734b57202ba53ed6070907744c16a9c9f3cbcc79e83", 0x2fb41845, 0xf93e1d9d),
    ("9e9337402f9d8e83f3c887698d156d288844ed9a42ca5972c630575c551a6bfe99e115f66fd9785339f3044412d8e84e2f766e3f39277995", "31d6dffa28f2171e61e468eb1f6ce7bacdd5e6898e335eeaf1d216ee6bd663af", 0x100a441a, 0xfb6a19ff),
    ("4f90246c41a5c5c761970b64dc2e246066cb34ea2c1fdc2c05e8e8742a485ad94bc88ced2d27dc240d8abc593cd3d7d1a184ffd841860c7f1f", "27e816cb484f8a8ba4f24904d63ed2b8925760a6bff6f7cb2a6a847192785ab8", 0x8e96dd4d, 0xf7e31b17),
    ("d5c72dd4141ecfede61c42fcee73d1ad1a7ab203b1dad7200bd6c00debbc34f286986e3253777bec4bd6dec8633e494c2e6a72cc11b11972b5e5cebc356828", "7f16352518bcdb12f53c74360ad7ce6d1c0658619a9bb7b2613281bbf1d88c0f", 0x87a90cb8, 0x47d820e9),
    ("0fa350b38eed8b7d3f0ae52f477ed53c162815b58290a81a39a99fab195cb30d90c1aeaa6345a035af874b10b4335c1134b602113ef90cffe4f79bbd17b59adf", "89fdea9e67d47ee5dec6f46ac5d7eb9b4aaba9de20595d424c878bbdcafe6b93", 0xc58bdc2d, 0x93eb1d6b),
    ("8315c5fc6a3c96b548694eae35479f9654e1abfbdef95c7e1fc6a2676badab9f51ad77ea6b2a0cf57550fee705afabf788d06e6e3ce8fbe9a6e32b3ac4a501121d", "ff2085e75ca121eed6bf4060c560f11c9ed7c6253b91277cd3022f8288d9ae6e", 0xf81c98b1, 0x900b233d),
    ("6effe934124528d0e7a0526d1355c2eebc2f8835af9a09a737af047d0b340298861e29f8b4b98679b40fef5066e5cbeab3299c475b98d12a868a17007bf8b004f070567726075669955743f00b754fac40e3b4318d4e69043fa3ca7fd0e9f30f58c7ec786a2ab86105c8a8695bc13b4bdfe1acce984e5d", "a9b215c07bc3e1f0f0fdbb3901049eb2a1cd7b66fbbc4ac6260ae5d80bd51ee6", 0xff1012bb, 0x2a2a395d),
    ("613199c241d8217afc77e252c6890c87dbafe37fd29036be666b47af868fd394fd39392ec3fcb0d9c22fa027b3966e375661047b7c0db2ee49053e00e1695e6e77a3221d6e3d86aa7160121d4ad399c8c69d1f9c101d75719f84ae40e8f1ee0591f371e6822cef6d3eb1f189aa4e6615eb872d39cbf34aef", "ad3efe71e821aa947b0e5a4a921dffbd6cb9bee8c6e929ffc2e95e782aff4c49", 0xbb0ab454, 0x53f23c8c),
    ("55d62badf2743d1ae74c9750ee5cae75f2ec7c0bc7e91b4567d2e3201e31072cf731c9942ba4b9d0457e90567445c062371d06bee553a2e1555a6b97a9c29aa5c3ee02186d0cd82cfb0166cb36f53f97bb6144acf4a77f1449cdb8f7dac8404a4a40716cf64add7ddd72f777bdb3a5acac0f8836364d7f5657966ba487d8d535", "80e29cdbe53dfa220bd84023b6b6bc7ae8e7a6778d66a4199e36855a8ba49804", 0x1a482a2d, 0x45b74160),
    ("34e494d6e2fec10f76e530a3cc70bf02124475edf98a3e628f560991f6cd19269c8ed2520e73089c91ba6fe14a9ee199975ac616e46e3752215f37beda66b802be8eb11009cec66926ba66bb68661a2d4a5891ad83e10b89d4a17aca889bc2ca6d1a15271d8037208d8d0124512244042d8497f99687173868486a78fab3d3788a6d70837d278bdca348feb5446dbdc9ef430adba916a3f551b6ea35770ac3b5593d49ed70ab3f74bbe15ca126ca4f36f7272ccea0451128d076e6901575d61565fba95f89235519", "e1d9eda19a6b32b3a330384e1300338ded2f01d436ce5d3233da1d460ecdaf59", 0xf02ea590, 0x6557607a),
    ("256203057c6cc362025508997c17c7dbef32515c3b8a3626506fd83e5fc08e5d8a83615f397f11c7ca4fbd61ebaf17e8e842adae62168ffb7f6c91e05827fc6904e6f75a3acc8b8698f14e6aadb4406224c283a40a7140d517cc548a898cb045d733b79585a60caceb51e860e047ce5a50176ea4f38ee7461b7374cd4b427c17c023c8cd0be5817532697d681b3ad132d588a76d24fe21097c3c5d8931dd55eaa4469bf167df8c7b2236581800a2a37aaf63637f1ac4238bd13accce5beb1f1ed74eb36695e6479047bcf53afdf1c422266b25f42ed2fa8956689a2ab096ed5a2094c47dd0313f4c38a5bbdc14e21a3321358b96381981d0ac367a78b4a3c7f14e1afc1608768c3b4e3d37f54210b2a63e1973b019ce7e7be67f23c94edf8a8b0c12d6381710dc18f1c24f19", "9fc7be31a5f7d9fbc8ea7c7ecd150c56b888183e5d299ad3c613c0a6f1761a5a", 0xae33b734, 0x52348ef1),
];

#[test]
fn oracle_vectors() {
    for (input, digest, crc, adler) in ORACLE {
        let data = from_hex(input);
        assert_eq!(to_hex(&sha256(&data)), digest);
        assert_eq!(crc32(&data), crc);
        assert_eq!(adler32(&data), adler);
    }
}

fn pieces_agree(data: &[u8]) {
    let whole = sha256(data);
    let crc = crc32(data);
    let adler = adler32(data);
    for split in 0..data.len() + 1 {
        let mut sha = Sha256::new();
        sha.update(&data[..split]);
        sha.update(&data[split..]);
        assert_eq!(sha.finalize(), whole);
        let mut c = Crc32::new();
        c.update(&data[..split]);
        c.update(&data[split..]);
        assert_eq!(c.finalize(), crc);
        let mut a = Adler32::new();
        a.update(&data[..split]);
        a.update(&data[split..]);
        assert_eq!(a.finalize(), adler);
    }
}

#[test]
fn every_split_point() {
    for (message, _) in NIST {
        pieces_agree(message.as_bytes());
    }
    for (input, _, _, _) in ORACLE {
        pieces_agree(&from_hex(input));
    }
}

#[test]
fn byte_at_a_time() {
    for (input, digest, crc, adler) in ORACLE {
        let data = from_hex(input);
        let mut sha = Sha256::new();
        let mut c = Crc32::new();
        let mut a = Adler32::new();
        for index in 0..data.len() {
            sha.update(&data[index..index + 1]);
            c.update(&data[index..index + 1]);
            a.update(&[]);
            a.update(&data[index..index + 1]);
        }
        assert_eq!(to_hex(&sha.finalize()), digest);
        assert_eq!(c.finalize(), crc);
        assert_eq!(a.finalize(), adler);
    }
}

#[test]
fn hex_output() {
    assert_eq!(to_hex(&[]), "");
    assert_eq!(to_hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
}
