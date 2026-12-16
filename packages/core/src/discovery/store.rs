use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::VerifiedPeer;

/// Canonical verified-peer store owned by `localsound_core`.
///
/// Peers are promoted into this store **only** after verifying that the uppercase SHA-256 of their
/// TLS certificate DER matches their claimed payload `fingerprint`.
#[derive(Debug, Clone, Default)]
pub struct PeerStore {
    inner: Arc<RwLock<HashMap<String, VerifiedPeer>>>,
}

impl PeerStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a verified peer, deduplicating by uppercase `fingerprint` and preserving
    /// existing `is_favorite` status.
    pub fn upsert_verified(&self, mut peer: VerifiedPeer) {
        let key = peer.fingerprint.to_ascii_uppercase();
        peer.fingerprint = key.clone();
        if let Ok(mut map) = self.inner.write() {
            if let Some(existing) = map.get(&key) {
                peer.is_favorite = peer.is_favorite || existing.is_favorite;
            }
            map.insert(key, peer);
        }
    }

    /// Updates the favorite status for an existing peer. Returns `true` if the peer existed.
    pub fn set_favorite(&self, fingerprint: &str, favorite: bool) -> bool {
        let key = fingerprint.to_ascii_uppercase();
        if let Ok(mut map) = self.inner.write()
            && let Some(peer) = map.get_mut(&key)
        {
            peer.is_favorite = favorite;
            return true;
        }
        false
    }

    /// Retrieves a verified peer by fingerprint (case-insensitive).
    pub fn get(&self, fingerprint: &str) -> Option<VerifiedPeer> {
        let key = fingerprint.to_ascii_uppercase();
        self.inner.read().ok().and_then(|map| map.get(&key).cloned())
    }

    /// Returns a snapshot of all currently known verified peers.
    pub fn list(&self) -> Vec<VerifiedPeer> {
        self.inner
            .read()
            .map(|map| map.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Removes non-favorite peers older than `ttl_ms`.
    pub fn prune_expired(&self, now_epoch_ms: u64, ttl_ms: u64) {
        if let Ok(mut map) = self.inner.write() {
            map.retain(|_, peer| peer.is_favorite || now_epoch_ms.saturating_sub(peer.last_seen_epoch_ms) <= ttl_ms);
        }
    }

    /// Current Unix epoch timestamp in milliseconds.
    pub fn now_epoch_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}
