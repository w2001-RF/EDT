//! Persistence layer.
//!
//! [`SqlStore`] implements every repository trait declared by the domain.
//! SeaORM generates the SQL by default; [`queries::QueryCatalog`] holds
//! hand-written queries, one variant per SQL dialect, for the hot paths.
//! Callers never see SQL.

mod annual;
pub mod entities;
pub mod migration;
pub mod queries;
mod school_data;
mod store;

pub use migration::Migrator;
pub use store::SqlStore;
