//! Local job/resume comparator (03-curriculos-e-ats.md), without an overall score.
//!
//! Pure and deterministic: language detection, requirement extraction, skill
//! mentions with negation, per-requirement classification against the text
//! extracted from the PDF, and the resume-builder pilot suggestions.

mod compare;
mod duration;
mod lang;
mod mentions;
mod requirements;
mod selection;
mod text;
mod types;
mod vocab;

pub use compare::{compare, compare_at};
pub use lang::detect_language;
pub use mentions::find_mentions;
pub use requirements::extract_requirements;
pub use selection::{selection_status, suggest_items};
pub use types::*;
pub use vocab::{builtin_dependencies, builtin_vocab, merge_vocab};

/// Version of the comparison rules (recorded with each analysis).
pub const RULES_VERSION: &str = "ats-1";

/// Skills (canonical names) referenced by a condition, in order.
pub fn condition_skills(condition: &Condition) -> Vec<String> {
    requirements::condition_skills(condition)
}

/// Language in which a job and a resume can be compared: both detected (or
/// confirmed) and equal. `None` means the coverage is unavailable.
pub fn comparable_language(job: LangDetection, resume: LangDetection) -> Option<Lang> {
    match (job, resume) {
        (LangDetection::Detected(a), LangDetection::Detected(b)) if a == b => Some(a),
        _ => None,
    }
}
