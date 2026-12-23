//! Desktop app: Slint views and Rust ViewModels (roadmap phase 4).
//!
//! Two modes behind one `TimetableService` trait: standalone (application,
//! domain and persistence embedded, local SQLite, solver on this machine,
//! offline) and connected (the school's API). The ViewModel does not know
//! which one is active.

pub mod config;
pub mod import;
pub mod pdf;
pub mod service;
pub mod texts;
pub mod ui;
pub mod viewmodel;
