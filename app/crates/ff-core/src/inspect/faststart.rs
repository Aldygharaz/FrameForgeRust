use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

/// Some(true) = moov before mdat, Some(false) = mdat first, None = unknown / not ISO-BMFF.
pub fn mp4_faststart(path: &Path) -> std::io::Result<Option<bool>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut pos = 0u64;
    for _ in 0..64 {
        if pos + 8 > len {
            return Ok(None);
        }
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h)?;
        let mut size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let mut header = 8u64;
        if size == 1 {
            if pos + 16 > len {
                return Ok(None);
            }
            let mut ext = [0u8; 8];
            f.read_exact(&mut ext)?;
            size = u64::from_be_bytes(ext);
            header = 16;
        } else if size == 0 {
            size = len - pos;
        }
        match &h[4..8] {
            b"moov" => return Ok(Some(true)),
            b"mdat" => return Ok(Some(false)),
            _ => {}
        }
        if size < header {
            return Ok(None);
        }
        pos = pos.saturating_add(size);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_temp_file(name: &str, data: &[u8]) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ff_faststart_{}_{}", std::process::id(), name));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.mp4");
        let mut f = File::create(&path).unwrap();
        f.write_all(data).unwrap();
        path
    }

    #[test]
    fn faststart_moov_first() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&16u32.to_be_bytes());
        buf.extend_from_slice(b"ftypmp420000");
        buf.extend_from_slice(&8u32.to_be_bytes());
        buf.extend_from_slice(b"moov");
        buf.extend_from_slice(&8u32.to_be_bytes());
        buf.extend_from_slice(b"mdat");

        let path = write_temp_file("moov_first", &buf);
        let res = mp4_faststart(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res, Some(true));
    }

    #[test]
    fn faststart_mdat_first() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&16u32.to_be_bytes());
        buf.extend_from_slice(b"ftypmp420000");
        buf.extend_from_slice(&8u32.to_be_bytes());
        buf.extend_from_slice(b"mdat");
        buf.extend_from_slice(&8u32.to_be_bytes());
        buf.extend_from_slice(b"moov");

        let path = write_temp_file("mdat_first", &buf);
        let res = mp4_faststart(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res, Some(false));
    }

    #[test]
    fn faststart_64bit_size() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&1u32.to_be_bytes());
        buf.extend_from_slice(b"ftyp");
        buf.extend_from_slice(&24u64.to_be_bytes());
        buf.extend_from_slice(b"01234567");
        buf.extend_from_slice(&8u32.to_be_bytes());
        buf.extend_from_slice(b"moov");

        let path = write_temp_file("64bit", &buf);
        let res = mp4_faststart(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res, Some(true));
    }

    #[test]
    fn faststart_truncated() {
        let buf = vec![0u8; 4];
        let path = write_temp_file("truncated", &buf);
        let res = mp4_faststart(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res, None);
    }

    #[test]
    fn faststart_not_mp4() {
        let buf = b"RIFF\x24\x00\x00\x00AVI LIST";
        let path = write_temp_file("not_mp4", buf);
        let res = mp4_faststart(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res, None);
    }
}
