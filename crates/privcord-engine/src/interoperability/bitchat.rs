//! Opt-in BitChat public text over a host's separate BLE service.

use super::{Adapter, AdapterError, AdapterState};
use privcord_crypto::bitchat::{PublicEvent, PublicReceiver, PublicSender};
use privcord_domain::{
    interoperability::{
        Capability, Content, Destination, Encryption, InteroperableMessage, Protocol,
        ProtocolConversation, ProtocolIdentity, Transport,
    },
    ConversationId, MessageId,
};
use privcord_ports::Clock;
use std::{collections::HashSet, sync::Arc};

pub const PUBLIC_ROOM: &str = "nearby";
const MAX_POLL_PACKETS: usize = 32;
const ANNOUNCE_INTERVAL_MS: u64 = 30_000;

/// The platform owns the BitChat GATT service, including bounded framing and delivery to nearby peers.
/// One received item is a complete wire packet. Polling must never block on the radio.
pub trait PublicTransport: Send {
    fn start(&mut self) -> Result<(), AdapterError>;
    fn stop(&mut self);
    fn online(&self) -> bool;
    fn broadcast(&mut self, wire: &[u8]) -> Result<(), AdapterError>;
    fn try_receive(&mut self) -> Result<Option<Vec<u8>>, AdapterError>;
}

pub struct BitChatAdapter {
    transport: Box<dyn PublicTransport>,
    clock: Arc<dyn Clock>,
    sender: PublicSender,
    receiver: PublicReceiver,
    started: bool,
    announced_at: Option<u64>,
    last_text_at: Option<u64>,
}

impl std::fmt::Debug for BitChatAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BitChatAdapter")
            .field("started", &self.started)
            .finish_non_exhaustive()
    }
}

impl BitChatAdapter {
    pub fn new(
        transport: Box<dyn PublicTransport>,
        clock: Arc<dyn Clock>,
        sender: PublicSender,
    ) -> Self {
        Self {
            transport,
            clock,
            sender,
            receiver: PublicReceiver::default(),
            started: false,
            announced_at: None,
            last_text_at: None,
        }
    }

    fn ready(&self) -> Result<(), AdapterError> {
        match self.state() {
            AdapterState::Ready => Ok(()),
            AdapterState::Disabled => Err(AdapterError::Disabled),
            _ => Err(AdapterError::Unavailable),
        }
    }

    fn now(&self) -> Result<u64, AdapterError> {
        u64::try_from(self.clock.now_ms()).map_err(|_| AdapterError::Unavailable)
    }

    fn announce_if_due(&mut self, now: u64) -> Result<(), AdapterError> {
        if self
            .announced_at
            .is_none_or(|last| now.saturating_sub(last) >= ANNOUNCE_INTERVAL_MS)
        {
            let wire = self.sender.announce(now).ok_or(AdapterError::Unavailable)?;
            self.transport.broadcast(&wire)?;
            self.announced_at = Some(now);
        }
        Ok(())
    }
}

fn is_public_room(destination: &Destination) -> bool {
    matches!(destination, Destination::PublicRoom { protocol: Protocol::BitChatMesh, address } if address == PUBLIC_ROOM)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut id = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(id, "{byte:02x}");
    }
    id
}

fn identity(peer: [u8; 8]) -> ProtocolIdentity {
    ProtocolIdentity {
        protocol: Protocol::BitChatMesh,
        address: hex(&peer),
    }
}

impl Adapter for BitChatAdapter {
    fn protocol(&self) -> Protocol {
        Protocol::BitChatMesh
    }

    fn start(&mut self) -> Result<(), AdapterError> {
        if !self.started {
            self.transport
                .start()
                .inspect_err(|_| self.transport.stop())?;
            self.started = true;
        }
        Ok(())
    }

    fn stop(&mut self) {
        if self.started {
            self.transport.stop();
            self.started = false;
            self.announced_at = None;
            self.receiver = PublicReceiver::default();
        }
    }

    fn state(&self) -> AdapterState {
        if !self.started {
            AdapterState::Disabled
        } else if self.transport.online() {
            AdapterState::Ready
        } else {
            AdapterState::Offline
        }
    }

    fn discover(&mut self) -> Result<Vec<ProtocolIdentity>, AdapterError> {
        self.ready()?;
        let own = self.sender.id();
        Ok(self
            .receiver
            .peers()
            .map(|peer| peer.id())
            .filter(|id| *id != own)
            .map(identity)
            .collect())
    }

    fn capabilities(&self, destination: &Destination) -> HashSet<Capability> {
        if self.state() == AdapterState::Ready && is_public_room(destination) {
            HashSet::from([Capability::PublicText, Capability::Offline])
        } else {
            HashSet::new()
        }
    }

    fn send_text(
        &mut self,
        destination: &Destination,
        text: &str,
        encryption: Encryption,
    ) -> Result<(), AdapterError> {
        self.ready()?;
        if !is_public_room(destination) || encryption != Encryption::Public {
            return Err(AdapterError::ProtectionUnavailable);
        }
        let now = self.now()?;
        // A signature over identical text and millisecond timestamps would look like one message.
        let timestamp = self
            .last_text_at
            .map_or(now, |last| now.max(last.saturating_add(1)));
        let wire = self
            .sender
            .text(text, timestamp)
            .ok_or(AdapterError::Unsupported)?;
        self.announce_if_due(now)?;
        self.transport.broadcast(&wire)?;
        self.last_text_at = Some(timestamp);
        Ok(())
    }

    fn receive(&mut self) -> Result<Vec<InteroperableMessage>, AdapterError> {
        self.ready()?;
        let now = self.now()?;
        // A failed broadcast should not prevent reading packets already delivered by the radio.
        let _ = self.announce_if_due(now);
        let mut messages = Vec::new();
        for _ in 0..MAX_POLL_PACKETS {
            let Some(wire) = (match self.transport.try_receive() {
                Ok(wire) => wire,
                Err(error) if messages.is_empty() => return Err(error),
                Err(_) => break,
            }) else {
                break;
            };
            let Some(PublicEvent::Text {
                sender,
                text,
                timestamp_ms,
                id,
            }) = self.receiver.receive(&wire, now)
            else {
                continue;
            };
            if sender == self.sender.id() {
                continue;
            }
            let external_id = hex(&id);
            let id = MessageId::new(external_id.clone()).map_err(|_| AdapterError::Unavailable)?;
            messages.push(InteroperableMessage {
                id,
                external_id: Some(external_id),
                sender: identity(sender),
                destination: Destination::PublicRoom {
                    protocol: Protocol::BitChatMesh,
                    address: PUBLIC_ROOM.into(),
                },
                conversation: ProtocolConversation {
                    protocol: Protocol::BitChatMesh,
                    id: ConversationId::Channel(PUBLIC_ROOM.into()),
                },
                content: Content::Text(text.into()),
                sent_at_ms: Some(timestamp_ms),
                received_at_ms: Some(now),
                delivery: None,
                encryption: Some(Encryption::Public),
                transport: Some(Transport::Bluetooth),
                expires_at_ms: None,
                metadata: None,
            });
        }
        Ok(messages)
    }
}

impl Drop for BitChatAdapter {
    fn drop(&mut self) {
        self.stop();
    }
}
