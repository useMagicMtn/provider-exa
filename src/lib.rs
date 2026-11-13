//! Exa web search with ranked sources and query-relevant excerpts.

mod search;

pub use search::ExaProvider;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
