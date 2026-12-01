//! Server-sent events, as the Messages API streams them, with caps on a
//! line, an event, and the whole response (plan step C3). The input is
//! from the network: every size is bounded, and malformed input is an
//! error, never a panic (a fuzz target, `fuzz/fuzz_targets/claude_sse.rs`).
//!
//! The format (WHATWG HTML, "Server-sent events"): lines end in LF, CR, or
//! CRLF; `event:` names the event, `data:` lines are joined with LF, a
//! blank line ends the event, a line starting with `:` is a comment. Other
//! fields (`id`, `retry`) are ignored.

/// The caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    /// The longest line, in bytes.
    pub line: usize,
    /// The largest event's data, in bytes.
    pub event: usize,
    /// The whole response, in bytes.
    pub response: usize,
}

impl Caps {
    /// The client's caps: a line or an event up to 4 MiB (a large tool
    /// input arrives in many small deltas, so no single event comes
    /// near), a response up to 64 MiB.
    pub const CLIENT: Self = Self {
        line: 4 << 20,
        event: 4 << 20,
        response: 64 << 20,
    };
}

/// One event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Its `event:` name; empty when none was given.
    pub name: String,
    /// Its `data:` lines, joined with LF.
    pub data: String,
}

/// Why the stream could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SseError {
    /// A line longer than the cap.
    #[error("a stream line is too long")]
    Line,
    /// An event larger than the cap.
    #[error("a stream event is too large")]
    Event,
    /// A response larger than the cap.
    #[error("the response is too large")]
    Response,
    /// A line that is not UTF-8.
    #[error("the stream is not UTF-8")]
    Utf8,
}

/// The parser: feed it bytes as they arrive, take the finished events.
#[derive(Debug)]
pub struct Parser {
    caps: Caps,
    line: Vec<u8>,
    /// The last byte fed was a CR, so a following LF ends nothing.
    after_cr: bool,
    name: String,
    data: String,
    has_data: bool,
    total: usize,
}

impl Parser {
    /// A parser with `caps`.
    #[must_use]
    pub const fn new(caps: Caps) -> Self {
        Self {
            caps,
            line: Vec::new(),
            after_cr: false,
            name: String::new(),
            data: String::new(),
            has_data: false,
            total: 0,
        }
    }

    /// Reads `bytes`, appending each event they finish to `out`.
    ///
    /// # Errors
    /// [`SseError`]: a cap passed or a line that is not UTF-8. The parser
    /// is then spent; its events so far stay in `out`.
    pub fn feed(&mut self, bytes: &[u8], out: &mut Vec<Event>) -> Result<(), SseError> {
        self.total = self.total.saturating_add(bytes.len());
        if self.total > self.caps.response {
            return Err(SseError::Response);
        }
        for &b in bytes {
            match b {
                b'\n' if self.after_cr => self.after_cr = false,
                b'\n' | b'\r' => {
                    self.after_cr = b == b'\r';
                    self.end_line(out)?;
                }
                _ => {
                    self.after_cr = false;
                    if self.line.len() >= self.caps.line {
                        return Err(SseError::Line);
                    }
                    self.line.push(b);
                }
            }
        }
        Ok(())
    }

    /// Ends the stream: an event without its blank line is dropped, as the
    /// format says (the Messages API always ends its events).
    #[must_use]
    pub fn finish(self) -> bool {
        self.line.is_empty() && !self.has_data
    }

    fn end_line(&mut self, out: &mut Vec<Event>) -> Result<(), SseError> {
        let line = std::mem::take(&mut self.line);
        if line.is_empty() {
            if self.has_data {
                out.push(Event {
                    name: std::mem::take(&mut self.name),
                    data: std::mem::take(&mut self.data),
                });
            } else {
                self.name.clear();
            }
            self.has_data = false;
            return Ok(());
        }
        let line = String::from_utf8(line).map_err(|_| SseError::Utf8)?;
        if line.starts_with(':') {
            return Ok(());
        }
        let (field, value) = line.split_once(':').map_or((line.as_str(), ""), |(f, v)| {
            (f, v.strip_prefix(' ').unwrap_or(v))
        });
        match field {
            "event" => {
                self.name.clear();
                self.name.push_str(value);
            }
            "data" => {
                let extra = value.len() + usize::from(self.has_data);
                if self.data.len().saturating_add(extra) > self.caps.event {
                    return Err(SseError::Event);
                }
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(input: &[u8], caps: Caps) -> (Vec<Event>, Result<(), SseError>) {
        let mut parser = Parser::new(caps);
        let mut out = Vec::new();
        let result = parser.feed(input, &mut out);
        (out, result)
    }

    #[test]
    fn events_should_be_read_whatever_the_line_ends() {
        let input = b"event: ping\ndata: {}\n\nevent: a\r\ndata: 1\r\ndata: 2\r\n\r\n: comment\rdata: x\r\r";
        let (events, result) = parse(input, Caps::CLIENT);
        assert_eq!(result, Ok(()));
        assert_eq!(
            events,
            vec![
                Event {
                    name: "ping".into(),
                    data: "{}".into()
                },
                Event {
                    name: "a".into(),
                    data: "1\n2".into()
                },
                Event {
                    name: String::new(),
                    data: "x".into()
                },
            ]
        );
    }

    #[test]
    fn bytes_split_anywhere_should_give_the_same_events() {
        let input = b"event: message_start\r\ndata: {\"a\":1}\r\n\r\nevent: x\ndata:y\n\n";
        let (whole, _) = parse(input, Caps::CLIENT);
        for cut in 0..input.len() {
            let mut parser = Parser::new(Caps::CLIENT);
            let mut out = Vec::new();
            let (a, b) = input.split_at(cut);
            assert_eq!(parser.feed(a, &mut out), Ok(()));
            assert_eq!(parser.feed(b, &mut out), Ok(()));
            assert_eq!(out, whole, "cut at {cut}");
            assert!(parser.finish());
        }
    }

    #[test]
    fn every_cap_should_hold() {
        let caps = Caps {
            line: 12,
            event: 6,
            response: 40,
        };
        assert_eq!(parse(b"data: 123456789\n", caps).1, Err(SseError::Line));
        assert_eq!(
            parse(b"data: 1234\ndata: 12\n\n", caps).1,
            Err(SseError::Event)
        );
        assert_eq!(parse(&[b'\n'; 41], caps).1, Err(SseError::Response));
        assert_eq!(parse(b"data: \xff\n", caps).1, Err(SseError::Utf8));
    }

    #[test]
    fn an_unfinished_event_should_be_reported_by_finish() {
        let mut parser = Parser::new(Caps::CLIENT);
        let mut out = Vec::new();
        assert_eq!(parser.feed(b"data: x\n", &mut out), Ok(()));
        assert!(out.is_empty());
        assert!(!parser.finish());
    }
}
