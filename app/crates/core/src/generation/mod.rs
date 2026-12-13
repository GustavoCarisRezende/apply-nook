//! PDF generations: the shared "record a generation" step (coverage, historical flag,
//! presumed submission), the synchronous desktop path and the background queue.

pub mod queue;

pub use queue::{
    CancelOutcome, CancelReason, GenerationJob, JobFailure, JobReply, JobStage, JobState, LeasedJob,
    ProcessOutcome, PublishOutcome, DEFAULT_LEASE_SECS,
};
pub(crate) use queue::{cancel_jobs_where, enqueue_in};

use crate::applications::{self, Application};
use crate::db::{Ctx, Store};
use crate::descriptions;
use crate::downloads::{self, DownloadDecision};
use crate::error::{CoreError, Result};
use crate::events::{self, EventData};
use crate::model::{Lang, Origin};
use crate::pdf_engine::PdfEngine;
use crate::profile;
use crate::resumes::{self, assist, ApprovalInfo, Revision};
use crate::str_enum;
use crate::submissions::{self, Submission};
use crate::util::{new_id, query_opt, query_vec, to_json, ts, RowExt};
use apply_nook_ats as ats;
use apply_nook_pdf_model::{
    ResumeDoc,
    EngineVersions, Extraction, FailureStage, GenerateOutcome, LegibilityReport, LegibilityVerdict,
};
use base64::Engine as _;
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

str_enum! {
    /// Legibility verdict of a generation.
    pub enum Verdict {
        Legible => "legible",
        Inconclusive => "inconclusive",
        Failed => "failed",
    }
}

impl From<LegibilityVerdict> for Verdict {
    fn from(v: LegibilityVerdict) -> Self {
        match v {
            LegibilityVerdict::Legible => Verdict::Legible,
            LegibilityVerdict::Inconclusive => Verdict::Inconclusive,
            LegibilityVerdict::Failed => Verdict::Failed,
        }
    }
}

/// Why the job coverage is unavailable for a generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum CoverageUnavailable {
    NoDescription,
    LanguageUndetermined,
    LanguageMismatch { job: Lang, resume: Lang },
    /// The text could not be extracted (inconclusive analysis).
    ExtractionUnavailable,
}

/// Job coverage of a generation (findings per requirement, no overall score).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Coverage {
    Available { lang: Lang, findings: Vec<ats::Finding> },
    Unavailable(CoverageUnavailable),
}

/// A generated PDF (bytes are never stored; only metadata and analysis).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Generation {
    pub id: String,
    pub application_id: String,
    pub resume_id: String,
    pub revision_id: String,
    pub revision_number: u32,
    pub approval_id: String,
    /// 1, 2, 3… per resume.
    pub number: u32,
    pub description_id: Option<String>,
    pub description_number: Option<u32>,
    pub sha256: String,
    pub pages: u32,
    pub versions: EngineVersions,
    pub legibility: LegibilityReport,
    pub verdict: Verdict,
    pub coverage: Coverage,
    /// The revision was no longer current (or the application archived) at publication.
    pub historical: bool,
    /// Produced by the background service (bytes were released).
    pub background: bool,
    pub job_id: Option<String>,
    pub origin: Origin,
    pub created_at: DateTime<Utc>,
}

/// Result of the synchronous desktop generation.
#[derive(Debug, Clone, PartialEq)]
pub enum ManualGeneration {
    /// PDF generated and recorded; `bytes` are kept in memory for the download.
    Ready {
        generation: Generation,
        bytes: Vec<u8>,
        decision: DownloadDecision,
        presumed: Option<Submission>,
    },
    /// No PDF ("Falha ao gerar"): retry is possible; the version stays approved.
    RenderFailed {
        stage: Option<FailureStage>,
        message: String,
    },
}

fn map_generation(row: &rusqlite::Row<'_>) -> Result<Generation> {
    Ok(Generation {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        resume_id: row.get("resume_id")?,
        revision_id: row.get("revision_id")?,
        revision_number: row.get("revision_number")?,
        approval_id: row.get("approval_id")?,
        number: row.get("number")?,
        description_id: row.get("description_id")?,
        description_number: row.get("description_number")?,
        sha256: row.get("sha256")?,
        pages: row.get("pages")?,
        versions: row.json("versions")?,
        legibility: row.json("legibility")?,
        verdict: row.get("verdict")?,
        coverage: row.json("coverage")?,
        historical: row.flag("historical")?,
        background: row.flag("background")?,
        job_id: row.get("job_id")?,
        origin: row.json("origin")?,
        created_at: row.ts("created_at")?,
    })
}

const SELECT: &str = "SELECT g.*, r.number AS revision_number, d.number AS description_number
     FROM generations g
     JOIN resume_revisions r ON r.id = g.revision_id
     LEFT JOIN descriptions d ON d.id = g.description_id";

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Generation> {
    query_opt(ctx, &format!("{SELECT} WHERE g.id = ?1"), [id], map_generation)?
        .ok_or_else(|| CoreError::not_found("generation", id))
}

pub(crate) fn list_for_application(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Generation>> {
    query_vec(
        ctx,
        &format!("{SELECT} WHERE g.application_id = ?1 ORDER BY g.number DESC"),
        [application_id],
        map_generation,
    )
}

/// Generations of a revision and of every earlier revision of the same resume.
pub(crate) fn list_chain(ctx: &Ctx<'_>, revision_id: &str) -> Result<Vec<Generation>> {
    query_vec(
        ctx,
        &format!(
            "{SELECT} WHERE g.resume_id = (SELECT resume_id FROM resume_revisions WHERE id = ?1)
               AND r.number <= (SELECT number FROM resume_revisions WHERE id = ?1)
             ORDER BY g.number"
        ),
        [revision_id],
        map_generation,
    )
}

/// Computes the coverage of a generation with the comparator.
pub(crate) fn compute_coverage(
    ctx: &Ctx<'_>,
    description_id: Option<&str>,
    resume_lang: Lang,
    doc: &ResumeDoc,
    extraction: &Extraction,
    legibility: &LegibilityReport,
) -> Result<Coverage> {
    let desc = description_id.map(|id| descriptions::get(ctx, id)).transpose()?;
    let lang = match assist::comparison_lang(desc.as_ref(), resume_lang) {
        Ok(l) => l,
        Err(assist::ComparisonUnavailable::NoDescription) => {
            return Ok(Coverage::Unavailable(CoverageUnavailable::NoDescription))
        }
        Err(assist::ComparisonUnavailable::LanguageUndetermined) => {
            return Ok(Coverage::Unavailable(CoverageUnavailable::LanguageUndetermined))
        }
        Err(assist::ComparisonUnavailable::LanguageMismatch { job, resume }) => {
            return Ok(Coverage::Unavailable(CoverageUnavailable::LanguageMismatch { job, resume }))
        }
    };
    let Extraction::Ok { text } = extraction else {
        return Ok(Coverage::Unavailable(CoverageUnavailable::ExtractionUnavailable));
    };
    let desc = desc.expect("checked");
    let profile = profile::load(ctx)?;
    let vocab = ats::merge_vocab(&profile.vocab());
    let requirements = ats::extract_requirements(&crate::markdown::unformatted(&desc.text), lang.to_ats(), &vocab);
    let profile_skills = profile.skill_names();
    let described = assist::described_skills(doc, &vocab, lang);
    let findings = ats::compare(&ats::CompareInput {
        requirements: &requirements,
        pdf_text: text,
        lang: lang.to_ats(),
        vocab: &vocab,
        lost_fragments: &legibility.lost_fragments,
        profile_skills: &profile_skills,
        described_skills: Some(&described),
    });
    Ok(Coverage::Available { lang, findings })
}

/// The generated PDF as returned by the engine.
pub(crate) struct Rendered {
    pub sha256: String,
    pub pages: u32,
    pub versions: EngineVersions,
    pub extraction: Extraction,
    pub legibility: LegibilityReport,
}

/// Splits an engine outcome into bytes + metadata, verifying the hash.
pub(crate) fn decode(outcome: GenerateOutcome) -> Result<std::result::Result<(Vec<u8>, Rendered), (Option<FailureStage>, String)>> {
    match outcome {
        GenerateOutcome::Failed { stage, message } => Ok(Err((Some(stage), message))),
        GenerateOutcome::Generated {
            pdf_base64,
            sha256,
            pages,
            versions,
            extraction,
            legibility,
        } => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(pdf_base64.as_bytes())
                .map_err(|e| CoreError::Engine(format!("invalid pdf base64: {e}")))?;
            let actual = crate::util::sha256_hex(&bytes);
            if actual != sha256.to_lowercase() {
                return Err(CoreError::Engine("pdf hash mismatch".into()));
            }
            Ok(Ok((
                bytes,
                Rendered {
                    sha256: actual,
                    pages,
                    versions,
                    extraction,
                    legibility,
                },
            )))
        }
    }
}

/// Inputs of [`record`].
pub(crate) struct RecordInput<'a> {
    pub revision: &'a Revision,
    pub approval: &'a ApprovalInfo,
    pub rendered: Rendered,
    pub origin: &'a Origin,
    pub background: bool,
    pub job_id: Option<&'a str>,
}

fn is_presumption_eligible(app: &Application, historical: bool, decision: &DownloadDecision) -> bool {
    !historical && app.status.is_open() && !matches!(decision, DownloadDecision::Blocked { .. })
}

/// Records a generation and applies the presumed-submission rule, in the caller's
/// transaction. Returns the generation and the presumption created, if any.
pub(crate) fn record(ctx: &Ctx<'_>, input: RecordInput<'_>) -> Result<(Generation, Option<Submission>)> {
    let rev = resumes::get(ctx, &input.revision.id)?;
    let app = applications::get(ctx, &rev.application_id)?;
    let current = rev.is_current() && rev.approval.as_ref().map(|a| a.id.as_str()) == Some(input.approval.id.as_str());
    let historical = !current || app.archived_at.is_some();
    let coverage = compute_coverage(
        ctx,
        input.approval.description_id.as_deref(),
        input.approval.lang,
        &resumes::build_doc(&resumes::approval(ctx, &input.approval.id)?.snapshot, input.approval.lang),
        &input.rendered.extraction,
        &input.rendered.legibility,
    )?;
    let number: u32 = ctx.query_row(
        "SELECT COALESCE(MAX(number), 0) + 1 FROM generations WHERE resume_id = ?1",
        [&rev.resume_id],
        |r| r.get(0),
    )?;
    let verdict = Verdict::from(input.rendered.legibility.verdict);
    let id = new_id();
    ctx.execute(
        "INSERT INTO generations (id, application_id, resume_id, revision_id, approval_id, number,
             description_id, sha256, pages, versions, legibility, verdict, coverage, historical,
             background, job_id, origin, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            id,
            rev.application_id,
            rev.resume_id,
            rev.id,
            input.approval.id,
            number,
            input.approval.description_id,
            input.rendered.sha256,
            input.rendered.pages,
            to_json(&input.rendered.versions)?,
            to_json(&input.rendered.legibility)?,
            verdict,
            to_json(&coverage)?,
            historical,
            input.background,
            input.job_id,
            to_json(input.origin)?,
            ts(ctx.now())
        ],
    )?;
    applications::touch(ctx, &app.id)?;
    events::record(
        ctx,
        &app.id,
        input.origin,
        &EventData::ResumeGenerated {
            generation_id: id.clone(),
            number,
            revision_id: rev.id.clone(),
            revision_number: rev.number,
            verdict,
            historical,
            background: input.background,
        },
    )?;
    let generation = get(ctx, &id)?;
    let decision = downloads::decision_in(ctx, &generation)?;
    let mut presumed = None;
    if is_presumption_eligible(&app, historical, &decision)
        && !submissions::revision_has_presumption(ctx, &rev.id)?
    {
        let app = applications::get(ctx, &app.id)?;
        presumed = Some(submissions::presume(
            ctx,
            submissions::PresumptionInput {
                app: &app,
                revision_id: &rev.id,
                revision_number: rev.number,
                generation_id: &id,
                generation_number: number,
            },
            input.origin,
        )?);
    }
    Ok((generation, presumed))
}

impl Store {
    /// One generation.
    pub fn get_generation(&self, id: &str) -> Result<Generation> {
        self.read(|ctx| get(ctx, id))
    }

    /// Generations of an application, newest first.
    pub fn list_generations(&self, application_id: &str) -> Result<Vec<Generation>> {
        self.read(|ctx| list_for_application(ctx, application_id))
    }

    /// Desktop path ("Gerar PDF e analisar" / download from history): rebuilds the PDF
    /// from the approved copy, records a new generation with the analysis of these
    /// bytes and returns the bytes in memory with the download decision. Runs the engine
    /// outside the database lock; call it from a background thread.
    pub fn generate_for_download(&self, revision_id: &str, engine: &dyn PdfEngine) -> Result<ManualGeneration> {
        let (revision, approval, doc) = self.read(|ctx| {
            let rev = resumes::get(ctx, revision_id)?;
            let info = resumes::approval_for_generation(ctx, &rev)?;
            let a = resumes::approval(ctx, &info.id)?;
            let doc = resumes::build_doc(&a.snapshot, a.info.lang);
            Ok((rev, info, doc))
        })?;
        let outcome = match engine.generate(&doc) {
            Ok(o) => o,
            Err(e) => {
                return Ok(ManualGeneration::RenderFailed {
                    stage: None,
                    message: e.to_string(),
                })
            }
        };
        let (bytes, rendered) = match decode(outcome)? {
            Ok(x) => x,
            Err((stage, message)) => return Ok(ManualGeneration::RenderFailed { stage, message }),
        };
        self.write(|ctx| {
            let (generation, presumed) = record(
                ctx,
                RecordInput {
                    revision: &revision,
                    approval: &approval,
                    rendered,
                    origin: &Origin::Ui,
                    background: false,
                    job_id: None,
                },
            )?;
            let decision = downloads::decision_in(ctx, &generation)?;
            Ok(ManualGeneration::Ready {
                generation,
                bytes,
                decision,
                presumed,
            })
        })
    }
}
