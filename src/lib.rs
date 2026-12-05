//! Glyphlow labels the UI elements of the focused window with hint keys, so
//! they can be picked from the keyboard.
//!
//! `glyphlow` is the server: it owns the overlay, the event tap and the state
//! machine in [`AppEngine`]. `glyphlow-cli` is a thin client that sends it
//! [`AppSignal`]s over a Unix socket ([`ipc`]).
//!
//! The pieces it is built from, roughly bottom up:
//!
//! - [`util`] — frames, text measuring, selection and search: the pieces with no
//!   dependencies of their own.
//! - [`ax_element`] — reading the accessibility tree into elements of interest.
//! - [`config`] — what the user can configure, and the actions they can bind.
//! - [`signal`] / [`key_listener`] — keys turned into signals, and the protocol
//!   those signals travel on.
//! - [`user_interface`] — drawing hints, menus and the grid.
//! - [`app_engine`] — the state machine that ties them together.

pub mod action;
mod app_engine;
pub mod ax_element;
pub mod config;
pub mod ipc;
mod key_listener;
pub mod os_util;
pub mod signal;
pub(crate) mod user_interface;
pub mod util;

pub use app_engine::*;
pub use key_listener::*;
pub use signal::*;
