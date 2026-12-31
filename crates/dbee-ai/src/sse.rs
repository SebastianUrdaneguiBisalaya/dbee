//! Splits a stream of server-sent events into their data.

use dbee_core::{Error, Result};

// Far more than one event carries, so a broken stream cannot exhaust memory.
const MAX_EVENT_BYTES: usize = 8 * 1024 * 1024;

/// The data of the events, as their bytes arrive. Their names are ignored: the
/// data of every provider says what it is.
#[derive(Default)]
pub(crate) struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
}

impl Events {
    /// Adds `bytes` and returns the data of the events they complete.
    pub(crate) fn push(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>> {
        let mut complete = Vec::new();
        for &byte in bytes {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            if self.line.last() == Some(&b'\r') {
                self.line.pop();
            }
            if self.line.is_empty() {
                if !self.data.is_empty() {
                    complete.push(std::mem::take(&mut self.data));
                }
            } else if let Some(data) = self.line.strip_prefix(b"data:") {
                if !self.data.is_empty() {
                    self.data.push(b'\n');
                }
                self.data
                    .extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
            }
            self.line.clear();
        }
        if self.line.len() + self.data.len() > MAX_EVENT_BYTES {
            return Err(Error::AiFailed { status: None });
        }
        Ok(complete)
    }
}

#[cfg(test)]
mod tests {
    use super::Events;

    #[test]
    fn events_are_joined_wherever_they_were_cut() {
        let stream = "event: a\r\ndata: {\"é\":1}\r\n\r\n: ping\n\ndata:x\ndata: y\n\ndata: cut";
        for size in [1, 3, 200] {
            let mut events = Events::default();
            let found: Vec<_> = stream
                .as_bytes()
                .chunks(size)
                .flat_map(|chunk| events.push(chunk).unwrap())
                .map(|data| String::from_utf8(data).unwrap())
                .collect();
            assert_eq!(found, ["{\"é\":1}", "x\ny"], "{size}");
        }
    }
}
