//! The outside things changes reads: git and the files of a repository
//! (`git`), and the product schema a guide must fit (`guide_shape`).
//!
//! ```text
//! application::RepositoryReader <── git::GitRepositoryReader ──> git process, files
//! application::GuideShape       <── guide_shape::SchemaGuideShape ──> protocol/product/v1.json
//! ```
//!
//! An arrow from a port means "is implemented by"; the other arrows mean
//! "reads". The guide store lives with the channels store in
//! `nessa-conversation`, so backups and erasure carry it.
mod git;
mod guide_shape;

pub use git::GitRepositoryReader;
pub use guide_shape::{guide_input_schema, SchemaGuideShape};
