//! Idempotency keys per connection and operation.

use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::util::{query_opt, sha256_hex, ts};
use rusqlite::params;
use serde::Serialize;

/// Outcome of looking up an idempotency key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyLookup {
    /// Key never used: run the operation and record it.
    New,
    /// Same key, same request: return the state of `result_ref`.
    Replay { result_ref: String },
}

/// Stable hash of a request body (JSON with sorted keys).
pub fn request_hash<T: Serialize + ?Sized>(request: &T) -> Result<String> {
    let value = serde_json::to_value(request)?;
    Ok(sha256_hex(serde_json::to_string(&value)?.as_bytes()))
}

/// Looks up a key; a reused key with a different request fails with `IdempotencyKeyReused`.
pub(crate) fn lookup(
    ctx: &Ctx<'_>,
    connection_id: &str,
    operation: &str,
    key: &str,
    hash: &str,
) -> Result<IdempotencyLookup> {
    let found: Option<(String, String)> = query_opt(
        ctx,
        "SELECT request_hash, result_ref FROM idempotency_keys
         WHERE connection_id = ?1 AND operation = ?2 AND key = ?3",
        params![connection_id, operation, key],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    match found {
        None => Ok(IdempotencyLookup::New),
        Some((h, _)) if h != hash => Err(CoreError::rule(Code::IdempotencyKeyReused)),
        Some((_, result_ref)) => Ok(IdempotencyLookup::Replay { result_ref }),
    }
}

/// Records the result of a keyed operation.
pub(crate) fn record(
    ctx: &Ctx<'_>,
    connection_id: &str,
    operation: &str,
    key: &str,
    hash: &str,
    result_ref: &str,
) -> Result<()> {
    ctx.execute(
        "INSERT INTO idempotency_keys (connection_id, operation, key, request_hash, result_ref, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![connection_id, operation, key, hash, result_ref, ts(ctx.now())],
    )?;
    Ok(())
}

impl Store {
    /// Looks up an idempotency key for operations implemented outside the core.
    pub fn idempotency_lookup(
        &self,
        connection_id: &str,
        operation: &str,
        key: &str,
        request_hash: &str,
    ) -> Result<IdempotencyLookup> {
        self.read(|ctx| lookup(ctx, connection_id, operation, key, request_hash))
    }

    /// Records an idempotency key for operations implemented outside the core.
    pub fn idempotency_record(
        &self,
        connection_id: &str,
        operation: &str,
        key: &str,
        request_hash: &str,
        result_ref: &str,
    ) -> Result<()> {
        self.write(|ctx| record(ctx, connection_id, operation, key, request_hash, result_ref))
    }
}
