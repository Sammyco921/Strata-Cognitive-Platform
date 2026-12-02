//! # Phase M2 — Response Stream
//!
//! Buffered stream of RuntimeResponses for the GUI to consume.
//!
//! ## Responsibilities
//!
//! - Buffer runtime responses per session
//! - Provide FIFO polling per session
//! - Support incremental UI updates (future: typing simulation)
//!
//! ## Future
//!
//! In M3+, this will support streaming partial responses (token-by-token).
//! For now, it buffers complete responses.

use std::collections::VecDeque;

use crate::runtime::{RuntimeResponse, SessionId};

/// A buffered stream of runtime responses, keyed by session.
///
/// Each response is stored once and discarded on poll.
/// Responses from the same session are ordered FIFO.
#[derive(Debug)]
pub struct ResponseStream {
    /// Responses grouped by session, in FIFO order.
    buffers: std::collections::HashMap<SessionId, VecDeque<RuntimeResponse>>,
}

impl ResponseStream {
    pub fn new() -> Self {
        ResponseStream {
            buffers: std::collections::HashMap::new(),
        }
    }

    /// Push a response into the stream for the given session.
    pub fn push(&mut self, session_id: SessionId, response: RuntimeResponse) {
        self.buffers
            .entry(session_id)
            .or_insert_with(VecDeque::new)
            .push_back(response);
    }

    /// Poll the next response for a session, if any.
    pub fn poll(&mut self, session_id: &SessionId) -> Option<RuntimeResponse> {
        self.buffers
            .get_mut(session_id)
            .and_then(|queue| queue.pop_front())
    }

    /// Check if a session has pending responses.
    pub fn has_pending(&self, session_id: &SessionId) -> bool {
        self.buffers
            .get(session_id)
            .map(|queue| !queue.is_empty())
            .unwrap_or(false)
    }

    /// Return the number of pending responses across all sessions.
    pub fn total_pending(&self) -> usize {
        self.buffers.values().map(|q| q.len()).sum()
    }

    /// Clear all responses for a session.
    pub fn clear(&mut self, session_id: &SessionId) {
        self.buffers.remove(session_id);
    }

    /// Clear all responses for all sessions.
    pub fn clear_all(&mut self) {
        self.buffers.clear();
    }
}

impl Default for ResponseStream {
    fn default() -> Self {
        ResponseStream::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::RuntimeResponse;

    fn make_session(id: &str) -> SessionId {
        SessionId(id.to_string())
    }

    fn make_response(text: &str) -> RuntimeResponse {
        RuntimeResponse::Success {
            output: text.into(),
            event_ids: vec![],
        }
    }

    #[test]
    fn test_new_stream_is_empty() {
        let stream = ResponseStream::new();
        assert_eq!(stream.total_pending(), 0);
    }

    #[test]
    fn test_push_and_poll_fifo() {
        let mut stream = ResponseStream::new();
        let sid = make_session("s1");

        stream.push(sid.clone(), make_response("first"));
        stream.push(sid.clone(), make_response("second"));

        assert_eq!(stream.total_pending(), 2);

        let r1 = stream.poll(&sid);
        assert_eq!(r1, Some(make_response("first")));

        let r2 = stream.poll(&sid);
        assert_eq!(r2, Some(make_response("second")));

        assert_eq!(stream.total_pending(), 0);
    }

    #[test]
    fn test_poll_empty_returns_none() {
        let mut stream = ResponseStream::new();
        let sid = make_session("s1");
        assert!(stream.poll(&sid).is_none());
    }

    #[test]
    fn test_has_pending() {
        let mut stream = ResponseStream::new();
        let sid = make_session("s1");

        assert!(!stream.has_pending(&sid));

        stream.push(sid.clone(), make_response("hello"));
        assert!(stream.has_pending(&sid));

        stream.poll(&sid);
        assert!(!stream.has_pending(&sid));
    }

    #[test]
    fn test_sessions_are_independent() {
        let mut stream = ResponseStream::new();
        let s1 = make_session("s1");
        let s2 = make_session("s2");

        stream.push(s1.clone(), make_response("for s1"));
        stream.push(s2.clone(), make_response("for s2"));

        assert!(stream.has_pending(&s1));
        assert!(stream.has_pending(&s2));

        let r1 = stream.poll(&s1);
        assert_eq!(r1, Some(make_response("for s1")));
        assert!(!stream.has_pending(&s1));
        assert!(stream.has_pending(&s2));
    }

    #[test]
    fn test_clear_session() {
        let mut stream = ResponseStream::new();
        let s1 = make_session("s1");
        let s2 = make_session("s2");

        stream.push(s1.clone(), make_response("a"));
        stream.push(s2.clone(), make_response("b"));

        stream.clear(&s1);
        assert!(!stream.has_pending(&s1));
        assert!(stream.has_pending(&s2));
    }

    #[test]
    fn test_clear_all() {
        let mut stream = ResponseStream::new();
        stream.push(make_session("s1"), make_response("a"));
        stream.push(make_session("s2"), make_response("b"));

        stream.clear_all();
        assert_eq!(stream.total_pending(), 0);
    }
}
