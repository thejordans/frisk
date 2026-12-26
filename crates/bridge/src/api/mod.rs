//! Everything the Flutter app can call. Keep it thin: convert types and call
//! frisk_core; no rules here. `flutter_rust_bridge_codegen generate` (in app/)
//! turns these functions into Dart in app/lib/src/rust/.

pub mod about;
pub mod app;
pub mod peers;
pub mod training;
