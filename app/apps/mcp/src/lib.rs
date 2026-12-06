//! Apply Nook MCP adapter (stdio), background generation service and installer.
//!
//! The binary `apply-nook-mcp` is a thin shell around these modules. Domain rules,
//! permissions and data filtering live in `apply_nook_core::agent`.

pub mod install;
pub mod logging;
pub mod server;
pub mod store_handle;
pub mod tools;
pub mod worker;

/// Version of this binary (also reported to the database heartbeat).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Environment variable with the connection token for `stdio`.
pub const TOKEN_ENV: &str = "APPLY_NOOK_MCP_TOKEN";
