//! Signed, uncompressed public packets for BitChat Android v2.2.0.
//! Only the public announcement and text formats participate in this profile.

use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use sha2::{Digest, Sha256};

const ANNOUNCE: u8 = 1;
const TEXT: u8 = 2;
const HAS_RECIPIENT: u8 = 1;
const HAS_SIGNATURE: u8 = 2;
const BROADCAST: [u8; 8] = [0xff; 8];
const MAX_PAYLOAD: usize = 4_096;
// Older transceivers can re-compress packets when reconstructing the signature preimage.
const UNCOMPRESSED_TEXT_LIMIT: usize = 99;
const MAX_FRAME: usize = 16 + 8 + 8 + MAX_PAYLOAD + 64 + 255;
const MAX_CLOCK_SKEW_MS: u64 = 10 * 60 * 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicPeer {
    pub nickname: String,
    noise_key: [u8; 32],
    signing_key: [u8; 32],
}

impl PublicPeer {
    pub fn id(&self) -> [u8; 8] {
        peer_id(&self.noise_key)
    }
}

fn peer_id(noise_key: &[u8; 32]) -> [u8; 8] {
    let digest: [u8; 32] = Sha256::digest(noise_key).into();
    digest.first_chunk().copied().unwrap_or_default()
}

struct Packet<'a> {
    version: u8,
    kind: u8,
    timestamp: u64,
    sender: [u8; 8],
    recipient: Option<[u8; 8]>,
    payload: &'a [u8],
}

fn take<'a, const N: usize>(input: &mut &'a [u8]) -> Option<&'a [u8; N]> {
    let (chunk, rest) = input.split_first_chunk()?;
    *input = rest;
    Some(chunk)
}

fn pad(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(size) = [256, 512, 1024, 2048]
        .into_iter()
        .find(|size| *size >= bytes.len() + 16)
    {
        if let Ok(count) = u8::try_from(size - bytes.len()) {
            bytes.resize(size, count);
        }
    }
    bytes
}

impl<'a> Packet<'a> {
    fn decode(mut input: &'a [u8], now_ms: u64) -> Option<(Self, &'a [u8; 64])> {
        if input.len() > MAX_FRAME {
            return None;
        }
        let &[version, kind, _ttl] = take(&mut input)?;
        if !matches!(kind, ANNOUNCE | TEXT) {
            return None;
        }
        let timestamp = u64::from_be_bytes(*take(&mut input)?);
        if timestamp.abs_diff(now_ms) > MAX_CLOCK_SKEW_MS {
            return None;
        }
        let &[flags] = take(&mut input)?;
        if flags & HAS_SIGNATURE == 0 || flags & !(HAS_RECIPIENT | HAS_SIGNATURE) != 0 {
            return None;
        }
        let len = match version {
            1 => usize::from(u16::from_be_bytes(*take(&mut input)?)),
            2 => usize::try_from(u32::from_be_bytes(*take(&mut input)?)).ok()?,
            _ => return None,
        };
        if len == 0 || len > MAX_PAYLOAD {
            return None;
        }
        let sender = *take(&mut input)?;
        let recipient = if flags & HAS_RECIPIENT != 0 {
            let recipient = *take(&mut input)?;
            if recipient != BROADCAST {
                return None;
            }
            Some(recipient)
        } else {
            None
        };
        let (payload, mut remainder) = input.split_at_checked(len)?;
        let signature = take(&mut remainder)?;
        if !remainder.is_empty() {
            let count = u8::try_from(remainder.len()).ok()?;
            if !remainder.iter().all(|byte| *byte == count) {
                return None;
            }
        }
        Some((
            Self {
                version,
                kind,
                timestamp,
                sender,
                recipient,
                payload,
            },
            signature,
        ))
    }

    fn encode(&self, ttl: u8, signature: Option<&[u8]>) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(16 + 16 + self.payload.len() + 64);
        bytes.extend([self.version, self.kind, ttl]);
        bytes.extend(self.timestamp.to_be_bytes());
        let flags = (u8::from(self.recipient.is_some()) * HAS_RECIPIENT)
            | (u8::from(signature.is_some()) * HAS_SIGNATURE);
        bytes.push(flags);
        let len = u16::try_from(self.payload.len()).unwrap_or_default();
        if self.version == 1 {
            bytes.extend(len.to_be_bytes());
        } else {
            bytes.extend(u32::from(len).to_be_bytes());
        }
        bytes.extend(self.sender);
        if let Some(recipient) = self.recipient {
            bytes.extend(recipient);
        }
        bytes.extend(self.payload);
        if let Some(signature) = signature {
            bytes.extend(signature);
        }
        pad(bytes)
    }

    fn verify(&self, key: &[u8; 32], signature: &[u8; 64]) -> Option<()> {
        UnparsedPublicKey::new(&ED25519, key)
            .verify(&self.encode(0, None), signature)
            .ok()
    }
}

/// Verifies what a peer announced. This authenticates the packet, not the person's nickname.
/// The host must keep established peer keys pinned and handle a key change explicitly.
pub fn verify_announcement(bytes: &[u8], now_ms: u64) -> Option<PublicPeer> {
    let (packet, signature) = Packet::decode(bytes, now_ms)?;
    if packet.kind != ANNOUNCE {
        return None;
    }
    let mut rest = packet.payload;
    let (mut nickname, mut noise_key, mut signing_key) = (None, None, None);
    while !rest.is_empty() {
        let &[tag, len] = take(&mut rest)?;
        let (value, remaining) = rest.split_at_checked(usize::from(len))?;
        rest = remaining;
        match tag {
            1 if nickname.is_none() => nickname = Some(std::str::from_utf8(value).ok()?),
            2 if noise_key.is_none() => noise_key = Some(value.try_into().ok()?),
            3 if signing_key.is_none() => signing_key = Some(value.try_into().ok()?),
            1..=3 => return None,
            _ => {}
        }
    }
    let peer = PublicPeer {
        nickname: nickname?.to_owned(),
        noise_key: noise_key?,
        signing_key: signing_key?,
    };
    if peer.id() != packet.sender {
        return None;
    }
    packet.verify(&peer.signing_key, signature)?;
    Some(peer)
}

/// Only a known, previously verified peer may produce a text result.
pub fn verify_public_text<'a>(bytes: &'a [u8], peer: &PublicPeer, now_ms: u64) -> Option<&'a str> {
    let (packet, signature) = Packet::decode(bytes, now_ms)?;
    if packet.kind != TEXT || packet.sender != peer.id() {
        return None;
    }
    packet.verify(&peer.signing_key, signature)?;
    std::str::from_utf8(packet.payload).ok()
}

/// Builds a v1 signed public text frame with a dedicated external signing key.
pub fn encode_public_text(
    text: &str,
    noise_key: &[u8; 32],
    signer: &Ed25519KeyPair,
    now_ms: u64,
) -> Option<Vec<u8>> {
    if text.len() > UNCOMPRESSED_TEXT_LIMIT {
        return None;
    }
    encode_local(TEXT, text.as_bytes(), noise_key, signer, now_ms)
}

pub fn encode_announcement(
    nickname: &str,
    noise_key: &[u8; 32],
    signer: &Ed25519KeyPair,
    now_ms: u64,
) -> Option<Vec<u8>> {
    let len = u8::try_from(nickname.len()).ok()?;
    let mut payload = vec![1, len];
    payload.extend(nickname.as_bytes());
    payload.extend([2, 32]);
    payload.extend(noise_key);
    payload.extend([3, 32]);
    payload.extend(signer.public_key().as_ref());
    encode_local(ANNOUNCE, &payload, noise_key, signer, now_ms)
}

fn encode_local(
    kind: u8,
    payload: &[u8],
    noise_key: &[u8; 32],
    signer: &Ed25519KeyPair,
    timestamp: u64,
) -> Option<Vec<u8>> {
    if payload.is_empty() || payload.len() > MAX_PAYLOAD {
        return None;
    }
    let packet = Packet {
        version: 1,
        kind,
        timestamp,
        sender: peer_id(noise_key),
        recipient: None,
        payload,
    };
    let signature = signer.sign(&packet.encode(0, None));
    Some(packet.encode(7, Some(signature.as_ref())))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const NOW: u64 = 1_700_000_000_000;
    const NOISE: [u8; 32] = [0x23; 32];

    fn signer() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[0x42; 32]).unwrap()
    }

    #[test]
    fn signed_public_frames_require_a_current_announcement_and_known_key() {
        let signer = signer();
        let wire = encode_announcement("Alice", &NOISE, &signer, NOW).unwrap();
        let peer = verify_announcement(&wire, NOW).unwrap();
        assert_eq!(peer.nickname, "Alice");
        let mut text = encode_public_text("Hello", &NOISE, &signer, NOW).unwrap();
        assert_eq!(verify_public_text(&text, &peer, NOW), Some("Hello"));
        let wrong = Ed25519KeyPair::from_seed_unchecked(&[0x41; 32]).unwrap();
        let from_other_key = encode_public_text("Hello", &NOISE, &wrong, NOW).unwrap();
        assert!(verify_public_text(&from_other_key, &peer, NOW).is_none());
        assert!(verify_public_text(&text, &peer, NOW + MAX_CLOCK_SKEW_MS + 1).is_none());
        // BitChat relays can change TTL without changing the signed payload.
        text[2] = 3;
        assert_eq!(verify_public_text(&text, &peer, NOW), Some("Hello"));
        text[22] ^= 1;
        assert!(verify_public_text(&text, &peer, NOW).is_none());
    }

    #[test]
    fn v2_public_wire_handles_both_broadcast_forms_and_refuses_unsupported_frames() {
        let signer = signer();
        let peer = verify_announcement(
            &encode_announcement("Alice", &NOISE, &signer, NOW).unwrap(),
            NOW,
        )
        .unwrap();
        let mut packet = Packet {
            version: 2,
            kind: TEXT,
            timestamp: NOW,
            sender: peer.id(),
            recipient: Some(BROADCAST),
            payload: b"hello",
        };
        let preimage = packet.encode(0, None);
        // Android v2.2.0 BinaryProtocol: version/type, TTL zero, big-endian timestamp, flags and length.
        assert_eq!(&preimage[..3], &[2, 2, 0]);
        assert_eq!(&preimage[3..11], &NOW.to_be_bytes());
        assert_eq!(&preimage[11..16], &[1, 0, 0, 0, 5]);
        assert_eq!(&preimage[24..37], b"\xff\xff\xff\xff\xff\xff\xff\xffhello");
        assert_eq!(preimage.len(), 256);
        let sig = signer.sign(&preimage);
        let mut wire = packet.encode(7, Some(sig.as_ref()));
        assert_eq!(verify_public_text(&wire, &peer, NOW), Some("hello"));
        assert_eq!(verify_public_text(&wire[..101], &peer, NOW), Some("hello"));
        wire[255] ^= 1;
        assert!(verify_public_text(&wire, &peer, NOW).is_none());
        wire.truncate(101);
        wire[11] |= 4;
        assert!(verify_public_text(&wire, &peer, NOW).is_none());
        packet.recipient = Some([1; 8]);
        let sig = signer.sign(&packet.encode(0, None));
        assert!(verify_public_text(&packet.encode(7, Some(sig.as_ref())), &peer, NOW).is_none());
        assert!(encode_public_text(&"a".repeat(100), &NOISE, &signer, NOW).is_none());
    }
}
