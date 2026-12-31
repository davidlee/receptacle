//! receptacle — a permissive notebook for an agent's mutable entity graph.
//!
//! The library is the whole engine: the binary in `src/main.rs` only routes a
//! command line and writes what this crate returns. Each module is exposed here
//! by the phase that builds it.

#![forbid(unsafe_code)]
pub mod append;
pub mod census;
pub mod cli;
pub mod conventions;
pub mod declare;
pub mod dsl;
pub mod entity;
pub mod error;
pub mod fields;
pub mod id;
pub mod input;
pub mod learn;
pub mod numeric;
pub mod order;
pub mod plain;
pub mod predicate;
pub mod relation;
pub mod render_markdown;
pub mod render_tsv;
pub mod replace;
pub mod select;
pub mod spec;
pub mod store;
pub mod timestamp;
pub mod walk;
