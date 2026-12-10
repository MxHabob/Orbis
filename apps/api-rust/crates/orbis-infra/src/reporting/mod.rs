//! Unified, modular reporting, extraction, and rendering engine.

pub mod extractors;
pub mod render_pipeline;
pub mod scope_resolver;

pub use render_pipeline::{RenderedOutput, SheetArtifact, render_artifacts, sanitize_path_segment};
pub use scope_resolver::DbScopeResolver;
