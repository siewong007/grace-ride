#![forbid(unsafe_code)]
//! Pure-Rust computational core shared between the Grace Ride backend and WebAssembly bundles.

#[cfg(feature = "plan")]
pub mod arrange;
#[cfg(feature = "fare-sheet")]
pub mod fare_sheet;
#[cfg(feature = "plan")]
pub mod geo;
#[cfg(feature = "grokbot")]
pub mod grokbot;
#[cfg(feature = "media")]
pub mod media;
#[cfg(feature = "plan")]
pub mod order;
#[cfg(feature = "password-policy")]
pub mod password_policy;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "plan-diagram")]
pub mod plan_diagram;
#[cfg(any(feature = "qr", feature = "qr-gen"))]
pub mod qr;
#[cfg(feature = "receipt")]
pub mod receipt;
#[cfg(feature = "xlsx")]
pub mod xlsx;
