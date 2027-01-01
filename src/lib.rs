//! receptacle — a permissive notebook for an agent's mutable entity graph.
//!
//! The library is the whole engine: the binary in `src/main.rs` only routes a
//! command line and writes what this crate returns. A module is public only when the
//! binary or an integration test uses it.

#![forbid(unsafe_code)]
pub(crate) mod append;
pub(crate) mod census;
pub mod cli;
pub mod conventions;
pub mod declare;
pub mod dsl;
pub mod entity;
pub mod error;
pub(crate) mod fields;
pub(crate) mod help;
pub mod id;
pub(crate) mod input;
pub mod learn;
pub(crate) mod numeric;
pub(crate) mod order;
pub(crate) mod plain;
pub(crate) mod predicate;
pub(crate) mod relation;
pub mod render_markdown;
pub(crate) mod render_tsv;
pub(crate) mod replace;
pub(crate) mod search;
pub mod select;
pub mod spec;
pub mod store;
pub(crate) mod strict_json;
pub mod timestamp;
pub(crate) mod walk;
