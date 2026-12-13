//! Download decision and the crash-safe download protocol (intent → temp file →
//! re-check under the write lock → atomic rename → final record → recovery).

use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::events::{self, EventData};
use crate::generation::{self, Generation, Verdict};
use crate::model::Origin;
use crate::str_enum;
use crate::util::{new_id, query_opt, query_vec, sha256_hex, ts, RowExt};
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Why a download is blocked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum BlockReason {
    /// This generation proved a relevant loss of text.
    LegibilityFailed,
    /// This revision or one it supersedes failed legibility; only a conclusive
    /// (legible) verification releases bytes.
    RequiresConclusiveVerification {
        failed_generation_id: String,
        failed_revision_number: u32,
    },
}

/// Whether the bytes of a generation may be saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum DownloadDecision {
    /// "Baixar PDF".
    Allowed,
    /// "Baixar PDF mesmo assim": analysis inconclusive.
    AllowedWithWarning,
    /// Download blocked; fix in a new revision.
    Blocked(BlockReason),
}

impl DownloadDecision {
    /// True unless blocked.
    pub fn allows(&self) -> bool {
        !matches!(self, DownloadDecision::Blocked(_))
    }
}

str_enum! {
    /// State of a download record.
    pub enum DownloadState {
        /// Recorded before writing the file.
        Intent => "intent",
        /// File saved and reference recorded.
        Completed => "completed",
        /// Cancelled or blocked before publishing.
        Cancelled => "cancelled",
    }
}

/// A download record (the PDF lives only at `path`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: String,
    pub application_id: String,
    pub generation_id: String,
    pub generation_number: u32,
    pub revision_number: u32,
    pub sha256: String,
    pub file_name: String,
    pub path: PathBuf,
    pub state: DownloadState,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

/// Result of [`Store::finalize_download`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum DownloadOutcome {
    /// Saved; the hash matches the generation shown.
    Saved { record: DownloadRecord },
    /// A failure was published while the dialog was open: nothing was written.
    Blocked { decision: DownloadDecision },
    /// The PDF was saved but the final record failed: recover with
    /// [`Store::recover_download_reference`].
    SavedReferencePending { intent_id: String, path: PathBuf },
}

/// Fault injection for tests of the download protocol.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default)]
pub struct DownloadFaults {
    /// Fail while writing the temporary file.
    pub fail_write: bool,
    /// Fail when recording the final reference (after the file was published).
    pub fail_final_record: bool,
}

/// Decision for a generation, considering failures of its revision and of every
/// earlier revision of the same resume (the ones it supersedes).
pub(crate) fn decision_in(ctx: &Ctx<'_>, generation: &Generation) -> Result<DownloadDecision> {
    if generation.verdict == Verdict::Failed {
        return Ok(DownloadDecision::Blocked(BlockReason::LegibilityFailed));
    }
    let failed = generation::list_chain(ctx, &generation.revision_id)?
        .into_iter()
        .find(|g| g.verdict == Verdict::Failed);
    Ok(match (generation.verdict, failed) {
        (Verdict::Legible, _) => DownloadDecision::Allowed,
        (_, Some(f)) => DownloadDecision::Blocked(BlockReason::RequiresConclusiveVerification {
            failed_generation_id: f.id,
            failed_revision_number: f.revision_number,
        }),
        (_, None) => DownloadDecision::AllowedWithWarning,
    })
}

fn map_download(row: &rusqlite::Row<'_>) -> Result<DownloadRecord> {
    Ok(DownloadRecord {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        generation_id: row.get("generation_id")?,
        generation_number: row.get("generation_number")?,
        revision_number: row.get("revision_number")?,
        sha256: row.get("sha256")?,
        file_name: row.get("file_name")?,
        path: PathBuf::from(row.get::<_, String>("path")?),
        state: row.get("state")?,
        created_at: row.ts("created_at")?,
        completed_at: row.ts_opt("completed_at")?,
    })
}

const SELECT: &str = "SELECT d.*, g.number AS generation_number, r.number AS revision_number
     FROM downloads d JOIN generations g ON g.id = d.generation_id
     JOIN resume_revisions r ON r.id = g.revision_id";

fn get(ctx: &Ctx<'_>, id: &str) -> Result<DownloadRecord> {
    query_opt(ctx, &format!("{SELECT} WHERE d.id = ?1"), [id], map_download)?
        .ok_or_else(|| CoreError::not_found("download", id))
}

pub(crate) fn list_for(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<DownloadRecord>> {
    query_vec(
        ctx,
        &format!("{SELECT} WHERE d.application_id = ?1 ORDER BY d.created_at DESC, d.rowid DESC"),
        [application_id],
        map_download,
    )
}

fn temp_path(record: &DownloadRecord) -> PathBuf {
    let dir = record.path.parent().map(Path::to_path_buf).unwrap_or_default();
    dir.join(format!(".{}.{}.part", record.file_name, record.id))
}

fn write_temp(path: &Path, bytes: &[u8], fail: bool) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    if fail {
        return Err(std::io::Error::other("simulated write failure"));
    }
    f.write_all(bytes)?;
    f.sync_all()
}

fn complete_in(ctx: &Ctx<'_>, record: &DownloadRecord, path: &Path) -> Result<DownloadRecord> {
    let file_name = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| record.file_name.clone());
    ctx.execute(
        "UPDATE downloads SET state = 'completed', path = ?2, file_name = ?3, completed_at = ?4 WHERE id = ?1",
        params![record.id, path.to_string_lossy(), file_name, ts(ctx.now())],
    )?;
    events::record(
        ctx,
        &record.application_id,
        &Origin::Ui,
        &EventData::PdfDownloaded {
            generation_id: record.generation_id.clone(),
            download_id: record.id.clone(),
            file_name,
        },
    )?;
    get(ctx, &record.id)
}

impl Store {
    /// Download decision for the bytes of a generation.
    pub fn download_decision(&self, generation_id: &str) -> Result<DownloadDecision> {
        self.read(|ctx| decision_in(ctx, &generation::get(ctx, generation_id)?))
    }

    /// Records the download intent (generation + hash + destination) before writing.
    /// Fails with `DownloadBlocked` when the decision blocks the bytes.
    pub fn begin_download(&self, generation_id: &str, destination: &Path) -> Result<DownloadRecord> {
        let file_name = destination
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .ok_or_else(|| CoreError::invalid("destination"))?;
        self.write(|ctx| {
            let generation = generation::get(ctx, generation_id)?;
            if !decision_in(ctx, &generation)?.allows() {
                return Err(CoreError::rule(Code::DownloadBlocked));
            }
            let id = new_id();
            ctx.execute(
                "INSERT INTO downloads (id, application_id, generation_id, sha256, file_name, path, state, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'intent', ?7)",
                params![
                    id,
                    generation.application_id,
                    generation.id,
                    generation.sha256,
                    file_name,
                    destination.to_string_lossy(),
                    ts(ctx.now())
                ],
            )?;
            get(ctx, &id)
        })
    }

    /// Writes `bytes` to a temporary file next to the destination, re-checks the
    /// decision under the write lock (so a failure published meanwhile wins), renames
    /// atomically and records the reference. A write failure leaves any previous file
    /// at the destination untouched and the intent open for a retry.
    pub fn finalize_download(&self, intent_id: &str, bytes: &[u8]) -> Result<DownloadOutcome> {
        self.finalize_download_with_faults(intent_id, bytes, DownloadFaults::default())
    }

    #[doc(hidden)]
    pub fn finalize_download_with_faults(
        &self,
        intent_id: &str,
        bytes: &[u8],
        faults: DownloadFaults,
    ) -> Result<DownloadOutcome> {
        let record = self.read(|ctx| get(ctx, intent_id))?;
        if record.state != DownloadState::Intent {
            return Err(CoreError::rule(Code::DownloadInvalidState));
        }
        if sha256_hex(bytes) != record.sha256 {
            return Err(CoreError::rule(Code::HashMismatch));
        }
        let temp = temp_path(&record);
        if let Err(e) = write_temp(&temp, bytes, faults.fail_write) {
            let _ = std::fs::remove_file(&temp);
            return Err(e.into());
        }
        let published = self.write(|ctx| {
            let generation = generation::get(ctx, &record.generation_id)?;
            let decision = decision_in(ctx, &generation)?;
            if !decision.allows() {
                ctx.execute("UPDATE downloads SET state = 'cancelled' WHERE id = ?1", [intent_id])?;
                return Ok(Some(decision));
            }
            std::fs::rename(&temp, &record.path)?;
            Ok(None)
        });
        match published {
            Ok(Some(decision)) => {
                let _ = std::fs::remove_file(&temp);
                return Ok(DownloadOutcome::Blocked { decision });
            }
            Ok(None) => {}
            Err(e) => {
                let _ = std::fs::remove_file(&temp);
                return Err(e);
            }
        }
        let finished = if faults.fail_final_record {
            Err(CoreError::Io(std::io::Error::other("simulated record failure")))
        } else {
            self.write(|ctx| complete_in(ctx, &record, &record.path))
        };
        Ok(match finished {
            Ok(record) => DownloadOutcome::Saved { record },
            Err(_) => DownloadOutcome::SavedReferencePending {
                intent_id: intent_id.to_owned(),
                path: record.path.clone(),
            },
        })
    }

    /// "Selecionar o arquivo salvo": verifies the file hash against the intent and
    /// completes the reference without generating another PDF.
    pub fn recover_download_reference(&self, intent_id: &str, file_path: &Path) -> Result<DownloadRecord> {
        let record = self.read(|ctx| get(ctx, intent_id))?;
        if record.state == DownloadState::Completed {
            return Ok(record);
        }
        let bytes = std::fs::read(file_path)?;
        if sha256_hex(&bytes) != record.sha256 {
            return Err(CoreError::rule(Code::HashMismatch));
        }
        let _ = std::fs::remove_file(temp_path(&record));
        self.write(|ctx| complete_in(ctx, &record, file_path))
    }

    /// The person cancelled the save dialog after the intent was recorded.
    pub fn cancel_download(&self, intent_id: &str) -> Result<()> {
        self.write(|ctx| {
            let record = get(ctx, intent_id)?;
            let _ = std::fs::remove_file(temp_path(&record));
            ctx.execute(
                "UPDATE downloads SET state = 'cancelled' WHERE id = ?1 AND state = 'intent'",
                [intent_id],
            )?;
            Ok(())
        })
    }

    /// Download records of an application, newest first.
    pub fn list_downloads(&self, application_id: &str) -> Result<Vec<DownloadRecord>> {
        self.read(|ctx| list_for(ctx, application_id))
    }

    /// Intents that never completed (references pending recovery).
    pub fn pending_download_references(&self) -> Result<Vec<DownloadRecord>> {
        self.read(|ctx| {
            query_vec(
                ctx,
                &format!("{SELECT} WHERE d.state = 'intent' ORDER BY d.created_at DESC, d.rowid DESC"),
                [],
                map_download,
            )
        })
    }
}
