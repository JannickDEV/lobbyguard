//! lobbyguard: a session firewall for GTA Online (Legacy, PC).
//!
//! It works purely at the network level through the WinDivert driver: GTA's
//! peer-to-peer UDP traffic (port 6672 by default) is checked against the
//! current mode and either re-injected unchanged or dropped. The game process
//! is never opened, read or modified.
//!
//! Everything lives in this library so `cargo test` runs without elevation;
//! only the `lobbyguard` binary carries the administrator manifest.

#[cfg(not(windows))]
compile_error!("lobbyguard only runs on Windows (it uses the WinDivert driver).");

pub mod bundled;
pub mod cidr;
pub mod config;
#[cfg(feature = "demo")]
pub mod demo;
pub mod engine;
pub mod gui;
pub mod packet;
pub mod policy;
pub mod ranges;
pub mod state;
pub mod theme;
pub mod windivert;
