//! Long-term X25519 identities and the list of paired peers, stored as JSON.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const NOISE_IK: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
pub const NOISE_PAIR: &str = "Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s";

#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    #[serde(with = "hex32")]
    pub private: [u8; 32],
    #[serde(with = "hex32")]
    pub public: [u8; 32],
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Identity({})", fingerprint(&self.public))
    }
}

impl Identity {
    pub fn generate() -> Identity {
        let kp = snow::Builder::new(NOISE_IK.parse().unwrap())
            .generate_keypair()
            .expect("keypair");
        let mut private = [0u8; 32];
        let mut public = [0u8; 32];
        private.copy_from_slice(&kp.private);
        public.copy_from_slice(&kp.public);
        Identity { private, public }
    }

    /// Load from `path`, or create and save a new identity.
    pub fn load_or_create(path: &Path) -> std::io::Result<Identity> {
        if let Ok(b) = std::fs::read(path) {
            if let Ok(id) = serde_json::from_slice::<Identity>(&b) {
                return Ok(id);
            }
        }
        let id = Identity::generate();
        write_atomic(path, &serde_json::to_vec_pretty(&id).unwrap())?;
        Ok(id)
    }
}

/// A device we have paired with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Peer {
    pub name: String,
    #[serde(with = "hex32")]
    pub public: [u8; 32],
    pub paired_at: i64,
    /// Last address it was reached at (laptop side: the phone's IP).
    #[serde(default)]
    pub last_addr: String,
}

impl Peer {
    pub fn id(&self) -> String {
        fingerprint(&self.public)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Peers {
    pub peers: Vec<Peer>,
}

impl Peers {
    pub fn load(path: &Path) -> Peers {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(path, &serde_json::to_vec_pretty(self).unwrap())
    }
    pub fn find(&self, public: &[u8]) -> Option<&Peer> {
        self.peers.iter().find(|p| p.public[..] == *public)
    }
    /// Insert or replace (same key), keeping at most `max` peers (oldest dropped).
    pub fn upsert(&mut self, peer: Peer, max: usize) {
        self.peers.retain(|p| p.public != peer.public);
        self.peers.push(peer);
        while self.peers.len() > max {
            self.peers.remove(0);
        }
    }
    pub fn remove(&mut self, id: &str) -> bool {
        let n = self.peers.len();
        self.peers.retain(|p| p.id() != id);
        n != self.peers.len()
    }
}

/// Short, human-checkable fingerprint: first 8 bytes of SHA-256, hex.
pub fn fingerprint(public: &[u8]) -> String {
    let h = Sha256::digest(public);
    hex::encode(&h[..8])
}

pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

mod hex32 {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex::encode(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        let s = String::deserialize(d)?;
        let v = hex::decode(s).map_err(serde::de::Error::custom)?;
        v.try_into().map_err(|_| serde::de::Error::custom("expected 32 bytes"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(byte: u8, name: &str) -> Peer {
        Peer { name: name.into(), public: [byte; 32], paired_at: 0, last_addr: String::new() }
    }

    #[test]
    fn upsert_replaces_same_key_and_drops_oldest() {
        let mut peers = Peers::default();
        peers.upsert(peer(1, "a"), 2);
        peers.upsert(peer(2, "b"), 2);
        peers.upsert(peer(1, "a2"), 2);
        assert_eq!(peers.peers.len(), 2);
        assert_eq!(peers.find(&[1u8; 32]).unwrap().name, "a2");
        peers.upsert(peer(3, "c"), 2);
        assert_eq!(peers.peers.len(), 2);
        assert!(peers.find(&[2u8; 32]).is_none(), "oldest peer should be dropped");
    }

    #[test]
    fn remove_by_fingerprint() {
        let mut peers = Peers::default();
        let p = peer(7, "x");
        let id = p.id();
        peers.upsert(p, 4);
        assert!(!peers.remove("deadbeefdeadbeef"));
        assert!(peers.remove(&id));
        assert!(peers.peers.is_empty());
    }

    #[test]
    fn load_or_create_is_stable_and_peers_roundtrip() {
        let dir = std::env::temp_dir().join(format!("hamgam-identity-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("identity.json");
        let first = Identity::load_or_create(&path).unwrap();
        let second = Identity::load_or_create(&path).unwrap();
        assert_eq!(first.public, second.public);
        assert_eq!(first.private, second.private);

        let ppath = dir.join("peers.json");
        let mut peers = Peers::default();
        peers.upsert(peer(9, "phone"), 4);
        peers.save(&ppath).unwrap();
        assert_eq!(Peers::load(&ppath).peers, peers.peers);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fingerprint_is_16_hex_chars() {
        let f = fingerprint(&[0u8; 32]);
        assert_eq!(f.len(), 16);
        assert!(f.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
