//! Timeout budgets for container engine subprocess commands.
//!
//! Every engine invocation must complete within its allotted budget so a
//! hung daemon cannot freeze the TUI. Budgets are expressed in milliseconds
//! and consumed by `super::local::run_cmd_with_timeout`.

/// Budget for listing containers, volumes, networks, and pods.
pub const LIST: u64 = 5_000;

/// Budget for collecting live container stats (`podman stats --no-stream`).
pub const STATS: u64 = 25_000;

/// Budget for listing images (larger payload than other lists).
pub const LIST_IMAGES: u64 = 10_000;

/// Budget for inspecting a single resource.
pub const INSPECT: u64 = 5_000;

/// Budget for fetching a bounded log snapshot.
pub const LOGS_SNAPSHOT: u64 = 10_000;

/// Budget for mutating actions (start, stop, restart, kill, remove).
pub const ACTION: u64 = 30_000;

/// Budget for running a container or creating a pod.
pub const RUN_OR_CREATE: u64 = 60_000;

/// Budget for pulling an image from a remote registry.
pub const PULL: u64 = 120_000;

/// Budget for pruning images.
pub const PRUNE: u64 = 60_000;

/// Budget for searching remote registries.
pub const SEARCH: u64 = 10_000;

/// Budget for tagging an image or fetching its layer history.
pub const TAG_HISTORY: u64 = 10_000;

/// Budget for writing registry configuration to disk.
pub const REGISTRIES_WRITE: u64 = 5_000;
