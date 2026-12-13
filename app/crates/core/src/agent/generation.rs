//! Background PDF generation requests, their state and the analysis report.

use super::{require_key, AgentError, AgentResult, AgentSession, CoreResultExt, Guidance, GuidanceCode, Workflow};
use crate::mcp::Connection;
use crate::generation::{CancelReason, Coverage, CoverageUnavailable, JobReply, JobStage, JobState, Verdict};
use crate::mcp::{Scope, ServiceState};
use crate::model::Lang;
use apply_nook_ats::{ActionCode, Classification, ReasonCode, ReqKind};
use apply_nook_pdf_model::{CheckCode, CheckStatus, FailureStage};
use serde::{Deserialize, Serialize};

/// "Solicitar geração e análise do PDF".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RequestGenerationInput {
    /// Revision id or the reference copied in the desktop (`<id>:<version>`).
    pub revision: String,
    /// Expected revision version (implied by a copied reference).
    #[serde(default)]
    pub expected_version: Option<i64>,
    pub idempotency_key: String,
}

/// Technical state of a generation request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobView {
    pub job_id: String,
    pub state: JobState,
    pub stage: Option<JobStage>,
    pub cancel_reason: Option<CancelReason>,
    /// Failure stage only (messages are kept in the desktop).
    pub failure_stage: Option<FailureStage>,
    pub retry_possible: bool,
    pub generation_id: Option<String>,
    pub verdict: Option<Verdict>,
    pub historical: Option<bool>,
    pub presumed_submission: bool,
    pub revision_id: Option<String>,
    /// Effective state of the local service.
    pub service_state: ServiceState,
    pub guidance: Vec<Guidance>,
    /// Stage of the job's application, when it still exists.
    pub workflow: Option<Workflow>,
}

/// "Consultar análise".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GetAnalysisInput {
    pub generation_id: String,
    /// Description version the agent expects the analysis to use.
    #[serde(default)]
    pub description_number: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckView {
    pub code: CheckCode,
    pub status: CheckStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FindingView {
    pub requirement_id: u32,
    pub kind: ReqKind,
    /// Job excerpt in its original language; `None` when hidden.
    pub excerpt: Option<String>,
    pub classification: Classification,
    pub reason: Option<ReasonCode>,
    pub action: ActionCode,
    pub action_args: Vec<String>,
    /// Excerpts of the PDF text (filtered).
    pub evidence: Vec<String>,
    pub missing: Vec<String>,
}

/// Coverage part of the analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CoverageView {
    /// Findings per requirement (no overall score). `findings` only with
    /// `read_applications` + `read_profile`.
    Available {
        lang: Lang,
        requirements: usize,
        findings: Option<Vec<FindingView>>,
    },
    Unavailable { reason: CoverageUnavailable },
}

/// Analysis of a generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisView {
    pub generation_id: String,
    pub revision_id: String,
    pub revision_number: u32,
    pub description_number: Option<u32>,
    /// False when the agent expected another description version.
    pub description_matches: bool,
    pub verdict: Verdict,
    pub checks: Vec<CheckView>,
    /// Lost fragments; only with full read scopes (filtered).
    pub lost_fragments: Option<Vec<String>>,
    pub historical: bool,
    pub pages: u32,
    pub coverage: CoverageView,
    pub hidden_excerpts: usize,
    pub guidance: Vec<Guidance>,
}

fn verdict_guidance(v: Verdict, out: &mut Vec<Guidance>) {
    match v {
        Verdict::Legible => out.push(Guidance::new(
            GuidanceCode::AnalysisAvailable,
            "The PDF was generated and its text is legible. Present the analysis (get_analysis). To save the file, the person opens the revision in the desktop, which re-creates and verifies the PDF before downloading.",
        )),
        Verdict::Inconclusive => out.push(Guidance::new(
            GuidanceCode::AnalysisInconclusive,
            "The background analysis was inconclusive (text extraction failed or timed out). The desktop re-creates and verifies the PDF to decide whether saving is allowed with a warning.",
        )),
        Verdict::Failed => out.push(Guidance::new(
            GuidanceCode::LegibilityFailed,
            "Relevant text was lost in the PDF. Guide the person to fix the revision (a new version needs a new approval) and verify it again.",
        )),
    }
}

impl AgentSession<'_> {
    fn service_state(&self) -> ServiceState {
        self.store
            .service_status()
            .map(|s| s.effective_state(self.store.clock().now()))
            .unwrap_or(ServiceState::Unavailable)
    }

    fn job_view(&self, conn: &Connection, r: JobReply) -> JobView {
        let service_state = self.service_state();
        let mut guidance = Vec::new();
        let retry_possible = r.state == JobState::Failed;
        match r.state {
            JobState::Pending | JobState::Running => {
                if service_state != ServiceState::Active {
                    guidance.push(Guidance::new(
                        GuidanceCode::ServiceUnavailable,
                        format!(
                            "The local MCP service is {service_state}: the request waits until it runs again. Ask the person to check Apply Nook > Agente e MCP (Tentar novamente / Reinstalar); manual generation in the desktop stays available."
                        ),
                    ));
                } else {
                    guidance.push(Guidance::new(
                        GuidanceCode::GenerationInProgress,
                        "The PDF is being generated in the background; query get_generation again in a few seconds.",
                    ));
                }
            }
            JobState::Done => {
                if let Some(v) = r.verdict {
                    verdict_guidance(v, &mut guidance);
                }
                if r.historical == Some(true) {
                    guidance.push(Guidance::new(
                        GuidanceCode::HistoricalResult,
                        "The revision is no longer current (or the application was archived): the result went to the history.",
                    ));
                }
            }
            JobState::Failed => guidance.push(Guidance::new(
                GuidanceCode::GenerationFailed,
                "The PDF could not be generated. The approved content is kept; request again with a new key or ask the person to generate it in the desktop.",
            )),
            JobState::Cancelled => guidance.push(Guidance::new(
                GuidanceCode::GenerationCancelled,
                "The request was cancelled (final state). A new generation needs a new valid request with a new key.",
            )),
        }
        let workflow = r
            .revision_id
            .as_deref()
            .and_then(|rid| self.store.get_revision(rid).ok())
            .and_then(|rev| self.workflow_of(conn, &rev.application_id).ok());
        JobView {
            job_id: r.job_id,
            state: r.state,
            stage: r.stage,
            cancel_reason: r.cancel_reason,
            failure_stage: r.failure.and_then(|f| f.stage),
            retry_possible,
            generation_id: r.generation_id,
            verdict: r.verdict,
            historical: r.historical,
            presumed_submission: r.presumed_submission,
            revision_id: r.revision_id,
            service_state,
            guidance,
            workflow,
        }
    }

    /// "Solicitar geração e análise do PDF" (`generate_pdf` + `edit_applications` for a
    /// new key; a replayed key returns the original request with the current scopes).
    pub fn request_pdf_generation(&self, input: RequestGenerationInput) -> AgentResult<JobView> {
        let conn = self.connect(&[Scope::GeneratePdf])?;
        let key = require_key(&input.idempotency_key, "idempotency_key")?;
        if input.revision.trim().is_empty() {
            return Err(AgentError::missing("revision"));
        }
        let reply = self
            .store
            .mcp_request_generation(&conn, input.revision.trim(), input.expected_version, &key)
            .agent(&conn)?;
        Ok(self.job_view(&conn, reply))
    }

    /// "Consultar geração" (`generate_pdf`; others' requests also `read_applications`).
    pub fn get_generation(&self, job_id: &str) -> AgentResult<JobView> {
        let conn = self.connect(&[Scope::GeneratePdf])?;
        let reply = self.store.mcp_get_job(&conn, job_id).agent(&conn)?;
        Ok(self.job_view(&conn, reply))
    }

    /// "Consultar análise". Basic technical state with `generate_pdf` (own requests);
    /// findings per requirement with `generate_pdf` + `read_applications` + `read_profile`.
    pub fn get_analysis(&self, input: GetAnalysisInput) -> AgentResult<AnalysisView> {
        let conn = self.connect(&[Scope::GeneratePdf])?;
        let g = self.store.get_generation(&input.generation_id).agent(&conn)?;
        let own = g.origin.connection_id() == Some(conn.id.as_str());
        if !own {
            conn.require(&[Scope::GeneratePdf, Scope::ReadApplications]).agent(&conn)?;
        }
        let full = conn.has(Scope::ReadApplications) && conn.has(Scope::ReadProfile);
        let r = self.redactor()?;
        let mut hidden = 0usize;
        let mut guidance = Vec::new();
        verdict_guidance(g.verdict, &mut guidance);
        if g.historical {
            guidance.push(Guidance::new(
                GuidanceCode::HistoricalResult,
                "This result belongs to a revision that is no longer current; it is kept in the history.",
            ));
        }
        let description_matches = input.description_number.is_none_or(|n| Some(n) == g.description_number);
        if !description_matches {
            guidance.push(Guidance::new(
                GuidanceCode::ReviewPending,
                "The analysis used another version of the job description. A new analysis needs a revision approved with the current description.",
            ));
        }
        let coverage = match &g.coverage {
            Coverage::Unavailable(reason) => {
                match reason {
                    CoverageUnavailable::LanguageMismatch { job, resume } => guidance.push(Guidance::new(
                        GuidanceCode::LanguagesDiffer,
                        format!("The job is in {job} and the resume in {resume}; the content comparison needs the same language. Legibility is still available."),
                    )),
                    CoverageUnavailable::LanguageUndetermined => guidance.push(Guidance::new(
                        GuidanceCode::LanguageUndetermined,
                        "The job description language must be confirmed in the desktop to compare the content.",
                    )),
                    CoverageUnavailable::NoDescription => guidance.push(Guidance::new(
                        GuidanceCode::NoDescription,
                        "No job description: coverage is unavailable until the description is added and a revision approved with it.",
                    )),
                    CoverageUnavailable::ExtractionUnavailable => {}
                }
                CoverageView::Unavailable { reason: *reason }
            }
            Coverage::Available { lang, findings } => {
                let list = full.then(|| {
                    findings
                        .iter()
                        .map(|f| {
                            let excerpt = r.filter_job(&f.requirement.excerpt);
                            if excerpt.is_none() {
                                hidden += 1;
                            }
                            let (evidence, h1) = r.filter_list(&f.evidence);
                            let (action_args, h2) = r.filter_list(&f.action_args);
                            hidden += h1 + h2;
                            FindingView {
                                requirement_id: f.requirement.id,
                                kind: f.requirement.kind,
                                excerpt,
                                classification: f.classification,
                                reason: f.reason,
                                action: f.action,
                                action_args,
                                evidence,
                                missing: f.missing.clone(),
                            }
                        })
                        .collect()
                });
                if !full {
                    guidance.push(Guidance::new(
                        GuidanceCode::ReadScopeNeeded,
                        "Findings per requirement need `read_applications` and `read_profile`; only the technical state is returned.",
                    ));
                }
                CoverageView::Available { lang: *lang, requirements: findings.len(), findings: list }
            }
        };
        let lost_fragments = full.then(|| {
            let (kept, h) = r.filter_list(&g.legibility.lost_fragments);
            hidden += h;
            kept
        });
        if hidden > 0 {
            guidance.push(Guidance::new(
                GuidanceCode::ExcerptsHidden,
                "Some excerpts were hidden because they may contain personal data; the desktop shows the full report.",
            ));
        }
        Ok(AnalysisView {
            generation_id: g.id.clone(),
            revision_id: g.revision_id.clone(),
            revision_number: g.revision_number,
            description_number: g.description_number,
            description_matches,
            verdict: g.verdict,
            checks: g.legibility.checks.iter().map(|c| CheckView { code: c.code, status: c.status }).collect(),
            lost_fragments,
            historical: g.historical,
            pages: g.pages,
            coverage,
            hidden_excerpts: hidden,
            guidance,
        })
    }
}
