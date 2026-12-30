//! The way from the admission to the shelf, with a fake fetch and a test signature check: no network, nothing installed.

#[path = "../common/mod.rs"]
mod common;

#[path = "../keys/mod.rs"]
mod keys;

mod check;
mod download;
mod fakes;
mod setup;
mod shelf;
