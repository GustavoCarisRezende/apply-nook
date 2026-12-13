//! Serializable types shared between the core and the PDF helper.

use serde::{Deserialize, Serialize};

/// Language of a resume document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DocLang {
    /// Brazilian Portuguese.
    #[serde(rename = "pt-BR")]
    PtBr,
    /// American English.
    #[serde(rename = "en-US")]
    EnUs,
}

/// Content of a resume ready to be rendered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeDoc {
    /// Language of the document.
    pub lang: DocLang,
    /// Person's name.
    pub name: String,
    /// Optional headline below the name.
    #[serde(default)]
    pub headline: Option<String>,
    /// E-mail, phone, location and links, in order.
    #[serde(default)]
    pub contact: Vec<String>,
    /// Sections in display order.
    #[serde(default)]
    pub sections: Vec<DocSection>,
}

/// A titled section of the resume.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocSection {
    /// Kind of section.
    pub kind: SectionKind,
    /// Displayed title (usually [`crate::section_title`]).
    pub title: String,
    /// Entries in display order.
    #[serde(default)]
    pub entries: Vec<DocEntry>,
}

/// Kind of resume section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SectionKind {
    /// Professional experience.
    Experience,
    /// Projects.
    Projects,
    /// Skills.
    Skills,
    /// Education.
    Education,
    /// Spoken languages.
    Languages,
    /// Certifications.
    Certifications,
    /// Volunteer work.
    Volunteer,
    /// Links.
    Links,
}

/// One entry of a section (a job, a project, a degree...).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DocEntry {
    /// Main title (role, project, degree).
    #[serde(default)]
    pub title: String,
    /// Company · location / institution.
    #[serde(default)]
    pub subtitle: Option<String>,
    /// Period, already formatted in the resume language.
    #[serde(default)]
    pub period: Option<String>,
    /// Paragraph (projects).
    #[serde(default)]
    pub text: Option<String>,
    /// Activities and achievements, one line each, in order. A list item unless the
    /// index is in `unmarked`.
    #[serde(default)]
    pub bullets: Vec<String>,
    /// Indices of `bullets` drawn as plain paragraphs (written without "- ").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmarked: Vec<usize>,
    /// Skills (the Skills section uses a single entry with tags only).
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Request read by `apply-nook-pdf generate` from stdin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateRequest {
    /// Document to render.
    pub doc: ResumeDoc,
    /// Maximum time for the text extraction, in milliseconds.
    pub extraction_timeout_ms: u64,
}

/// Response written by `apply-nook-pdf generate` to stdout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateResponse {
    /// Result of the generation.
    pub outcome: GenerateOutcome,
}

/// Result of a generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status")]
pub enum GenerateOutcome {
    /// The PDF was produced (its legibility may still have failed).
    Generated {
        /// PDF bytes, standard base64.
        pdf_base64: String,
        /// Lowercase hex SHA-256 of the PDF bytes.
        sha256: String,
        /// Number of pages.
        pages: u32,
        /// Versions of the engine pieces used.
        versions: EngineVersions,
        /// Text extracted back from the PDF.
        extraction: Extraction,
        /// Legibility verdict for the extracted text.
        legibility: LegibilityReport,
    },
    /// No PDF was produced.
    Failed {
        /// Stage that failed.
        stage: FailureStage,
        /// Technical message.
        message: String,
    },
}

/// Stage in which a generation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FailureStage {
    /// Invalid input or template error.
    Template,
    /// Fonts unavailable.
    Fonts,
    /// Typst compilation or PDF export.
    Render,
}

/// Versions recorded with every generated PDF.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EngineVersions {
    /// Typesetting engine (e.g. `typst 0.15.1`).
    pub engine: String,
    /// Template identifier.
    pub template: String,
    /// Embedded fonts.
    pub fonts: String,
    /// Text extractor.
    pub extractor: String,
    /// Legibility/comparison rules version.
    pub rules: String,
}

/// Outcome of extracting the text of a PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status")]
pub enum Extraction {
    /// Extraction completed (the text may be empty).
    Ok {
        /// Extracted text.
        text: String,
    },
    /// The extractor failed.
    Error {
        /// Technical message.
        message: String,
    },
    /// The extractor exceeded the time limit.
    TimedOut,
}

/// Legibility report of a generated PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegibilityReport {
    /// Overall verdict.
    pub verdict: LegibilityVerdict,
    /// Individual checks.
    pub checks: Vec<LegibilityCheck>,
    /// Expected fragments not found in the extracted text.
    pub lost_fragments: Vec<String>,
}

/// Overall legibility verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LegibilityVerdict {
    /// The text was extracted and matches the document.
    Legible,
    /// The extraction did not finish; nothing indicates loss.
    Inconclusive,
    /// Content lost or reordered.
    Failed,
}

/// One legibility check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegibilityCheck {
    /// What was checked.
    pub code: CheckCode,
    /// Result.
    pub status: CheckStatus,
    /// Technical detail (fragments involved), in the document language.
    #[serde(default)]
    pub detail: Option<String>,
}

/// Kind of legibility check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CheckCode {
    /// Some text was extracted.
    TextExtracted,
    /// Name and contact items are present.
    ContactPresent,
    /// Section titles and entries are present.
    SectionsPresent,
    /// Sections and entries appear in order.
    ReadingOrder,
    /// Accented characters survived.
    Accents,
    /// Technical terms with symbols (C++, C#, .NET) survived.
    TechnicalTerms,
    /// Bullets are present.
    Bullets,
    /// Dates and periods are present.
    Dates,
}

/// Result of a legibility check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CheckStatus {
    /// OK.
    Pass,
    /// Minor issue; does not change the verdict.
    Warn,
    /// Relevant problem.
    Fail,
}
