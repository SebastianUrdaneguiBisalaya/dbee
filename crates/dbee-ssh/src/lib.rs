//! SSH tunnels to databases that are not directly reachable.
//!
//! Each database connection is a channel inside the SSH session, so no local
//! port is opened that other programs could use.
//!
//! Host keys are checked against a known hosts file of dbee. An unknown server
//! must be approved by its fingerprint, and a changed key is always refused.

mod tunnel;

pub use tunnel::SshTunnel;
