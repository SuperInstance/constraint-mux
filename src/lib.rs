//! # constraint-mux
//!
//! Serial port multiplexer with real-time consonance analysis.
//!
//! Provides harmonic lattice consonance scoring, a multiplexed serial protocol,
//! and a WebSocket dashboard for real-time visualization.

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;

pub mod consonance;
pub mod dashboard;
pub mod multiplexer;
pub mod protocol;
pub mod websocket;
