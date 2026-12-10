//! Shared plumbing for the services: a hand-written JSON reader and writer
//! and a minimal HTTP/1.1 server. Standard library only.
//!
//! This is a skeleton. It covers what the services will need first
//! (small JSON bodies over plain HTTP on localhost) and nothing more.

pub mod http;
pub mod json;
