use std::net::{SocketAddr, UdpSocket};

use crate::audio_codec::{CHANNELS, OpusEncoderWrapper, RTP_HEADER_LEN, RtpCursor};
use crate::capture::health::{
    CaptureEvent, CaptureHealthTracker, CaptureTarget, CaptureTelemetrySnapshot, SilenceCadenceReconciler,
};
use crate::capture::{AudioCaptureBackend, CapturedBatchStatus};
use crate::error::{LocalSoundError, Result};
use crate::model::KeepaliveTelemetry;

/// Connects a platform `AudioCaptureBackend` to `OpusEncoderWrapper`, `RtpCursor`,
/// `SilenceCadenceReconciler`, `CaptureHealthTracker`, and UDP datagram transmission.
pub struct UdpAudioSender {
    encoder: OpusEncoderWrapper,
    cursor: RtpCursor,
    reconciler: SilenceCadenceReconciler,
    health: CaptureHealthTracker,
    socket: UdpSocket,
    dest_addr: SocketAddr,
    frame_interleaved_len: usize,
    pcm_accum: Vec<f32>,
    pcm_scratch: Vec<f32>,
    opus_scratch: [u8; 1500],
    wire_scratch: [u8; 1500 + RTP_HEADER_LEN],
    packets_sent: u64,
    silence_packets_sent: u64,
    pending_events: Vec<CaptureEvent>,
}

impl UdpAudioSender {
    /// Creates a new `UdpAudioSender` targeting `dest_addr` using `session_token` from
    /// `/api/localsend/v2/audio/prepare-stream`.
    pub fn new(
        socket: UdpSocket,
        dest_addr: SocketAddr,
        session_token: u32,
        frame_duration_ms: u16,
        bitrate_bps: u32,
        backend: &dyn AudioCaptureBackend,
        target: CaptureTarget,
    ) -> Result<Self> {
        let encoder = OpusEncoderWrapper::new(frame_duration_ms, bitrate_bps)?;
        let frame_interleaved_len = encoder.samples_per_channel() * CHANNELS;
        let cursor = RtpCursor::new(session_token, frame_duration_ms)?;
        let reconciler = SilenceCadenceReconciler::new(backend.qpc_frequency_hz(), backend.current_qpc());
        let health = CaptureHealthTracker::new(backend.is_aarch64_host(), target);

        Ok(Self {
            encoder,
            cursor,
            reconciler,
            health,
            socket,
            dest_addr,
            frame_interleaved_len,
            pcm_accum: Vec::with_capacity(frame_interleaved_len * 4),
            pcm_scratch: Vec::with_capacity(frame_interleaved_len * 2),
            opus_scratch: [0u8; 1500],
            wire_scratch: [0u8; 1500 + RTP_HEADER_LEN],
            packets_sent: 0,
            silence_packets_sent: 0,
            pending_events: Vec::new(),
        })
    }

    pub const fn cursor(&self) -> &RtpCursor {
        &self.cursor
    }

    pub const fn packets_sent(&self) -> u64 {
        self.packets_sent
    }

    pub const fn silence_packets_sent(&self) -> u64 {
        self.silence_packets_sent
    }

    pub fn telemetry_snapshot(&self) -> CaptureTelemetrySnapshot {
        self.health.snapshot.clone()
    }

    pub fn keepalive_telemetry(&self) -> KeepaliveTelemetry {
        self.health.snapshot.to_keepalive_telemetry()
    }

    pub fn drain_events(&mut self) -> Vec<CaptureEvent> {
        let mut out = std::mem::take(&mut self.pending_events);
        out.extend(self.health.drain_events());
        out
    }

    /// Executes one capture -> Opus -> 12-byte RTP -> UDP step against `backend`.
    /// Returns the number of UDP datagrams transmitted during this step.
    pub fn step_backend(&mut self, backend: &mut dyn AudioCaptureBackend) -> Result<usize> {
        if let Some(muted) = backend.is_hardware_muted() {
            self.health.observe_hardware_mute(muted);
        }
        if backend.is_target_process_exited() {
            self.health.observe_target_pid_exited();
        }
        for evt in backend.take_events() {
            match &evt {
                CaptureEvent::DefaultDeviceRerouted { device_name } => {
                    self.health.observe_device_rerouted(device_name.clone());
                }
                CaptureEvent::ExclusiveModeConflict { hresult, message } => {
                    self.health.observe_exclusive_conflict(*hresult, message.clone());
                }
                _ => {}
            }
            self.pending_events.push(evt);
        }

        self.pcm_scratch.clear();
        let batch = match backend.poll_batch(&mut self.pcm_scratch) {
            Ok(b) => b,
            Err(LocalSoundError::ExclusiveModeConflict(msg)) => {
                self.health.observe_exclusive_conflict(-2004287478, msg);
                return self.emit_silence_frames(self.reconciler.silence_frames_due_on_poll(backend.current_qpc(), &self.cursor));
            }
            Err(other) => return Err(other),
        };

        match batch {
            CapturedBatchStatus::Empty {
                current_qpc,
                elapsed_ms,
                meter_peak,
            } => {
                self.health.observe_empty_poll(elapsed_ms, meter_peak);
                let due = self.reconciler.silence_frames_due_on_poll(current_qpc, &self.cursor);
                self.emit_silence_frames(due)
            }
            CapturedBatchStatus::Audio {
                qpc_position,
                data_discontinuity,
            } => {
                let mut sent = 0usize;
                let frames_in_batch = self.pcm_scratch.len() / CHANNELS;
                if data_discontinuity {
                    let gap_frames = self.reconciler.silence_frames_for_discontinuity(
                        qpc_position,
                        frames_in_batch,
                        &self.cursor,
                    );
                    sent += self.emit_silence_frames(gap_frames)?;
                }

                self.health.observe_audio_packet(&self.pcm_scratch);
                self.pcm_accum.extend_from_slice(&self.pcm_scratch);

                while self.pcm_accum.len() >= self.frame_interleaved_len {
                    let opus_len = self
                        .encoder
                        .encode_frame(&self.pcm_accum[..self.frame_interleaved_len], &mut self.opus_scratch)?;
                    let header = self.cursor.next_header(false);
                    let wire_len = header.encode_into(&self.opus_scratch[..opus_len], &mut self.wire_scratch)?;
                    self.socket.send_to(&self.wire_scratch[..wire_len], self.dest_addr)?;
                    self.pcm_accum.drain(..self.frame_interleaved_len);
                    self.packets_sent = self.packets_sent.saturating_add(1);
                    sent += 1;
                }

                Ok(sent)
            }
        }
    }

    fn emit_silence_frames(&mut self, count: usize) -> Result<usize> {
        let capped = count.min(256);
        let mut sent = 0usize;
        for _ in 0..capped {
            let opus_len = self.encoder.encode_silence_frame(&mut self.opus_scratch)?;
            let header = self.cursor.next_header(true);
            let wire_len = header.encode_into(&self.opus_scratch[..opus_len], &mut self.wire_scratch)?;
            self.socket.send_to(&self.wire_scratch[..wire_len], self.dest_addr)?;
            self.packets_sent = self.packets_sent.saturating_add(1);
            self.silence_packets_sent = self.silence_packets_sent.saturating_add(1);
            sent += 1;
        }
        Ok(sent)
    }
}
