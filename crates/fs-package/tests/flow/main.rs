//! The way from the admission to the shelf, with a fake fetch and a fake verifier: no network, nothing installed.

#[path = "../common/mod.rs"]
mod common;

mod check;
mod download;
mod fakes;
mod setup;
mod shelf;
