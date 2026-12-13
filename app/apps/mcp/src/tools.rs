//! JSON-schema'd parameters of the MCP tools. They mirror the input types of
//! `apply_nook_core::agent` (same field names and shapes) and are converted through JSON.
//! Enumerated values are plain strings whose accepted values are listed in the docs.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListApplicationsParams {
    /// Status tab: active (default; every non-closed), saved, preparing, sent, in_process, offer, closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Next-action focus: any (default), overdue, today, next7, to_document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    /// Case/accent-insensitive search on title and company.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// Specific application ids (other filters are then ignored).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<String>>,
    /// Also include archived applications.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApplicationIdParams {
    /// Opaque application id returned by Apply Nook.
    pub application_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct AlreadySentParams {
    /// Date the resume was sent (YYYY-MM-DD), if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_on: Option<String>,
    /// Channel (e.g. LinkedIn, company site, e-mail), if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    /// Note informed by the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Name of a file sent outside Apply Nook, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_file_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct CreateApplicationParams {
    /// Unique key chosen by you for this request; repeat it to recover the state of the same request.
    pub idempotency_key: String,
    /// Job title (required).
    pub title: String,
    /// Company (required).
    pub company: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Where the posting was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Full job posting text (stored as data), formatted in Markdown: keep every word of the posting and only mark its structure. Section titles in bold on their own line (**Requirements**), list items starting with "- " or "1. " (a line without the marker is shown as a plain paragraph), a blank line between sections. Only bold, italic, "- " and "1. " are drawn; no tables, code blocks or HTML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// remote, hybrid or on_site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salary: Option<String>,
    /// Benefits the posting lists (e.g. "Vale-refeição", "Plano de saúde"), one short text each. Only what the posting states.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub benefits: Vec<String>,
    /// Stages of the selection process the posting describes, in order (e.g. "Triagem do currículo", "Entrevista com RH", "Teste técnico", "Entrevista final"). Short titles; put details in description. Only what the posting states.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<NewStepParams>,
    /// Current status: saved, preparing, sent, in_process, offer (with already_sent: sent, in_process or offer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Include only when the person said they already sent a resume ("Já enviei o currículo").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub already_sent: Option<AlreadySentParams>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct IntakeIdParams {
    /// Intake request id returned by create_application.
    pub intake_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProposalParams {
    /// use_existing, create_distinct or cancel.
    pub action: String,
    /// Existing application id (only with use_existing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProposeIntakeParams {
    pub intake_id: String,
    /// The suggested decision; the person confirms it in the desktop.
    pub proposal: ProposalParams,
    /// Application ids you presented to the person.
    #[serde(default)]
    pub presented_application_ids: Vec<String>,
    /// Unique key for this proposal.
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StatusChangeParams {
    /// saved, preparing, sent, in_process, offer or closed.
    pub to: String,
    /// Required only with closed: rejected, withdrawn, position_cancelled, offer_accepted, offer_declined, other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct DetailsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
    /// Empty string clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// remote, hybrid or on_site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salary: Option<String>,
    /// Replaces the whole list of benefits listed in the posting; send the complete list (an empty list clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benefits: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct NewStepParams {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// YYYY-MM-DD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_date: Option<String>,
    /// HH:MM:SS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_time: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct StepsParams {
    /// Mark this step as done. Only the current step (the first pending one) can be completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complete_step_id: Option<String>,
    /// Unmark this step. Only the last completed step can be unmarked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncomplete_step_id: Option<String>,
    /// Steps appended after the existing ones. A title that already exists (ignoring case) is skipped, so it is safe to send the full list of stages from the posting.
    #[serde(default)]
    pub add: Vec<NewStepParams>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FeedbackParams {
    /// YYYY-MM-DD.
    pub received_on: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NextActionParams {
    pub description: String,
    /// YYYY-MM-DD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    /// HH:MM:SS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_time: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ChangesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<DetailsParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusChangeParams>,
    /// Job posting text in Markdown (same subset as in create_application: bold titles, "- " and "1. " lists). Changing only the formatting (same words, same lines) keeps the approvals; changing the words saves a new version and withdraws the approvals that used the previous one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<StepsParams>,
    /// Feedback received from the company ("retorno").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<FeedbackParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_action: Option<NextActionParams>,
    /// A submission the person told you about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub already_sent: Option<AlreadySentParams>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateApplicationParams {
    pub application_id: String,
    /// Version you read with get_application (required when you can read applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_version: Option<i64>,
    pub changes: ChangesParams,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct QueryProfileParams {
    /// Terms to search (skills, technologies, roles…). Empty returns every confirmed fact.
    #[serde(default)]
    pub terms: Vec<String>,
    /// Restrict to kinds: experience, project, skill, education, language, certification, volunteer.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Application whose job requirements guide the search (needs read_applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    /// Why you need the facts (e.g. "resume for application X").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SourceRefParams {
    /// experience or project.
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SuggestSkillParams {
    pub skill_name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Experiences/projects of the profile that evidence the skill.
    #[serde(default)]
    pub evidence: Vec<SourceRefParams>,
    /// Application you are preparing: the suggestion then arrives in the same card as its draft. Needs read_applications.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SuggestEvidenceParams {
    pub skill_id: String,
    pub source: SourceRefParams,
    /// Application you are preparing (optional, needs read_applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProfileReviewParams {
    /// Application whose job guides the review (optional, needs read_applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    /// How many topics to return (default 5, at most 8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_topics: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SuggestBulletsParams {
    /// Experience id from query_profile.
    pub experience_id: String,
    /// What the person told you, in their words: one activity or result per line, 1 to 5 lines of at most 300 characters. Start a line with "- " to make it a list item (the usual case); a line without it is a plain paragraph. **bold** and *italic* show in the app only. Never add facts, numbers or technologies the person did not state.
    pub bullets: Vec<String>,
    /// Existing skill ids (from query_profile) that these bullets show; they are linked to the experience on confirm.
    #[serde(default)]
    pub skill_ids: Vec<String>,
    /// Application you are preparing: the suggestion joins the batch of its draft (needs read_applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SuggestProjectParams {
    pub name: String,
    /// Where it happened (personal, open source, study, client).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Year or period as the person said it ("2024").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    /// What it is and what the person did in it, from their words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Existing skill ids it shows. A new skill goes through suggest_profile_skill first.
    #[serde(default)]
    pub skill_ids: Vec<String>,
    /// Application you are preparing (optional, needs read_applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SkillAliasesParams {
    /// Skill id from query_profile.
    pub skill_id: String,
    /// Other names of the same skill (e.g. "ReactJS" for React), never a different skill.
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SuggestAliasesParams {
    /// Send every skill in one call: the person gets a single card to confirm.
    pub skills: Vec<SkillAliasesParams>,
    /// Application you are preparing (optional, needs read_applications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DraftItemParams {
    /// Profile item id from query_profile (its kind comes from the section).
    pub id: String,
    /// Proposed wording: one activity per line for an experience (start a list item with "- ", as the profile text does; a line without it is a plain paragraph) or the description of a project. Omit to use the profile text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DraftSectionParams {
    /// experience, projects, skills, education, languages, certifications or volunteer.
    pub kind: String,
    #[serde(default)]
    pub items: Vec<DraftItemParams>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SaveDraftParams {
    pub application_id: String,
    /// Revise this revision; omit to create a new version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_id: Option<String>,
    /// Required when revising (the revision `version`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_version: Option<i64>,
    /// Resume language: pt-BR or en-US (defaults to the previous version / job language).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Sections in resume order; at least one experience or project is required.
    pub sections: Vec<DraftSectionParams>,
    /// Makes the creation of a new version safe to repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RequestGenerationParams {
    /// Approved revision id, or the reference the person copied in the desktop (`<id>:<version>`).
    pub revision: String,
    /// Revision version (implied by a copied reference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_version: Option<i64>,
    /// Unique key; repeating it returns the original request (never a second one).
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct JobIdParams {
    /// Generation request id returned by request_pdf_generation.
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WaitForBatchParams {
    /// Application whose batch of requests you are waiting for.
    pub application_id: String,
    /// Seconds to wait for the person's answers (default 45, at most 50; 0 only looks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetAnalysisParams {
    /// Generation id (from get_generation).
    pub generation_id: String,
    /// Job description version you expect the analysis to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_number: Option<u32>,
}
