/// Maximum supported Opus packet payload size per UDP frame (`1500` bytes MTU safe).
pub const MAX_OPUS_PACKET_BYTES: usize = 1500;

#[derive(Debug, Clone)]
struct PacketSlot {
    occupied: bool,
    seq: u16,
    timestamp: u32,
    len: usize,
    data: [u8; MAX_OPUS_PACKET_BYTES],
}

impl Default for PacketSlot {
    fn default() -> Self {
        Self {
            occupied: false,
            seq: 0,
            timestamp: 0,
            len: 0,
            data: [0u8; MAX_OPUS_PACKET_BYTES],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertOutcome {
    Inserted,
    Duplicate,
    LateDiscard,
    AheadOverflowDiscard,
    PayloadTooLarge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopOutcome<'a> {
    Packet { seq: u16, timestamp: u32, payload: &'a [u8] },
    MissingPlc { seq: u16 },
}

/// Pre-allocated sequence-ordered packet ring buffer (zero runtime heap allocations).
#[derive(Debug)]
pub struct ReorderBuffer {
    slots: Vec<PacketSlot>,
    capacity: usize,
    initialized: bool,
    next_expected_seq: u16,
    buffered_count: usize,
    pub late_drops: u64,
    pub plc_count: u64,
}

impl ReorderBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(8);
        Self {
            slots: vec![PacketSlot::default(); cap],
            capacity: cap,
            initialized: false,
            next_expected_seq: 0,
            buffered_count: 0,
            late_drops: 0,
            plc_count: 0,
        }
    }

    pub const fn buffered_count(&self) -> usize {
        self.buffered_count
    }

    pub const fn next_expected_seq(&self) -> u16 {
        self.next_expected_seq
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Inserts an incoming RTP packet payload into its sequence-ordered slot without heap allocation.
    pub fn insert(&mut self, seq: u16, timestamp: u32, payload: &[u8]) -> InsertOutcome {
        if payload.len() > MAX_OPUS_PACKET_BYTES {
            return InsertOutcome::PayloadTooLarge;
        }

        if !self.initialized {
            self.initialized = true;
            self.next_expected_seq = seq;
        }

        let delta = seq.wrapping_sub(self.next_expected_seq) as i16;
        if delta < 0 {
            self.late_drops = self.late_drops.saturating_add(1);
            return InsertOutcome::LateDiscard;
        }
        if (delta as usize) >= self.capacity {
            return InsertOutcome::AheadOverflowDiscard;
        }

        let idx = (seq as usize) % self.capacity;
        let slot = &mut self.slots[idx];
        if slot.occupied && slot.seq == seq {
            return InsertOutcome::Duplicate;
        }

        if !slot.occupied {
            self.buffered_count += 1;
        }
        slot.occupied = true;
        slot.seq = seq;
        slot.timestamp = timestamp;
        slot.len = payload.len();
        slot.data[..payload.len()].copy_from_slice(payload);
        InsertOutcome::Inserted
    }

    /// Pops the next expected sequence frame or reports `MissingPlc` so the caller invokes Opus PLC.
    pub fn pop_next(&mut self) -> PopOutcome<'_> {
        let seq = self.next_expected_seq;
        self.next_expected_seq = self.next_expected_seq.wrapping_add(1);
        let idx = (seq as usize) % self.capacity;

        if self.slots[idx].occupied && self.slots[idx].seq == seq {
            self.slots[idx].occupied = false;
            self.buffered_count = self.buffered_count.saturating_sub(1);
            let len = self.slots[idx].len;
            let timestamp = self.slots[idx].timestamp;
            PopOutcome::Packet {
                seq,
                timestamp,
                payload: &self.slots[idx].data[..len],
            }
        } else {
            self.plc_count = self.plc_count.saturating_add(1);
            PopOutcome::MissingPlc { seq }
        }
    }

    /// Resets the reorder ring (used when starting/re-syncing a session).
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.occupied = false;
        }
        self.initialized = false;
        self.next_expected_seq = 0;
        self.buffered_count = 0;
    }
}
