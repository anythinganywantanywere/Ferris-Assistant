//! Rebuild the crate when a migration is added or edited: `sqlx::migrate!`
//! embeds them at compile time, and a stale build makes the runtime complain
//! about a migration that exists on disk but not in the binary.
fn main() {
    println!("cargo:rerun-if-changed=../../migrations");
}
