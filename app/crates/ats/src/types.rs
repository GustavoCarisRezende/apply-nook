//! Public data types of the comparator.

use serde::{Deserialize, Serialize};

/// Language of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    /// Brazilian Portuguese.
    #[serde(rename = "pt-BR")]
    PtBr,
    /// American English.
    #[serde(rename = "en-US")]
    EnUs,
}

/// Result of language detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LangDetection {
    /// Language identified with confidence.
    Detected(Lang),
    /// Text too short or mixed.
    Undetermined,
}

/// A skill and its aliases.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SkillVocab {
    /// Canonical name.
    pub name: String,
    /// Alternative spellings recognised as the same skill.
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Kind of requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReqKind {
    /// Mandatory.
    Required,
    /// Desirable / nice to have.
    Preferred,
    /// Implied by another requirement (e.g. Java for Spring Boot).
    SuggestedDependency,
}

/// Logical condition of a requirement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Condition {
    /// A single skill (canonical name).
    Skill(String),
    /// Every sub-condition.
    All(Vec<Condition>),
    /// At least one sub-condition.
    Any(Vec<Condition>),
    /// Outside the supported rules; holds the excerpt.
    Unsupported(String),
}

/// A requirement extracted from the job description.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Requirement {
    /// Sequential id within the job.
    pub id: u32,
    /// Kind.
    pub kind: ReqKind,
    /// Original excerpt of the job text.
    pub excerpt: String,
    /// Condition to evaluate.
    pub condition: Condition,
    /// Minimum experience in years, if stated.
    pub min_years: Option<f32>,
}

/// A mention of a skill in a text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Mention {
    /// Canonical skill name.
    pub skill: String,
    /// Byte offset of the start.
    pub start: usize,
    /// Byte offset of the end (exclusive).
    pub end: usize,
    /// Whether the mention is negated ("sem experiência em AWS").
    pub negated: bool,
}

/// Classification of a requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Classification {
    /// Evidenced.
    Covered,
    /// Partly evidenced.
    Partial,
    /// No positive evidence.
    Missing,
    /// Needs human review.
    NeedsReview,
}

/// Why a classification is not plainly covered/missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReasonCode {
    /// The extraction lost content that could hold the evidence.
    ExtractionIncomplete,
    /// The duration could not be computed.
    DurationUndetermined,
    /// The requirement is outside the supported rules.
    OutsideRules,
    /// Only negated mentions were found.
    Negated,
    /// The computed duration is below the minimum.
    InsufficientDuration,
    /// Cited only in the skills list: nothing in the resume describes it.
    ListedOnly,
}

/// Suggested next action for a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionCode {
    /// Nothing to do.
    None,
    /// Add an item from the profile to the resume.
    AddFromProfile,
    /// Confirm the skill in the profile if it is true.
    ConfirmInProfile,
    /// Review the requirement manually.
    ReviewManually,
    /// Fix the extraction problem (regenerate / change layout).
    FixExtraction,
    /// Confirm whether the dependency applies.
    ConfirmDependency,
    /// Describe the skill in an experience or project.
    DescribeInItem,
}

/// Result of comparing one requirement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// The requirement.
    pub requirement: Requirement,
    /// Classification.
    pub classification: Classification,
    /// Excerpts of the extracted PDF text used as evidence.
    pub evidence: Vec<String>,
    /// Skills/conditions without evidence.
    pub missing: Vec<String>,
    /// Reason, when relevant.
    pub reason: Option<ReasonCode>,
    /// Suggested action.
    pub action: ActionCode,
    /// Arguments for the action (e.g. profile skill).
    pub action_args: Vec<String>,
}

/// Input of [`crate::compare`].
#[derive(Debug, Clone, Copy)]
pub struct CompareInput<'a> {
    /// Requirements extracted from the job.
    pub requirements: &'a [Requirement],
    /// Text extracted from the PDF.
    pub pdf_text: &'a str,
    /// Language of the resume.
    pub lang: Lang,
    /// Vocabulary (profile + built-in).
    pub vocab: &'a [SkillVocab],
    /// Fragments lost in the extraction (from the legibility report).
    pub lost_fragments: &'a [String],
    /// Skills confirmed in the profile.
    pub profile_skills: &'a [String],
    /// Skills the resume mentions outside its skills list. A requirement met only by the
    /// list is partial. `None` when the text is not split into sections.
    pub described_skills: Option<&'a [String]>,
}

/// Status of a requirement against the current resume selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SelectionStatus {
    /// Evidenced by the selected items.
    InSelection,
    /// Part of the condition is in the selection.
    Partial,
    /// In the profile but not selected.
    OutOfSelection,
    /// Not in the profile.
    NoEvidence,
    /// Outside the rules; review yourself.
    ReviewYourself,
}

/// Skills linked to a profile item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemSkills {
    /// Profile item id.
    pub item_id: String,
    /// Skills linked to the item.
    pub skills: Vec<String>,
}

/// A pilot suggestion.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Suggestion {
    /// Suggested item id.
    pub item_id: String,
    /// Job skills shared with the item (for the reason text).
    pub matched: Vec<String>,
}
