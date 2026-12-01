//! The Claude models the assistant offers, with Anthropic's prices and the
//! request features each one takes (ADR-017 Amendment 2; plan step C3).
//!
//! One table, so a new model or a price change is one edit. A model not in
//! the table gets the plain request (no fallbacks, no mid-conversation
//! system messages) and no cost estimate.
//!
//! Prices are Anthropic's list prices per million tokens, written in
//! thousandths of a dollar, so a cost in billionths of a dollar is a whole
//! number: `tokens × price` (a dollar per million tokens is a billionth of
//! a dollar per token, times 1,000). Sources: the Claude API reference
//! bundled with Claude Code 2.1.332 (`shared/models.md`,
//! `shared/model-migration.md`, `shared/prompt-caching.md`), read
//! 2026-11-30.

/// One rate card, in thousandths of a dollar per million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prices {
    /// Uncached input.
    pub input: u64,
    /// Output, thinking included.
    pub output: u64,
    /// A 5-minute cache write (1.25 times the input price).
    pub cache_write: u64,
    /// A cache read.
    pub cache_read: u64,
}

/// A model's entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// The API's model ID.
    pub id: &'static str,
    /// The name shown in the settings.
    pub name: &'static str,
    /// The price, or for a prompt up to the start of [`Model::long`].
    pub prices: Prices,
    /// A second rate card for longer prompts, and where it starts
    /// (Claude Haiku 5.5: above 100,000 input tokens).
    pub long: Option<(u64, Prices)>,
    /// Whether the API re-runs a declined request on another model
    /// (`fallbacks: "default"`, beta `server-side-fallback-2026-07-01`).
    pub fallbacks: bool,
    /// Whether the model takes `role: "system"` messages in the
    /// conversation (no beta header).
    pub system_messages: bool,
    /// Whether the settings offer it. The others are here for their
    /// prices only: a server-side fallback can answer with them.
    pub offered: bool,
}

impl Model {
    /// The rate card for a prompt of `prompt` input tokens (uncached,
    /// cache writes, and cache reads together).
    #[must_use]
    pub fn prices_for(&self, prompt: u64) -> Prices {
        match self.long {
            Some((from, long)) if prompt > from => long,
            _ => self.prices,
        }
    }
}

/// The default model (maintainer decision 2026-11-30).
pub const DEFAULT: &str = "claude-opus-5-5";

/// Every model the settings offer ([`Model::offered`]), the default
/// first, then the fallback targets priced for estimates.
pub const MODELS: &[Model] = &[
    Model {
        id: "claude-opus-5-5",
        name: "Claude Opus 5.5",
        prices: Prices {
            input: 4_000,
            output: 20_000,
            cache_write: 5_000,
            cache_read: 200,
        },
        long: None,
        fallbacks: true,
        system_messages: true,
        offered: true,
    },
    Model {
        id: "claude-sonnet-5-5",
        name: "Claude Sonnet 5.5",
        prices: Prices {
            input: 2_000,
            output: 10_000,
            cache_write: 2_500,
            cache_read: 100,
        },
        long: None,
        // The reference documents no server-side fallback for it: the
        // plain request.
        fallbacks: false,
        system_messages: true,
        offered: true,
    },
    Model {
        id: "claude-haiku-5-5",
        name: "Claude Haiku 5.5",
        prices: Prices {
            input: 100,
            output: 500,
            cache_write: 125,
            cache_read: 10,
        },
        long: Some((
            100_000,
            Prices {
                input: 500,
                output: 2_500,
                cache_write: 625,
                cache_read: 50,
            },
        )),
        // "There is no server-side fallback for this model."
        fallbacks: false,
        system_messages: true,
        offered: true,
    },
    // A fallback target of Claude Opus 5.5, priced so its answers have an
    // estimate. Claude Opus 4.8, the other documented target, is left out:
    // the reference gives no price for it, so its answers have none.
    Model {
        id: "claude-opus-5",
        name: "Claude Opus 5",
        prices: Prices {
            input: 5_000,
            output: 25_000,
            cache_write: 6_250,
            cache_read: 500,
        },
        long: None,
        fallbacks: false,
        system_messages: true,
        offered: false,
    },
];

/// The entry for `id`, if the table has it.
#[must_use]
pub fn find(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

/// Token counts from a response's `usage`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// Uncached input tokens.
    pub input: u64,
    /// Output tokens, thinking included.
    pub output: u64,
    /// Input tokens written to the cache.
    pub cache_write: u64,
    /// Input tokens read from the cache.
    pub cache_read: u64,
}

impl Usage {
    /// Adds another response's counts.
    pub fn add(&mut self, other: Self) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
    }
}

/// An estimated cost, in billionths of a dollar. An estimate: Anthropic's
/// bill is the truth (the settings and the panel say so).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cost(pub u64);

impl Cost {
    /// The cost in dollars, for display.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "a display value; exact below 2^53 billionths, about $9 million"
    )]
    pub fn dollars(self) -> f64 {
        self.0 as f64 / 1e9
    }

    /// Adds another cost.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// The estimated cost of one response, priced as the model that answered
/// (`response.model`, which names the fallback model when one served).
/// `None` for a model not in the table.
#[must_use]
pub fn estimate(model: &str, usage: Usage) -> Option<Cost> {
    let entry = find(model)?;
    let prompt = usage
        .input
        .saturating_add(usage.cache_write)
        .saturating_add(usage.cache_read);
    let p = entry.prices_for(prompt);
    let total = usage
        .input
        .saturating_mul(p.input)
        .saturating_add(usage.output.saturating_mul(p.output))
        .saturating_add(usage.cache_write.saturating_mul(p.cache_write))
        .saturating_add(usage.cache_read.saturating_mul(p.cache_read));
    Some(Cost(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_should_be_the_first_model_and_in_the_table() {
        assert_eq!(MODELS.first().map(|m| m.id), Some(DEFAULT));
        assert!(find(DEFAULT).is_some());
        assert!(find("claude-unknown").is_none());
    }

    #[test]
    fn a_cost_should_price_each_kind_of_token() {
        let usage = Usage {
            input: 1_000_000,
            output: 1_000_000,
            cache_write: 1_000_000,
            cache_read: 1_000_000,
        };
        // Opus 5.5: $4 + $20 + $5 + $0.20.
        let cost = estimate("claude-opus-5-5", usage).unwrap_or_default();
        assert_eq!(cost, Cost(29_200_000_000));
        assert!((cost.dollars() - 29.2).abs() < 1e-9);
    }

    #[test]
    fn a_long_haiku_prompt_should_use_the_second_rate_card() {
        let short = Usage {
            input: 100_000,
            output: 1_000,
            ..Usage::default()
        };
        let long = Usage {
            input: 100_001,
            output: 1_000,
            ..Usage::default()
        };
        // 100,000 × 100 + 1,000 × 500.
        assert_eq!(estimate("claude-haiku-5-5", short), Some(Cost(10_500_000)));
        // 100,001 × 500 + 1,000 × 2,500.
        assert_eq!(estimate("claude-haiku-5-5", long), Some(Cost(52_500_500)));
    }

    #[test]
    fn an_unknown_model_should_have_no_estimate() {
        assert_eq!(estimate("claude-unknown", Usage::default()), None);
    }
}
