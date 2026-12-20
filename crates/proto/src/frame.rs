//! Length-prefixed frames: `u32` big-endian length, then the bytes.

use std::io::{Read, Write};

/// Largest single frame accepted (one Noise message is at most 65535 bytes).
pub const MAX_FRAME: usize = 65535;

pub fn write_frame<W: Write>(w: &mut W, data: &[u8]) -> std::io::Result<()> {
    if data.len() > MAX_FRAME {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "frame too large"));
    }
    let mut buf = Vec::with_capacity(4 + data.len());
    buf.extend_from_slice(&(data.len() as u32).to_be_bytes());
    buf.extend_from_slice(data);
    w.write_all(&buf)?;
    w.flush()
}

pub fn read_frame<R: Read>(r: &mut R) -> std::io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut v = Vec::new();
        write_frame(&mut v, b"hello").unwrap();
        write_frame(&mut v, b"").unwrap();
        let mut c = std::io::Cursor::new(v);
        assert_eq!(read_frame(&mut c).unwrap(), b"hello");
        assert_eq!(read_frame(&mut c).unwrap(), b"");
    }

    #[test]
    fn oversized_frame_is_not_written() {
        let mut v = Vec::new();
        let e = write_frame(&mut v, &vec![0u8; MAX_FRAME + 1]).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput);
        assert!(v.is_empty());
        // دقیقاً به اندازهٔ سقف مجاز است.
        write_frame(&mut v, &vec![0u8; MAX_FRAME]).unwrap();
        assert_eq!(v.len(), 4 + MAX_FRAME);
    }

    #[test]
    fn oversized_declared_length_is_rejected() {
        let mut c = std::io::Cursor::new(((MAX_FRAME + 1) as u32).to_be_bytes().to_vec());
        let e = read_frame(&mut c).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn truncated_frame_is_an_error() {
        let mut v = Vec::new();
        write_frame(&mut v, b"hello").unwrap();
        v.truncate(v.len() - 1);
        let e = read_frame(&mut std::io::Cursor::new(v)).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::UnexpectedEof);
    }
}
