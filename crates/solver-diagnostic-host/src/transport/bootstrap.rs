//! Offline replay of one preselected SupervisorToMac attempt. Only complete
//! frames enter the streams. No P4 input, authenticated capture or OS adapter.
use super::{CONTROL_DIAGNOSTIC_LIMIT, SeparatedStreams, StreamKind, TransportError};
use crate::e3_wire::{
    BOOTSTRAP_HEADER_BYTES, BOOTSTRAP_PAYLOAD_LIMIT, BootstrapBinding, BootstrapDecoder,
    BootstrapMessage, ChildExit, Direction, FailureReason, Ready, WireError,
};

const MAX_FRAME_BYTES: usize = BOOTSTRAP_HEADER_BYTES + BOOTSTRAP_PAYLOAD_LIMIT;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiveError {
    Wire(WireError),
    ReadyMismatch,
    Order,
    Stream(TransportError),
    /// The codec's progress cannot be reconciled with the caller's slice.
    Accounting,
}

/// A declaration on the wire, never confirmation of a cause or of cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredTerminal {
    Final,
    Failure(FailureReason),
}

/// Bytes from the separate diagnostic descriptor, if supplied. A short
/// diagnostic can itself be a partial write. Its text is never interpreted.
pub struct DiagnosticPrefix {
    pub bytes: Vec<u8>,
    pub exceeded: bool,
}

/// No Debug implementation: even unverified fragments may contain raw data.
pub struct SimulatedBootstrapReceiver {
    binding: BootstrapBinding,
    expected_ready: Ready,
    decoder: BootstrapDecoder,
    ready_seen: bool,
    streams: SeparatedStreams,
    child_exit: Option<ChildExit>,
    terminal: Option<DeclaredTerminal>,
    error: Option<ReceiveError>,
    accepted_wire_bytes: usize,
    fragment: Vec<u8>,
}

impl SimulatedBootstrapReceiver {
    /// The caller pins all five fields and the READY declaration separately
    /// from the replay input. Equality cannot authenticate their origin.
    pub fn new(binding: BootstrapBinding, expected_ready: Ready) -> Self {
        Self {
            decoder: BootstrapDecoder::new_bound(Direction::SupervisorToMac, binding.clone()),
            binding,
            expected_ready,
            ready_seen: false,
            streams: SeparatedStreams::new(),
            child_exit: None,
            terminal: None,
            error: None,
            accepted_wire_bytes: 0,
            fragment: Vec::new(),
        }
    }

    /// Stop at the first error. The caller owns any uninspected suffix;
    /// never scan it for another magic header or reuse it for a later attempt.
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), ReceiveError> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        let result = self.receive(bytes);
        if let Err(error) = &result {
            self.error = Some(error.clone());
        }
        result
    }

    fn receive(&mut self, mut bytes: &[u8]) -> Result<(), ReceiveError> {
        while !bytes.is_empty() {
            let step = match self.decoder.poll(bytes) {
                Ok(step) => step,
                Err(error) => {
                    // On rejection the codec retains only bytes inspected up
                    // to the failing check. AfterTerminal rejects the very
                    // first extra byte without buffering it.
                    let inspected = if error == WireError::AfterTerminal {
                        1
                    } else {
                        self.decoder
                            .buffered_bytes()
                            .checked_sub(self.fragment.len())
                            .ok_or(ReceiveError::Accounting)?
                    };
                    self.retain(bytes.get(..inspected).ok_or(ReceiveError::Accounting)?)?;
                    return Err(ReceiveError::Wire(error));
                }
            };
            let (part, rest) = bytes
                .split_at_checked(step.consumed)
                .filter(|(part, _)| !part.is_empty())
                .ok_or(ReceiveError::Accounting)?;
            bytes = rest;
            let Some(frame) = step.frame else {
                self.retain(part)?;
                continue;
            };
            let accepted = self
                .accepted_wire_bytes
                .checked_add(self.fragment.len())
                .and_then(|total| total.checked_add(part.len()))
                .ok_or(ReceiveError::Accounting)?;
            if let Err(error) = self.accept(frame.message) {
                self.retain(part)?;
                return Err(error);
            }
            // Both data budgets and the direction control budget were
            // charged by the bound decoder before it delivered this frame.
            self.accepted_wire_bytes = accepted;
            self.fragment.clear();
        }
        Ok(())
    }

    fn retain(&mut self, part: &[u8]) -> Result<(), ReceiveError> {
        if part.len() > MAX_FRAME_BYTES - self.fragment.len() {
            return Err(ReceiveError::Accounting);
        }
        self.fragment.extend_from_slice(part);
        Ok(())
    }

    fn accept(&mut self, message: BootstrapMessage) -> Result<(), ReceiveError> {
        use BootstrapMessage::*;
        match message {
            Ready(ready) => {
                if ready != self.expected_ready {
                    return Err(ReceiveError::ReadyMismatch);
                }
                self.ready_seen = true;
            }
            Failure(reason) => self.terminal = Some(DeclaredTerminal::Failure(reason)),
            _ if !self.ready_seen => return Err(ReceiveError::Order),
            StdoutChunk(bytes) => self
                .streams
                .push(StreamKind::Stdout, &bytes)
                .map_err(ReceiveError::Stream)?,
            StderrChunk(bytes) => self
                .streams
                .push(StreamKind::Stderr, &bytes)
                .map_err(ReceiveError::Stream)?,
            StdoutEof => self
                .streams
                .eof(StreamKind::Stdout)
                .map_err(ReceiveError::Stream)?,
            StderrEof => self
                .streams
                .eof(StreamKind::Stderr)
                .map_err(ReceiveError::Stream)?,
            ChildExit(exit) => self.child_exit = Some(exit),
            Final(_)
                if self.child_exit.is_some()
                    && self.streams.stream(StreamKind::Stdout).complete()
                    && self.streams.stream(StreamKind::Stderr).complete() =>
            {
                self.terminal = Some(DeclaredTerminal::Final);
            }
            _ => return Err(ReceiveError::Order),
        }
        Ok(())
    }

    /// Physical EOF is distinct from each solver stream's explicit EOF.
    /// Consume even a poisoned receiver without erasing the first error.
    #[must_use]
    pub fn finish(mut self, diagnostic: Option<&[u8]>) -> SimulatedReceipt {
        if self.error.is_none() {
            self.error = self.decoder.end_of_input().err().map(ReceiveError::Wire);
        }
        SimulatedReceipt {
            expected_binding: self.binding,
            ready: self.ready_seen.then_some(self.expected_ready),
            streams: self.streams,
            child_exit: self.child_exit,
            terminal: self.terminal,
            error: self.error,
            accepted_wire_bytes: self.accepted_wire_bytes,
            fragment: self.fragment,
            diagnostic: diagnostic.map(|bytes| DiagnosticPrefix {
                bytes: bytes[..bytes.len().min(CONTROL_DIAGNOSTIC_LIMIT)].to_vec(),
                exceeded: bytes.len() > CONTROL_DIAGNOSTIC_LIMIT,
            }),
        }
    }
}

/// Local transport observations only. Counts are for received frame bodies,
/// never the supervisor's pipe reads. Terminal and receipt errors can coexist.
pub struct SimulatedReceipt {
    pub expected_binding: BootstrapBinding,
    pub ready: Option<Ready>,
    pub streams: SeparatedStreams,
    pub child_exit: Option<ChildExit>,
    pub terminal: Option<DeclaredTerminal>,
    pub error: Option<ReceiveError>,
    pub accepted_wire_bytes: usize,
    /// Uncommitted wire bytes through the first failed check, at most one
    /// frame. Never append this to either stream, even after a valid binding.
    pub fragment: Vec<u8>,
    pub diagnostic: Option<DiagnosticPrefix>,
}
