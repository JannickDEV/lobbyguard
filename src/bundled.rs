//! WinDivert 2.2.2 (x64) is compiled into the exe so lobbyguard is a single
//! download. Windows can only load a driver from a file, so on start the two
//! files are written to a `windivert` folder next to the exe (only when they
//! are missing or differ from the embedded copy) and loaded from there.
//!
//! WinDivert is (c) basil00, dual-licensed LGPLv3 / GPLv2:
//! https://github.com/basil00/WinDivert. To use a different build, put your
//! own WinDivert.dll + WinDivert64.sys next to lobbyguard.exe; those win.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const DLL: &str = "WinDivert.dll";
pub const SYS: &str = "WinDivert64.sys";
pub const SUBDIR: &str = "windivert";

static EMBEDDED: [(&str, &[u8]); 2] = [
    (DLL, include_bytes!("../vendor/windivert/WinDivert.dll")),
    (SYS, include_bytes!("../vendor/windivert/WinDivert64.sys")),
];

/// Returns the folder WinDivert should be loaded from.
pub fn prepare(exe_dir: &Path) -> io::Result<PathBuf> {
    if exe_dir.join(DLL).exists() && exe_dir.join(SYS).exists() {
        return Ok(exe_dir.to_path_buf());
    }
    let dir = exe_dir.join(SUBDIR);
    write_if_changed(&dir, &EMBEDDED)?;
    Ok(dir)
}

/// Writes each file unless an identical copy already exists. Files are
/// written to a temporary name first, so a half-written driver is never left
/// behind. Returns how many files were (re)written.
fn write_if_changed(dir: &Path, files: &[(&str, &[u8])]) -> io::Result<usize> {
    fs::create_dir_all(dir)?;
    let mut written = 0;
    for (name, bytes) in files {
        let path = dir.join(name);
        if fs::read(&path).is_ok_and(|existing| existing == *bytes) {
            continue;
        }
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            io::Error::new(
                e.kind(),
                format!(
                    "could not replace {} ({e}). If WinDivert is currently loaded from there, \
                     reboot or run `sc stop WinDivert` as admin, then try again",
                    path.display()
                ),
            )
        })?;
        written += 1;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha256_hex(bytes: &[u8]) -> String {
        // Tiny SHA-256 so the test needs no extra crate.
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let mut msg = bytes.to_vec();
        let bit_len = (bytes.len() as u64) * 8;
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in msg.chunks(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let mut v = h;
            for i in 0..64 {
                let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
                let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
                let t1 = v[7]
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
                let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
                let t2 = s0.wrapping_add(maj);
                v = [
                    t1.wrapping_add(t2),
                    v[0],
                    v[1],
                    v[2],
                    v[3].wrapping_add(t1),
                    v[4],
                    v[5],
                    v[6],
                ];
            }
            for (a, b) in h.iter_mut().zip(v) {
                *a = a.wrapping_add(b);
            }
        }
        h.iter().map(|x| format!("{x:08X}")).collect()
    }

    #[test]
    fn sha256_known_answer() {
        assert_eq!(
            sha256_hex(b"abc"),
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
    }

    /// The vendored files must be the ones from the official
    /// WinDivert-2.2.2-A.zip (uploaded by basil00, 2022-09-21).
    #[test]
    fn embedded_files_are_official_2_2_2() {
        assert_eq!(
            sha256_hex(EMBEDDED[0].1),
            "C1E060EE19444A259B2162F8AF0F3FE8C4428A1C6F694DCE20DE194AC8D7D9A2"
        );
        assert_eq!(
            sha256_hex(EMBEDDED[1].1),
            "8DA085332782708D8767BCACE5327A6EC7283C17CFB85E40B03CD2323A90DDC2"
        );
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lobbyguard-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    // Dummy bytes rather than the real driver, so antivirus never sees
    // WinDivert being written to %TEMP% by the tests.
    #[test]
    fn writes_only_when_needed_and_repairs() {
        let dir = temp_dir("extract");
        let files: [(&str, &[u8]); 2] = [("a.bin", b"first"), ("b.bin", b"second")];
        assert_eq!(write_if_changed(&dir, &files).unwrap(), 2);
        assert_eq!(write_if_changed(&dir, &files).unwrap(), 0);
        fs::write(dir.join("b.bin"), b"tampered").unwrap();
        assert_eq!(write_if_changed(&dir, &files).unwrap(), 1);
        assert_eq!(fs::read(dir.join("b.bin")).unwrap(), b"second");
        assert!(!dir.join("b.bin.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_supplied_files_win() {
        let dir = temp_dir("override");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(DLL), b"x").unwrap();
        fs::write(dir.join(SYS), b"y").unwrap();
        assert_eq!(prepare(&dir).unwrap(), dir);
        assert!(!dir.join(SUBDIR).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
