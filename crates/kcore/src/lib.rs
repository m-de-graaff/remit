//! Kernel logic that does not touch hardware, so it can be tested on the host
//! with `cargo test --package kcore`.

#![cfg_attr(not(test), no_std)]

pub mod frames;
pub mod time;
