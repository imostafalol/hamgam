//! Encrypted message channel over TCP using Noise.
//!
//! After the handshake the channel splits into a [`SecureReader`] and a
//! [`SecureWriter`] that can live on different threads (stateless transport
//! with one nonce counter per direction).
//!
//! Each frame carries one Noise message whose plaintext is
//! `[flag][chunk]`, flag 0 = last chunk, 1 = more follow. Messages larger than
//! one Noise message (icons, SMS sync) are split transparently.

use crate::frame::{read_frame, write_frame, MAX_FRAME};
use crate::identity::{Identity, NOISE_IK};
use crate::msg::Msg;
use crate::{Error, Result};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

const TAG: usize = 16;
const CHUNK: usize = MAX_FRAME - TAG - 1;
/// Largest reassembled message accepted.
pub const MAX_MESSAGE: usize = 8 * 1024 * 1024;
const PROLOGUE: &[u8] = b"hamgam/1";
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct SecureWriter {
    state: Arc<snow::StatelessTransportState>,
    nonce: u64,
    stream: TcpStream,
    buf: Vec<u8>,
}

pub struct SecureReader {
    state: Arc<snow::StatelessTransportState>,
    nonce: u64,
    stream: TcpStream,
    buf: Vec<u8>,
}

impl SecureWriter {
    pub fn send_bytes(&mut self, data: &[u8]) -> Result<()> {
        if data.len() > MAX_MESSAGE {
            return Err(Error::Protocol("message too large"));
        }
        let mut chunks = data.chunks(CHUNK).peekable();
        if data.is_empty() {
            return self.send_chunk(&[], false);
        }
        while let Some(c) = chunks.next() {
            let more = chunks.peek().is_some();
            self.send_chunk(c, more)?;
        }
        Ok(())
    }

    fn send_chunk(&mut self, c: &[u8], more: bool) -> Result<()> {
        let mut plain = Vec::with_capacity(c.len() + 1);
        plain.push(more as u8);
        plain.extend_from_slice(c);
        self.buf.resize(plain.len() + TAG, 0);
        let n = self.state.write_message(self.nonce, &plain, &mut self.buf)?;
        self.nonce += 1;
        write_frame(&mut self.stream, &self.buf[..n])?;
        Ok(())
    }

    pub fn send(&mut self, m: &Msg) -> Result<()> {
        self.send_bytes(&m.to_bytes())
    }

    /// Close both directions of the underlying socket (unblocks the reader).
    pub fn shutdown(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

impl SecureReader {
    pub fn recv_bytes(&mut self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        loop {
            let frame = read_frame(&mut self.stream)?;
            if frame.len() < TAG + 1 {
                return Err(Error::Protocol("short frame"));
            }
            self.buf.resize(frame.len(), 0);
            let n = self.state.read_message(self.nonce, &frame, &mut self.buf)?;
            self.nonce += 1;
            if n == 0 {
                return Err(Error::Protocol("empty chunk"));
            }
            let more = self.buf[0] != 0;
            out.extend_from_slice(&self.buf[1..n]);
            if out.len() > MAX_MESSAGE {
                return Err(Error::Protocol("message too large"));
            }
            if !more {
                return Ok(out);
            }
        }
    }

    pub fn recv(&mut self) -> Result<Msg> {
        Msg::from_bytes(&self.recv_bytes()?)
    }

    pub fn set_timeout(&self, t: Option<Duration>) {
        let _ = self.stream.set_read_timeout(t);
    }
}

pub(crate) fn split(
    hs: snow::HandshakeState,
    stream: TcpStream,
) -> Result<(SecureReader, SecureWriter)> {
    let state = Arc::new(hs.into_stateless_transport_mode()?);
    let wstream = stream.try_clone()?;
    Ok((
        SecureReader { state: state.clone(), nonce: 0, stream, buf: Vec::new() },
        SecureWriter { state, nonce: 0, stream: wstream, buf: Vec::new() },
    ))
}

pub(crate) fn hs_write(hs: &mut snow::HandshakeState, stream: &mut TcpStream, payload: &[u8]) -> Result<()> {
    let mut buf = vec![0u8; MAX_FRAME];
    let n = hs.write_message(payload, &mut buf)?;
    write_frame(stream, &buf[..n])?;
    Ok(())
}

pub(crate) fn hs_read(hs: &mut snow::HandshakeState, stream: &mut TcpStream) -> Result<Vec<u8>> {
    let frame = read_frame(stream)?;
    let mut buf = vec![0u8; MAX_FRAME];
    let n = hs.read_message(&frame, &mut buf)?;
    buf.truncate(n);
    Ok(buf)
}


/// Laptop side: open an encrypted session to a paired phone whose static
/// public key we know. Writes the session preface itself.
pub fn connect_session(
    mut stream: TcpStream,
    me: &Identity,
    phone_public: &[u8; 32],
) -> Result<(SecureReader, SecureWriter)> {
    use std::io::Write;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.write_all(crate::PREFACE_SESSION)?;
    let mut hs = snow::Builder::new(NOISE_IK.parse().unwrap())
        .prologue(PROLOGUE)
        .local_private_key(&me.private)
        .remote_public_key(phone_public)
        .build_initiator()?;
    hs_write(&mut hs, &mut stream, &[])?;
    hs_read(&mut hs, &mut stream)?;
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    split(hs, stream)
}

/// Phone side: answer a session after the preface was consumed. `allowed`
/// decides whether the initiator's static key is a paired peer.
pub fn accept_session(
    mut stream: TcpStream,
    me: &Identity,
    allowed: impl Fn(&[u8; 32]) -> bool,
) -> Result<(SecureReader, SecureWriter, [u8; 32])> {
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let mut hs = snow::Builder::new(NOISE_IK.parse().unwrap())
        .prologue(PROLOGUE)
        .local_private_key(&me.private)
        .build_responder()?;
    hs_read(&mut hs, &mut stream)?;
    let remote: [u8; 32] = hs
        .get_remote_static()
        .ok_or(Error::Protocol("no remote static"))?
        .try_into()
        .map_err(|_| Error::Protocol("bad static"))?;
    if !allowed(&remote) {
        return Err(Error::UnknownPeer);
    }
    hs_write(&mut hs, &mut stream, &[])?;
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let (r, w) = split(hs, stream)?;
    Ok((r, w, remote))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    type Accepted = Result<(SecureReader, SecureWriter, [u8; 32])>;

    /// Start a phone-side listener that consumes the preface and answers one
    /// session; `allowed` decides whether the laptop's key is accepted.
    fn phone(
        phone_id: &Identity,
        allowed: [u8; 32],
        accept: bool,
    ) -> (std::net::SocketAddr, JoinHandle<Accepted>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let me = phone_id.clone();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut pre = [0u8; 5];
            s.read_exact(&mut pre).unwrap();
            assert_eq!(&pre, crate::PREFACE_SESSION);
            accept_session(s, &me, |k| accept && *k == allowed)
        });
        (addr, t)
    }

    #[test]
    fn session_roundtrip_and_remote_identity() {
        let phone_id = Identity::generate();
        let laptop = Identity::generate();
        let (addr, t) = phone(&phone_id, laptop.public, true);
        let s = TcpStream::connect(addr).unwrap();
        let (_r, mut w) = connect_session(s, &laptop, &phone_id.public).unwrap();
        let (mut pr, _pw, remote) = t.join().unwrap().unwrap();
        assert_eq!(remote, laptop.public);

        w.send(&Msg::Ping { id: 7 }).unwrap();
        assert!(matches!(pr.recv().unwrap(), Msg::Ping { id: 7 }));
    }

    #[test]
    fn large_and_empty_messages_are_chunked_transparently() {
        let phone_id = Identity::generate();
        let laptop = Identity::generate();
        let (addr, t) = phone(&phone_id, laptop.public, true);
        let s = TcpStream::connect(addr).unwrap();
        let (_r, mut w) = connect_session(s, &laptop, &phone_id.public).unwrap();
        let (mut pr, _pw, _) = t.join().unwrap().unwrap();

        // Spans several Noise messages, and is not a multiple of the chunk size.
        let big: Vec<u8> = (0..CHUNK * 3 + 10).map(|i| (i % 251) as u8).collect();
        let reader = std::thread::spawn(move || {
            let first = pr.recv_bytes().unwrap();
            let second = pr.recv_bytes().unwrap();
            (first, second)
        });
        w.send_bytes(&big).unwrap();
        w.send_bytes(&[]).unwrap();
        let (first, second) = reader.join().unwrap();
        assert_eq!(first, big);
        assert!(second.is_empty());
    }

    #[test]
    fn oversized_message_is_rejected_before_sending() {
        let phone_id = Identity::generate();
        let laptop = Identity::generate();
        let (addr, t) = phone(&phone_id, laptop.public, true);
        let s = TcpStream::connect(addr).unwrap();
        let (_r, mut w) = connect_session(s, &laptop, &phone_id.public).unwrap();
        let _ = t.join().unwrap().unwrap();

        let too_big = vec![0u8; MAX_MESSAGE + 1];
        assert!(matches!(w.send_bytes(&too_big), Err(Error::Protocol(_))));
    }

    #[test]
    fn unpaired_laptop_is_refused() {
        let phone_id = Identity::generate();
        let laptop = Identity::generate();
        let (addr, t) = phone(&phone_id, laptop.public, false);
        let s = TcpStream::connect(addr).unwrap();
        // The phone drops the connection without answering the handshake.
        assert!(connect_session(s, &laptop, &phone_id.public).is_err());
        assert!(matches!(t.join().unwrap(), Err(Error::UnknownPeer)));
    }
}
