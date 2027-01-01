//! Tracks which client requests still await a daemon reply, from newline-delimited JSON-RPC.

use serde_json::Value;

/// Ids of client requests not yet answered, fed raw stream chunks from both directions.
#[derive(Default)]
pub struct Pending {
    ids: Vec<Value>,
    from_client: Vec<u8>,
    from_daemon: Vec<u8>,
}

impl Pending {
    /// Feeds a raw chunk the client sent; every complete message with both `method` and `id`
    /// (a request) adds its id unless already tracked. Partial lines are buffered.
    ///
    /// # Arguments
    /// * `chunk` - Bytes just forwarded from stdin to the daemon; may split or hold several lines.
    pub fn client_sent(&mut self, chunk: &[u8]) {
        frames(&mut self.from_client, chunk, |msg| {
            if msg.get("method").is_some()
                && let Some(id) = msg.get("id")
                && !self.ids.contains(id)
            {
                self.ids.push(id.clone());
            }
        });
    }

    /// Feeds a raw chunk the daemon sent; every complete reply (an `id` with `result` or
    /// `error` and no `method`) stops tracking that id. Partial lines are buffered.
    ///
    /// # Arguments
    /// * `chunk` - Bytes just forwarded from the daemon to stdout.
    pub fn daemon_sent(&mut self, chunk: &[u8]) {
        frames(&mut self.from_daemon, chunk, |msg| {
            let is_reply = msg.get("method").is_none() && (msg.get("result").is_some() || msg.get("error").is_some());
            if let (true, Some(id)) = (is_reply, msg.get("id")) {
                self.ids.retain(|p| p != id);
            }
        });
    }

    /// Reports whether no forwarded request is still awaiting its reply.
    ///
    /// # Returns
    /// `true` when every tracked request has been answered.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

/// Scans only new bytes, buffering split lines and delivering complete messages in order.
/// Malformed lines are ignored and batches are flattened one level.
fn frames(buf: &mut Vec<u8>, chunk: &[u8], mut visit: impl FnMut(Value)) {
    for part in chunk.split_inclusive(|&b| b == b'\n') {
        if !part.ends_with(b"\n") {
            buf.extend_from_slice(part);
            break;
        }
        let line = if buf.is_empty() {
            part
        } else {
            buf.extend_from_slice(part);
            buf.as_slice()
        };
        match serde_json::from_slice(line) {
            Ok(Value::Array(batch)) => batch.into_iter().for_each(&mut visit),
            Ok(one) => visit(one),
            Err(_) => {}
        }
        buf.clear();
    }
}

#[cfg(test)]
mod tests;
