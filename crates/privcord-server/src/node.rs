//! A versioned inventory signed by the server identity for a fresh client challenge.

use crate::identity::{verify_proof_for, Identity};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::IpAddr};

const VERSION: u8 = 1;

const PROBES_PER_MINUTE: u8 = 30;
const PROBE_ADDRESSES: usize = 1024;

#[derive(Debug, Default)]
pub(crate) struct ProbeBudget {
    minute: u64,
    counts: HashMap<IpAddr, u8>,
}

impl ProbeBudget {
    pub(crate) fn admit(&mut self, addr: IpAddr, elapsed_secs: u64) -> bool {
        let minute = elapsed_secs / 60;
        if self.minute != minute {
            self.minute = minute;
            self.counts.clear();
        }
        if self.counts.len() >= PROBE_ADDRESSES && !self.counts.contains_key(&addr) {
            return false;
        }
        let count = self.counts.entry(addr).or_default();
        if *count >= PROBES_PER_MINUTE {
            return false;
        }
        *count += 1;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    pub relay: bool,
    pub mailbox: bool,
    pub nostr: bool,
    pub turn: bool,
    pub requires_token: bool,
}

impl Capabilities {
    fn proof_context(self) -> String {
        format!(
            "node-capabilities-v1:{}:{}:{}:{}:{}",
            u8::from(self.relay),
            u8::from(self.mailbox),
            u8::from(self.nostr),
            u8::from(self.turn),
            u8::from(self.requires_token),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedCapabilities {
    pub version: u8,
    pub key: String,
    pub nonce: String,
    pub capabilities: Capabilities,
    pub sig: String,
}

pub(crate) fn valid_nonce(value: &str) -> bool {
    (16..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl SignedCapabilities {
    pub(crate) fn new(identity: &Identity, nonce: &str, capabilities: Capabilities) -> Self {
        Self {
            version: VERSION,
            key: identity.public_hex(),
            nonce: nonce.to_owned(),
            capabilities,
            sig: identity.prove_for(&capabilities.proof_context(), nonce),
        }
    }

    /// Requires a key pinned through a separate trust decision and a fresh caller-generated nonce.
    pub fn verify(&self, pinned_key: &str, nonce: &str) -> bool {
        self.version == VERSION
            && self.key.eq_ignore_ascii_case(pinned_key)
            && valid_nonce(nonce)
            && self.nonce == nonce
            && (!self.capabilities.mailbox || self.capabilities.relay)
            && verify_proof_for(
                &self.key,
                &self.capabilities.proof_context(),
                nonce,
                &self.sig,
            )
    }
}

/// Query a configured node and return its advertised roles after verifying the pinned identity.
pub async fn inspect(base: &str, pinned_key: &str) -> Result<SignedCapabilities, String> {
    if crate::nostr::event::unhex::<32>(pinned_key).is_none() {
        return Err("the pinned server key must be 64 hexadecimal characters".into());
    }
    let base = base.trim_end_matches('/');
    let origin = base
        .strip_prefix("https://")
        .or_else(|| base.strip_prefix("http://"))
        .unwrap_or_default()
        .split('/')
        .next()
        .unwrap_or_default();
    if origin.is_empty()
        || origin.contains('@')
        || base.contains(['?', '#', '\\'])
        || base.chars().any(char::is_whitespace)
    {
        return Err(
            "give a server HTTP or HTTPS base URL without credentials, query or fragment".into(),
        );
    }
    let mut raw = [0u8; 16];
    getrandom::fill(&mut raw).map_err(|_| "could not generate a fresh challenge")?;
    let nonce = crate::nostr::event::hex(&raw);
    let url = format!("{base}/identity/capabilities?nonce={nonce}");
    let body = crate::peers::get_capabilities(&url).await?;
    let reply: SignedCapabilities = serde_json::from_slice(&body)
        .map_err(|_| "invalid or unsupported node capability reply")?;
    if !reply.verify(pinned_key, &nonce) {
        return Err("node capability proof did not match the pinned identity and challenge".into());
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn probe_budget_limits_requests_and_address_state_until_next_minute() {
        let mut budget = ProbeBudget::default();
        let loopback = Ipv4Addr::LOCALHOST.into();
        for _ in 0..PROBES_PER_MINUTE {
            assert!(budget.admit(loopback, 0));
        }
        assert!(!budget.admit(loopback, 59));
        for i in 0..PROBE_ADDRESSES - 1 {
            let addr = Ipv4Addr::from(0x0a00_0000 | i as u32);
            assert!(budget.admit(addr.into(), 59));
        }
        let new = Ipv4Addr::new(10, 1, 0, 0).into();
        assert!(!budget.admit(new, 59));
        assert!(budget.admit(new, 60));
        assert!(budget.admit(loopback, 60));
    }
}
