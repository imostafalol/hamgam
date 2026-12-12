//! Pairing with a 6-digit code shown on the phone.
//!
//! 1. Laptop sends the pair preface and its SPAKE2 message (password = code).
//! 2. Phone answers `0x00` (not in pairing mode) or `0x01` + its SPAKE2 message.
//! 3. Both derive a 32-byte secret K. A passive sniffer cannot test code
//!    guesses offline; an active attacker gets exactly one online guess,
//!    after which the phone discards the code.
//! 4. They run `Noise_XXpsk3` with psk = K, exchanging static keys and names.
//!    Only a peer that knew the code can complete it.
//! 5. Phone confirms with an encrypted `"ok"`; both store each other's key.

use crate::frame::{read_frame, write_frame};
use crate::identity::{Identity, NOISE_PAIR};
use crate::secure::{hs_read as handshake_read, hs_write as handshake_write, HANDSHAKE_TIMEOUT};
use crate::{Error, Result};
use spake2::{Ed25519Group, Identity as SpakeId, Password, Spake2};
use std::io::Write;
use std::net::TcpStream;

const SPAKE_ID: &[u8] = b"hamgam-pair-v1";
const PROLOGUE: &[u8] = b"hamgam/pair/1";

/// What each side learns about the other.
#[derive(Debug, Clone)]
pub struct Paired {
    pub public: [u8; 32],
    pub name: String,
}

/// A random 6-digit code.
pub fn new_code() -> String {
    use rand::Rng;
    format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32))
}

/// Normalize user input: Persian/Arabic digits to ASCII, drop spaces.
pub fn normalize_code(input: &str) -> String {
    input
        .chars()
        .filter_map(|c| match c {
            '0'..='9' => Some(c),
            '۰'..='۹' => char::from_digit(c as u32 - '۰' as u32, 10),
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10),
            _ => None,
        })
        .collect()
}

fn spake_key(state: Spake2<Ed25519Group>, theirs: &[u8]) -> Result<[u8; 32]> {
    let k = state.finish(theirs).map_err(|_| Error::PairingFailed)?;
    k.get(..32)
        .and_then(|s| s.try_into().ok())
        .ok_or(Error::PairingFailed)
}

/// Laptop side.
pub fn pair_initiator(mut stream: TcpStream, me: &Identity, my_name: &str, code: &str) -> Result<Paired> {
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let code = normalize_code(code);
    let (state, msg) = Spake2::<Ed25519Group>::start_symmetric(
        &Password::new(code.as_bytes()),
        &SpakeId::new(SPAKE_ID),
    );
    stream.write_all(crate::PREFACE_PAIR)?;
    write_frame(&mut stream, &msg)?;
    let reply = read_frame(&mut stream)?;
    match reply.first() {
        Some(1) => {}
        Some(0) => return Err(Error::Protocol("phone is not in pairing mode")),
        _ => return Err(Error::Protocol("bad pairing reply")),
    }
    let k = spake_key(state, &reply[1..])?;
    let mut hs = snow::Builder::new(NOISE_PAIR.parse().unwrap())
        .prologue(PROLOGUE)
        .local_private_key(&me.private)
        .psk(3, &k)
        .build_initiator()?;
    handshake_write(&mut hs, &mut stream, &[])?;
    let phone_name = handshake_read(&mut hs, &mut stream)?;
    handshake_write(&mut hs, &mut stream, my_name.as_bytes())?;
    let public: [u8; 32] = hs
        .get_remote_static()
        .ok_or(Error::PairingFailed)?
        .try_into()
        .map_err(|_| Error::PairingFailed)?;
    let (mut r, _w) = crate::secure::split(hs, stream).map_err(|_| Error::PairingFailed)?;
    match r.recv_bytes() {
        Ok(b) if b == b"ok" => {}
        _ => return Err(Error::PairingFailed),
    }
    Ok(Paired { public, name: String::from_utf8_lossy(&phone_name).into_owned() })
}

/// Phone side, after the pair preface was read. `code` is `None` when the
/// phone is not in pairing mode.
pub fn pair_responder(mut stream: TcpStream, me: &Identity, my_name: &str, code: Option<&str>) -> Result<Paired> {
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let theirs = read_frame(&mut stream)?;
    let Some(code) = code else {
        let _ = write_frame(&mut stream, &[0]);
        return Err(Error::Protocol("not in pairing mode"));
    };
    let (state, msg) = Spake2::<Ed25519Group>::start_symmetric(
        &Password::new(code.as_bytes()),
        &SpakeId::new(SPAKE_ID),
    );
    let mut reply = vec![1u8];
    reply.extend_from_slice(&msg);
    write_frame(&mut stream, &reply)?;
    let k = spake_key(state, &theirs)?;
    let mut hs = snow::Builder::new(NOISE_PAIR.parse().unwrap())
        .prologue(PROLOGUE)
        .local_private_key(&me.private)
        .psk(3, &k)
        .build_responder()?;
    handshake_read(&mut hs, &mut stream)?;
    handshake_write(&mut hs, &mut stream, my_name.as_bytes())?;
    let laptop_name = handshake_read(&mut hs, &mut stream).map_err(|_| Error::PairingFailed)?;
    let public: [u8; 32] = hs
        .get_remote_static()
        .ok_or(Error::PairingFailed)?
        .try_into()
        .map_err(|_| Error::PairingFailed)?;
    let (_r, mut w) = crate::secure::split(hs, stream)?;
    w.send_bytes(b"ok")?;
    Ok(Paired { public, name: String::from_utf8_lossy(&laptop_name).into_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn run(phone_code: Option<&'static str>, typed: &'static str) -> (Result<Paired>, Result<Paired>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let phone = Identity::generate();
        let laptop = Identity::generate();
        let phone_c = phone.clone();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut pre = [0u8; 5];
            std::io::Read::read_exact(&mut s, &mut pre).unwrap();
            assert_eq!(&pre, crate::PREFACE_PAIR);
            pair_responder(s, &phone_c, "گوشی", phone_code)
        });
        let s = TcpStream::connect(addr).unwrap();
        let a = pair_initiator(s, &laptop, "لپ‌تاپ", typed);
        let b = t.join().unwrap();
        if let (Ok(a), Ok(b)) = (&a, &b) {
            assert_eq!(a.public, phone.public);
            assert_eq!(b.public, laptop.public);
            assert_eq!(a.name, "گوشی");
            assert_eq!(b.name, "لپ‌تاپ");
        }
        (a, b)
    }

    #[test]
    fn good_code_pairs() {
        let (a, b) = run(Some("123456"), "۱۲۳ ۴۵۶");
        assert!(a.is_ok(), "{a:?}");
        assert!(b.is_ok(), "{b:?}");
    }

    #[test]
    fn wrong_code_fails_both() {
        let (a, b) = run(Some("123456"), "654321");
        assert!(a.is_err());
        assert!(b.is_err());
    }

    #[test]
    fn not_pairing_mode() {
        let (a, b) = run(None, "123456");
        assert!(a.is_err());
        assert!(b.is_err());
    }
}
