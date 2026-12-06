//! Error type shared by every core service.

use std::fmt;

/// Stable, machine-readable codes for rule violations and invalid input.
///
/// The UI and the MCP adapter translate these codes; the core never returns
/// user-facing prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// A required field is empty (the `field` is in [`CoreError::Validation`]'s context).
    RequiredField,
    /// A value has an invalid format (date, month, URL…).
    InvalidFormat,
    /// `Closed` requires a close reason; other statuses must not carry one.
    CloseReasonRequired,
    /// Only the current step (first pending) can be marked as done.
    StepNotCurrent,
    /// Only the last done step can be unmarked.
    StepNotLastDone,
    /// Done steps cannot be removed.
    StepDoneCannotBeRemoved,
    /// Done steps cannot move and pending steps cannot move before a done step.
    StepInvalidOrder,
    /// A skill name or alias already exists (case-insensitive).
    SkillNameTaken,
    /// A resume draft needs at least one experience or project.
    DraftNeedsExperienceOrProject,
    /// The revision has no valid approval.
    RevisionNotApproved,
    /// The revision is not the current revision of its resume.
    RevisionNotCurrent,
    /// The revision was never approved nor generated, so nothing can be downloaded.
    NothingToGenerate,
    /// The operation is not allowed on an archived application.
    ApplicationArchived,
    /// The application is not archived.
    ApplicationNotArchived,
    /// The submission is not in a state that allows the operation.
    SubmissionInvalidState,
    /// The generation job is already terminal.
    JobTerminal,
    /// The notification was already resolved.
    NotificationResolved,
    /// The notification kind does not support the requested resolution.
    NotificationActionUnsupported,
    /// The intake request is no longer pending.
    IntakeNotPending,
    /// The duplicates presented to the person changed; present the choice again.
    IntakeDataChanged,
    /// The connection lacks a required scope (see `missing_scopes`).
    MissingScope,
    /// The MCP connection was revoked.
    ConnectionRevoked,
    /// The token does not match any connection.
    InvalidToken,
    /// An idempotency key was reused with a different request.
    IdempotencyKeyReused,
    /// Download blocked by the legibility rules.
    DownloadBlocked,
    /// The download intent is not in the expected state.
    DownloadInvalidState,
    /// The file hash does not match the generation.
    HashMismatch,
    /// The backup file is not a valid Apply Nook backup.
    BackupInvalid,
    /// The backup checksum does not match its content.
    BackupChecksumMismatch,
    /// The backup was written by a newer, unknown format or schema.
    BackupTooNew,
    /// The backup references records that do not exist.
    BackupBrokenReferences,
    /// The database swap failed during restore; the previous database is in use.
    RestoreSwapFailed,
    /// The draft cannot be discarded (approved or generated).
    DraftNotDiscardable,
    /// A revision reference string could not be parsed.
    InvalidRevisionReference,
    /// Language must be confirmed before this operation.
    LanguageUndetermined,
}

impl Code {
    /// The snake_case code string (same as the serde representation).
    pub fn as_str(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_str())
    }
}

/// Every error returned by `apply-nook-core`.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// The record does not exist (or is not visible to the caller).
    #[error("{entity} not found: {id}")]
    NotFound { entity: &'static str, id: String },
    /// Optimistic concurrency conflict: the record changed since `expected` was read.
    #[error("{entity} {id} changed (expected version {expected}, current {current})")]
    Conflict {
        entity: &'static str,
        id: String,
        expected: i64,
        current: i64,
    },
    /// Invalid input or a broken business rule. `field` names the offending input when relevant.
    #[error("validation failed: {code}{}", field.map(|f| format!(" ({f})")).unwrap_or_default())]
    Validation { code: Code, field: Option<&'static str> },
    /// A skill name or alias is already used by another skill (case-insensitive).
    #[error("name {name:?} already used by skill {existing_name:?}")]
    NameTaken {
        name: String,
        existing_id: String,
        existing_name: String,
    },
    /// The caller lacks a permission (MCP scope) or the connection is not valid.
    #[error("forbidden: {code}")]
    Forbidden { code: Code, missing_scopes: Vec<crate::mcp::Scope> },
    /// The database schema differs from the one this binary knows.
    #[error("database schema version {found} differs from expected {expected}")]
    SchemaMismatch { found: i64, expected: i64 },
    /// SQLite error.
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    /// File system error.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON (de)serialization error.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// The PDF helper could not be run or answered with an invalid response.
    #[error("pdf engine error: {0}")]
    Engine(String),
    /// Stored data could not be interpreted (unknown enum value, bad timestamp…).
    #[error("corrupt data: {0}")]
    Corrupt(String),
}

impl CoreError {
    /// Shorthand for [`CoreError::Validation`] without a field.
    pub fn rule(code: Code) -> Self {
        CoreError::Validation { code, field: None }
    }

    /// Shorthand for a required field error.
    pub fn required(field: &'static str) -> Self {
        CoreError::Validation {
            code: Code::RequiredField,
            field: Some(field),
        }
    }

    /// Shorthand for an invalid-format error.
    pub fn invalid(field: &'static str) -> Self {
        CoreError::Validation {
            code: Code::InvalidFormat,
            field: Some(field),
        }
    }

    /// Shorthand for [`CoreError::NotFound`].
    pub fn not_found(entity: &'static str, id: impl Into<String>) -> Self {
        CoreError::NotFound {
            entity,
            id: id.into(),
        }
    }

    /// Shorthand for [`CoreError::Forbidden`] without scope details.
    pub fn forbidden(code: Code) -> Self {
        CoreError::Forbidden {
            code,
            missing_scopes: Vec::new(),
        }
    }

    /// The validation code, when this is a validation error.
    pub fn code(&self) -> Option<Code> {
        match self {
            CoreError::Validation { code, .. } | CoreError::Forbidden { code, .. } => Some(*code),
            CoreError::NameTaken { .. } => Some(Code::SkillNameTaken),
            _ => None,
        }
    }
}

/// Result alias used across the crate.
pub type Result<T, E = CoreError> = std::result::Result<T, E>;
