//! LO-AKA (Lightweight Optical Authentication and Key Agreement) protocol state machine.
//!
//! Enforces a strict 3-flight, 80-byte handshake footprint:
//! - Flight 1 (SN -> GW): PID_i (8B) || N_s (8B) || T_s (4B) || MAC_1 (4B) = 24 Bytes
//! - Flight 2 (GW -> SN): T_g (4B) || C_g (16B) || Tag_g (8B) || PID_new (8B) = 36 Bytes
//! - Flight 3 (SN -> GW): Auth_s (16B) || T_ack (4B) = 20 Bytes
//! Total Handshake Budget = 80 Bytes.
//!
//! Cryptographic operations are deterministic stubs (not real ASCON-128a); they model
//! transcript shape, state transitions, and freshness/PID checks for simulation/verification.

use serde::{Deserialize, Serialize};

pub const FLIGHT1_BYTES: usize = 24;
pub const FLIGHT2_BYTES: usize = 36;
pub const FLIGHT3_BYTES: usize = 20;
pub const TOTAL_HANDSHAKE_BYTES: usize = FLIGHT1_BYTES + FLIGHT2_BYTES + FLIGHT3_BYTES;
pub const DEFAULT_REPLAY_WINDOW_SEC: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandshakePhase {
    Uninitialized,
    Flight1Sent,
    Flight2Received,
    Flight3Sent,
    Established,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Flight1Message {
    pub pseudo_id: u64,
    pub nonce_sensor: u64,
    pub timestamp_sec: u32,
    pub mac1_tag: u32,
}

impl Flight1Message {
    pub fn encoded_len(&self) -> usize { FLIGHT1_BYTES }
    pub fn to_bytes(&self) -> [u8; FLIGHT1_BYTES] {
        let mut out = [0u8; FLIGHT1_BYTES];
        out[0..8].copy_from_slice(&self.pseudo_id.to_be_bytes());
        out[8..16].copy_from_slice(&self.nonce_sensor.to_be_bytes());
        out[16..20].copy_from_slice(&self.timestamp_sec.to_be_bytes());
        out[20..24].copy_from_slice(&self.mac1_tag.to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Flight2Message {
    pub timestamp_gw: u32,
    pub ciphertext_nonce_gw: [u8; 16],
    pub aead_tag: [u8; 8],
    pub pseudo_id_next: u64,
}

impl Flight2Message {
    pub fn encoded_len(&self) -> usize { FLIGHT2_BYTES }
    pub fn to_bytes(&self) -> [u8; FLIGHT2_BYTES] {
        let mut out = [0u8; FLIGHT2_BYTES];
        out[0..4].copy_from_slice(&self.timestamp_gw.to_be_bytes());
        out[4..20].copy_from_slice(&self.ciphertext_nonce_gw);
        out[20..28].copy_from_slice(&self.aead_tag);
        out[28..36].copy_from_slice(&self.pseudo_id_next.to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Flight3Message {
    pub auth_sensor_token: [u8; 16],
    pub timestamp_ack: u32,
}

impl Flight3Message {
    pub fn encoded_len(&self) -> usize { FLIGHT3_BYTES }
    pub fn to_bytes(&self) -> [u8; FLIGHT3_BYTES] {
        let mut out = [0u8; FLIGHT3_BYTES];
        out[0..16].copy_from_slice(&self.auth_sensor_token);
        out[16..20].copy_from_slice(&self.timestamp_ack.to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoAkaSession {
    pub session_id: u64,
    pub phase: HandshakePhase,
    pub pre_shared_key: [u8; 16],
    pub session_key: Option<[u8; 16]>,
    pub current_pid: u64,
    pub next_pid: Option<u64>,
    pub last_nonce_sensor: Option<u64>,
    pub last_timestamp: Option<u32>,
    pub replay_window_sec: u32,
}

impl LoAkaSession {
    pub fn new(session_id: u64, pre_shared_key: [u8; 16], initial_pid: u64) -> Self {
        Self {
            session_id,
            phase: HandshakePhase::Uninitialized,
            pre_shared_key,
            session_key: None,
            current_pid: initial_pid,
            next_pid: None,
            last_nonce_sensor: None,
            last_timestamp: None,
            replay_window_sec: DEFAULT_REPLAY_WINDOW_SEC,
        }
    }

    fn mac1(&self, nonce_s: u64, timestamp: u32) -> u32 {
        // Deterministic stub for ASCON-MAC(K_master, PID || N_s || T_s)
        let mut x = self.current_pid ^ nonce_s ^ ((timestamp as u64) << 32) ^ 0xA5A5_5A5A_1234_5678;
        for k in self.pre_shared_key.iter().take(8) {
            x ^= (*k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            x = x.rotate_left(7) ^ (x >> 3);
        }
        (x as u32) ^ ((x >> 32) as u32)
    }

    fn derive_session_key(&self, nonce_s: u64, nonce_gw: u64) -> [u8; 16] {
        // Deterministic stub for ASCON-KDF(K_master || N_s || N_g)
        let mut sk = self.pre_shared_key;
        let ns = nonce_s.to_be_bytes();
        let ng = nonce_gw.to_be_bytes();
        for i in 0..8 {
            sk[i] ^= ns[i];
            sk[i + 8] ^= ng[i];
        }
        for i in 0..16 {
            sk[i] = sk[i].rotate_left(1) ^ 0x5Au8.wrapping_add(i as u8);
        }
        sk
    }

    fn auth_token(&self, nonce_s: u64, nonce_gw: u64, timestamp_ack: u32) -> [u8; 16] {
        let mut out = [0u8; 16];
        let sk = self.session_key.unwrap_or([0u8; 16]);
        let mix = nonce_s ^ nonce_gw ^ ((timestamp_ack as u64) << 16);
        for i in 0..16 {
            out[i] = sk[i] ^ ((mix >> ((i % 8) * 8)) as u8) ^ (i as u8 * 0x11);
        }
        out
    }

    /// Step 1: Benthic Sensor Node emits Flight 1 (24 Bytes).
    pub fn generate_flight1(&mut self, nonce_s: u64, timestamp: u32) -> Flight1Message {
        self.phase = HandshakePhase::Flight1Sent;
        self.last_nonce_sensor = Some(nonce_s);
        self.last_timestamp = Some(timestamp);
        Flight1Message {
            pseudo_id: self.current_pid,
            nonce_sensor: nonce_s,
            timestamp_sec: timestamp,
            mac1_tag: self.mac1(nonce_s, timestamp),
        }
    }

    /// Step 2: Gateway processes Flight 1 and returns Flight 2 (36 Bytes).
    pub fn process_flight1_and_respond(
        &mut self,
        flight1: &Flight1Message,
        nonce_gw: u64,
        next_pid: u64,
        timestamp_gw: u32,
    ) -> Result<Flight2Message, &'static str> {
        if flight1.pseudo_id != self.current_pid {
            self.phase = HandshakePhase::Failed;
            return Err("PID mismatch");
        }
        if flight1.nonce_sensor == 0 || nonce_gw == 0 || flight1.nonce_sensor == nonce_gw {
            self.phase = HandshakePhase::Failed;
            return Err("invalid nonce");
        }
        if let Some(last_ts) = self.last_timestamp {
            if timestamp_gw < last_ts || timestamp_gw - last_ts > self.replay_window_sec {
                self.phase = HandshakePhase::Failed;
                return Err("timestamp outside replay window");
            }
        }
        let expected_mac = self.mac1(flight1.nonce_sensor, flight1.timestamp_sec);
        if flight1.mac1_tag != expected_mac {
            self.phase = HandshakePhase::Failed;
            return Err("MAC1 mismatch");
        }

        self.next_pid = Some(next_pid);
        self.phase = HandshakePhase::Flight2Received;
        self.last_timestamp = Some(timestamp_gw);

        let mut c_g = [0u8; 16];
        c_g[0..8].copy_from_slice(&nonce_gw.to_be_bytes());
        c_g[8..16].copy_from_slice(&next_pid.to_be_bytes());
        // Bind ciphertext stub to key/material (models AEAD envelope, not real ASCON).
        for i in 0..16 {
            c_g[i] ^= self.pre_shared_key[i] ^ (flight1.nonce_sensor.to_be_bytes()[i % 8]);
        }

        let sk = self.derive_session_key(flight1.nonce_sensor, nonce_gw);
        self.session_key = Some(sk);

        let mut tag = [0u8; 8];
        for i in 0..8 {
            tag[i] = c_g[i] ^ c_g[i + 8] ^ sk[i] ^ sk[i + 8];
        }

        Ok(Flight2Message {
            timestamp_gw,
            ciphertext_nonce_gw: c_g,
            aead_tag: tag,
            pseudo_id_next: next_pid,
        })
    }

    /// Step 3: Benthic Sensor Node processes Flight 2 and emits Flight 3 (20 Bytes).
    pub fn process_flight2_and_finalize(&mut self, flight2: &Flight2Message, timestamp_ack: u32) -> Result<Flight3Message, &'static str> {
        let nonce_s = self.last_nonce_sensor.ok_or("missing nonce context")?;
        if let Some(last_ts) = self.last_timestamp {
            if timestamp_ack < last_ts || timestamp_ack - last_ts > self.replay_window_sec {
                self.phase = HandshakePhase::Failed;
                return Err("timestamp outside replay window");
            }
        }
        // Recover nonce_gw from stub ciphertext (inverse of XOR binding).
        let mut ng_bytes = [0u8; 8];
        for i in 0..8 {
            ng_bytes[i] = flight2.ciphertext_nonce_gw[i] ^ self.pre_shared_key[i] ^ (nonce_s.to_be_bytes()[i % 8]);
        }
        let nonce_gw = u64::from_be_bytes(ng_bytes);
        let sk = self.derive_session_key(nonce_s, nonce_gw);
        // Verify tag
        let mut expected = [0u8; 8];
        for i in 0..8 {
            expected[i] = flight2.ciphertext_nonce_gw[i]
                ^ flight2.ciphertext_nonce_gw[i + 8]
                ^ sk[i]
                ^ sk[i + 8];
        }
        if expected != flight2.aead_tag {
            self.phase = HandshakePhase::Failed;
            return Err("AEAD tag mismatch");
        }

        self.session_key = Some(sk);
        self.current_pid = flight2.pseudo_id_next;
        self.next_pid = None;
        self.last_timestamp = Some(timestamp_ack);
        self.phase = HandshakePhase::Established;
        Ok(Flight3Message {
            auth_sensor_token: self.auth_token(nonce_s, nonce_gw, timestamp_ack),
            timestamp_ack,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handshake_byte_budget() {
        assert_eq!(FLIGHT1_BYTES, 24);
        assert_eq!(FLIGHT2_BYTES, 36);
        assert_eq!(FLIGHT3_BYTES, 20);
        assert_eq!(TOTAL_HANDSHAKE_BYTES, 80);
    }

    #[test]
    fn test_encoded_message_sizes() {
        let f1 = Flight1Message { pseudo_id: 1, nonce_sensor: 2, timestamp_sec: 3, mac1_tag: 4 };
        let f2 = Flight2Message { timestamp_gw: 1, ciphertext_nonce_gw: [0u8; 16], aead_tag: [0u8; 8], pseudo_id_next: 9 };
        let f3 = Flight3Message { auth_sensor_token: [0u8; 16], timestamp_ack: 7 };
        assert_eq!(f1.to_bytes().len(), FLIGHT1_BYTES);
        assert_eq!(f2.to_bytes().len(), FLIGHT2_BYTES);
        assert_eq!(f3.to_bytes().len(), FLIGHT3_BYTES);
        assert_eq!(f1.encoded_len() + f2.encoded_len() + f3.encoded_len(), TOTAL_HANDSHAKE_BYTES);
    }

    #[test]
    fn test_handshake_state_progression() {
        let mut session = LoAkaSession::new(101, [0x42; 16], 0x1000);
        assert_eq!(session.phase, HandshakePhase::Uninitialized);

        let f1 = session.generate_flight1(0xABCDEF, 1000);
        assert_eq!(session.phase, HandshakePhase::Flight1Sent);

        let f2 = session.process_flight1_and_respond(&f1, 0x987654, 0x2000, 1001).unwrap();
        assert_eq!(session.phase, HandshakePhase::Flight2Received);
        assert!(session.session_key.is_some());

        let f3 = session.process_flight2_and_finalize(&f2, 1002).unwrap();
        assert_eq!(session.phase, HandshakePhase::Established);
        assert_eq!(session.current_pid, 0x2000);
        assert_eq!(f3.timestamp_ack, 1002);
        assert_eq!(f1.to_bytes().len() + f2.to_bytes().len() + f3.to_bytes().len(), 80);
    }

    #[test]
    fn test_rejects_bad_pid_and_stale_timestamp() {
        let mut session = LoAkaSession::new(101, [0x42; 16], 0x1000);
        let mut bad = session.generate_flight1(0x1111, 1000);
        bad.pseudo_id = 0xDEAD;
        let err = session.process_flight1_and_respond(&bad, 0x2222, 0x2000, 1001).unwrap_err();
        assert_eq!(err, "PID mismatch");
        assert_eq!(session.phase, HandshakePhase::Failed);

        let mut session2 = LoAkaSession::new(102, [0x42; 16], 0x1000);
        let f1 = session2.generate_flight1(0x1111, 1000);
        let err = session2.process_flight1_and_respond(&f1, 0x2222, 0x2000, 2000).unwrap_err();
        assert_eq!(err, "timestamp outside replay window");
    }

    #[test]
    fn test_rejects_nonce_collision() {
        let mut session = LoAkaSession::new(103, [0x42; 16], 0x1000);
        let f1 = session.generate_flight1(0x1111, 1000);
        let err = session.process_flight1_and_respond(&f1, 0x1111, 0x2000, 1001).unwrap_err();
        assert_eq!(err, "invalid nonce");
    }
}
