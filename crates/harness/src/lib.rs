//! MAL-51 rung harness: the rung registry, deterministic challenge-case
//! derivation, and native-VM verification.

pub mod admit;
pub mod attempts;
pub mod challenge;
pub mod dispatch;
pub mod experiments;
pub mod fspath;
pub mod generate;
pub mod hashing;
pub mod ladder;
pub mod leaderboard;
pub mod registry;
pub mod site;
pub mod stats;
pub mod trace;
pub mod types;
pub mod verify;

pub use registry::{find_rung, load_registry};
pub use types::{ChallengeCase, Family, Rung, Transform};
pub use verify::{verify_rung, VerifyOutcome};
