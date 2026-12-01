//! The assistant's stream reader (ADR-017 Amendment 2, plan step C3): the
//! capped SSE parser and the message builder on network bytes. The input
//! is `<split: u16 LE><stream>`: the stream is fed in two parts, cut at
//! `split`, as chunks arrive (`fuzz/seed.sh`).
#![no_main]

use libfuzzer_sys::fuzz_target;
use loom_integrations::claude::message::Builder;
use loom_integrations::claude::sse::{Caps, Parser};

fuzz_target!(|data: &[u8]| {
    let Some((split, stream)) = data.split_first_chunk::<2>() else {
        return;
    };
    let at = usize::from(u16::from_le_bytes(*split)).min(stream.len());
    let (first, second) = stream.split_at(at);
    // Small caps, so the fuzzer reaches them.
    let mut parser = Parser::new(Caps {
        line: 4096,
        event: 8192,
        response: 65536,
    });
    let mut events = Vec::new();
    let mut builder = Builder::new();
    let mut ignore = |_: loom_integrations::claude::message::Progress<'_>| {};
    for part in [first, second] {
        if parser.feed(part, &mut events).is_err() {
            return;
        }
        for event in events.drain(..) {
            if builder.apply(&event, &mut ignore).is_err() {
                return;
            }
        }
    }
    let _ = parser.finish();
    let _ = builder.finish();
});
