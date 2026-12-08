//! Bounded pagination.

use serde::Deserialize;
use ts_rs::TS;

/// Which slice of a result to load. The size is always bounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(from = "RawPageRequest")]
pub struct PageRequest {
    offset: u64,
    limit: u32,
}

impl PageRequest {
    /// Rows per page when none is chosen.
    pub const DEFAULT_LIMIT: u32 = 500;
    /// Largest page that can be requested.
    pub const MAX_LIMIT: u32 = 10_000;

    /// Creates a request, clamping `limit` to `1..=MAX_LIMIT`.
    pub fn new(offset: u64, limit: u32) -> Self {
        Self {
            offset,
            limit: limit.clamp(1, Self::MAX_LIMIT),
        }
    }

    /// Rows to skip.
    pub fn offset(self) -> u64 {
        self.offset
    }

    /// Maximum rows to return.
    pub fn limit(self) -> u32 {
        self.limit
    }
}

impl Default for PageRequest {
    fn default() -> Self {
        Self::new(0, Self::DEFAULT_LIMIT)
    }
}

// Deserialization goes through `new` so the interface cannot skip the limit.
#[derive(Deserialize)]
struct RawPageRequest {
    offset: u64,
    limit: u32,
}

impl From<RawPageRequest> for PageRequest {
    fn from(raw: RawPageRequest) -> Self {
        Self::new(raw.offset, raw.limit)
    }
}

#[cfg(test)]
mod tests {
    use super::PageRequest;

    #[test]
    fn limit_cannot_be_bypassed() {
        let page: PageRequest = serde_json::from_str(r#"{"offset":0,"limit":4000000000}"#).unwrap();
        assert_eq!(page.limit(), PageRequest::MAX_LIMIT);
        assert_eq!(PageRequest::new(0, 0).limit(), 1);
    }
}
