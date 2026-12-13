//! Resume document model, PDF helper protocol and legibility analysis.
//!
//! Shared by `apply-nook-core` and the `apply-nook-pdf` helper. Pure: no I/O.

mod legibility;
mod model;
mod text;

pub use legibility::{analyze_legibility, expected_fragments};
pub use model::*;
pub use text::normalize_for_match;

/// Version of the legibility rules implemented by this crate.
pub const RULES_VERSION: &str = "legibility-1";

/// Localized title of a resume section.
pub fn section_title(kind: SectionKind, lang: DocLang) -> &'static str {
    use SectionKind::*;
    match (kind, lang) {
        (Experience, DocLang::PtBr) => "Experiência",
        (Experience, DocLang::EnUs) => "Experience",
        (Projects, DocLang::PtBr) => "Projetos",
        (Projects, DocLang::EnUs) => "Projects",
        (Skills, DocLang::PtBr) => "Competências",
        (Skills, DocLang::EnUs) => "Skills",
        (Education, DocLang::PtBr) => "Formação",
        (Education, DocLang::EnUs) => "Education",
        (Languages, DocLang::PtBr) => "Idiomas",
        (Languages, DocLang::EnUs) => "Languages",
        (Certifications, DocLang::PtBr) => "Certificações",
        (Certifications, DocLang::EnUs) => "Certifications",
        (Volunteer, DocLang::PtBr) => "Trabalho voluntário",
        (Volunteer, DocLang::EnUs) => "Volunteer work",
        (Links, _) => "Links",
    }
}
