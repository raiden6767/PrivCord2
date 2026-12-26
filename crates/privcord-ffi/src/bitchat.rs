//! Packet interface for an explicitly enabled BitChat public session.

use super::{FfiError, SystemClock};
use privcord_crypto::bitchat::{
    BlePublicStream, PublicSender, MAX_BLE_CHUNK_BYTES, MAX_PUBLIC_PACKET_BYTES,
};
use privcord_domain::interoperability::{Content, Destination, Encryption, Protocol};
use privcord_engine::interoperability::{
    bitchat::{BitChatAdapter, PublicTransport, PUBLIC_ROOM},
    AdapterError, ProtocolManager,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};
use zeroize::Zeroizing;

const MAX_PACKETS: usize = 64;
const MAX_BLE_LINKS: usize = 8;
/// Supplies an identity from the host's separate BitChat key store.
#[uniffi::export(with_foreign)]
pub trait BitChatKeyCallbacks: Send + Sync {
    /// Returns 64 bytes: the 32-byte X25519 private key followed by the 32-byte Ed25519 seed.
    fn load_bitchat_identity(&self) -> Option<Vec<u8>>;
}

#[derive(Debug, uniffi::Record)]
pub struct BitChatPublicMessage {
    pub id: String,
    pub sender: String,
    pub text: String,
    pub sent_at_ms: u64,
}

#[derive(Default)]
struct Packets {
    enabled: bool,
    inbound: VecDeque<Vec<u8>>,
    outbound: Vec<Vec<u8>>,
    ble_links: BTreeMap<u64, BlePublicStream>,
}

struct PacketTransport(Arc<Mutex<Packets>>);

impl PublicTransport for PacketTransport {
    fn start(&mut self) -> Result<(), AdapterError> {
        self.0
            .lock()
            .map_err(|_| AdapterError::Unavailable)?
            .enabled = true;
        Ok(())
    }

    fn stop(&mut self) {
        if let Ok(mut packets) = self.0.lock() {
            *packets = Packets::default();
        }
    }

    fn online(&self) -> bool {
        self.0.lock().is_ok_and(|packets| packets.enabled)
    }

    fn broadcast(&mut self, wire: &[u8]) -> Result<(), AdapterError> {
        let mut packets = self.0.lock().map_err(|_| AdapterError::Unavailable)?;
        if !packets.enabled
            || packets.outbound.len() >= MAX_PACKETS
            || wire.len() > MAX_PUBLIC_PACKET_BYTES
        {
            return Err(AdapterError::Unavailable);
        }
        packets.outbound.push(wire.to_vec());
        Ok(())
    }

    fn try_receive(&mut self) -> Result<Option<Vec<u8>>, AdapterError> {
        let mut packets = self.0.lock().map_err(|_| AdapterError::Unavailable)?;
        Ok(packets.inbound.pop_front())
    }
}

fn ffi_error(error: AdapterError) -> FfiError {
    match error {
        AdapterError::Unsupported | AdapterError::ProtectionUnavailable => {
            FfiError::InvalidArgument
        }
        _ => FfiError::Busy,
    }
}

/// A separate BitChat session. A host transports the bounded packet batches over its own GATT service.
#[derive(uniffi::Object)]
pub struct BitChatSession {
    manager: Mutex<ProtocolManager>,
    packets: Arc<Mutex<Packets>>,
}

impl std::fmt::Debug for BitChatSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BitChatSession(..)")
    }
}

#[uniffi::export]
impl BitChatSession {
    #[uniffi::constructor]
    pub fn open(
        nickname: String,
        keys: Arc<dyn BitChatKeyCallbacks>,
    ) -> Result<Arc<Self>, FfiError> {
        let material = Zeroizing::new(
            keys.load_bitchat_identity()
                .ok_or(FfiError::SecureStorage)?,
        );
        let (noise, seed) = material
            .split_first_chunk::<32>()
            .ok_or(FfiError::SecureStorage)?;
        let seed = seed.try_into().map_err(|_| FfiError::SecureStorage)?;
        if noise == &[0; 32] || seed == &[0; 32] {
            return Err(FfiError::SecureStorage);
        }
        let sender =
            PublicSender::from_secrets(nickname, noise, seed).ok_or(FfiError::InvalidArgument)?;
        let packets = Arc::new(Mutex::new(Packets::default()));
        let mut manager = ProtocolManager::default();
        manager
            .register(Box::new(BitChatAdapter::new(
                Box::new(PacketTransport(packets.clone())),
                Arc::new(SystemClock),
                sender,
            )))
            .map_err(ffi_error)?;
        Ok(Arc::new(Self {
            manager: Mutex::new(manager),
            packets,
        }))
    }

    /// A new session is disabled. Disabling it clears all undelivered packets and receive state.
    pub fn set_enabled(&self, enabled: bool) -> Result<(), FfiError> {
        self.manager
            .lock()
            .map_err(|_| FfiError::Busy)?
            .set_enabled(Protocol::BitChatMesh, enabled)
            .map_err(ffi_error)
    }

    pub fn push_packet(&self, packet: Vec<u8>) -> bool {
        if packet.is_empty() || packet.len() > MAX_PUBLIC_PACKET_BYTES {
            return false;
        }
        let Ok(mut packets) = self.packets.lock() else {
            return false;
        };
        if !packets.enabled || packets.inbound.len() >= MAX_PACKETS {
            return false;
        }
        packets.inbound.push_back(packet);
        true
    }

    /// Supplies one ordered characteristic value from a BLE link. Link IDs
    /// must be unique per connection and retired on disconnect.
    pub fn push_ble_chunk(&self, link_id: u64, chunk: Vec<u8>) -> bool {
        let Ok(mut packets) = self.packets.lock() else {
            return false;
        };
        if !packets.enabled || chunk.is_empty() || chunk.len() > MAX_BLE_CHUNK_BYTES {
            return false;
        }
        let Packets {
            ble_links, inbound, ..
        } = &mut *packets;
        if ble_links.len() >= MAX_BLE_LINKS && !ble_links.contains_key(&link_id) {
            return false;
        }
        ble_links.entry(link_id).or_default().push(&chunk, |frame| {
            if inbound.len() >= MAX_PACKETS {
                return false;
            }
            inbound.push_back(frame);
            true
        })
    }

    /// Discards an unfinished frame. Late callbacks for a closed link must be
    /// ignored by the host, before it supplies the next connection.
    pub fn close_ble_link(&self, link_id: u64) {
        if let Ok(mut packets) = self.packets.lock() {
            packets.ble_links.remove(&link_id);
        }
    }

    /// Polls verified public messages and schedules an announcement when due.
    pub fn poll_public_messages(&self) -> Result<Vec<BitChatPublicMessage>, FfiError> {
        let messages = self
            .manager
            .lock()
            .map_err(|_| FfiError::Busy)?
            .receive(Protocol::BitChatMesh)
            .map_err(ffi_error)?;
        Ok(messages
            .into_iter()
            .filter_map(|message| {
                let Content::Text(text) = message.content else {
                    return None;
                };
                Some(BitChatPublicMessage {
                    id: message.id.to_string(),
                    sender: message.sender.address,
                    text,
                    sent_at_ms: message.sent_at_ms?,
                })
            })
            .collect())
    }

    pub fn send_public_text(&self, text: String) -> Result<(), FfiError> {
        let room = Destination::PublicRoom {
            protocol: Protocol::BitChatMesh,
            address: PUBLIC_ROOM.into(),
        };
        self.manager
            .lock()
            .map_err(|_| FfiError::Busy)?
            .send_text(&room, &text, Encryption::Public)
            .map_err(ffi_error)
    }

    pub fn drain_packets(&self) -> Vec<Vec<u8>> {
        self.packets
            .lock()
            .map(|mut packets| std::mem::take(&mut packets.outbound))
            .unwrap_or_default()
    }
}
