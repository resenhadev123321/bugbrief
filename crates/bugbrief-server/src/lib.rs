pub mod ai;
pub mod access;
pub mod auth;
pub mod i18n;
pub mod icons;
pub mod mail;
pub mod routes;
pub mod storage;
pub mod twofa;
pub mod viewer;

pub use routes::{build_router, AppState};
pub use storage::LocalMediaStorage;
