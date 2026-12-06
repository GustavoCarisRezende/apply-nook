//! Apply Nook PDF helper: renders a [`ResumeDoc`] with embedded Typst and
//! checks the text extracted back from the same bytes.
//!
//! The binary `apply-nook-pdf` exposes [`generate`] over stdin/stdout JSON.

mod world;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::time::Duration;

use apply_nook_pdf_model::{
    analyze_legibility, EngineVersions, Extraction, FailureStage, GenerateOutcome, GenerateRequest, GenerateResponse,
    ResumeDoc,
};
use base64::Engine as _;
use sha2::{Digest, Sha256};
use typst_layout::PagedDocument;

pub use world::{ResumeWorld, TEMPLATE};

/// Template identifier recorded with each generation.
pub const TEMPLATE_VERSION: &str = "classic-1";
/// Embedded fonts identifier.
pub const FONTS_VERSION: &str = "inter-4.x";
/// Typesetting engine identifier.
pub const ENGINE_VERSION: &str = "typst 0.15.1";
/// Text extractor identifier.
pub const EXTRACTOR_VERSION: &str = "pdf-extract 0.12.1";

/// Versions of every piece that affects the PDF bytes or its analysis.
pub fn versions() -> EngineVersions {
    EngineVersions {
        engine: ENGINE_VERSION.into(),
        template: TEMPLATE_VERSION.into(),
        fonts: FONTS_VERSION.into(),
        extractor: EXTRACTOR_VERSION.into(),
        rules: apply_nook_pdf_model::RULES_VERSION.into(),
    }
}

/// A rendered PDF.
#[derive(Debug, Clone)]
pub struct RenderedPdf {
    /// PDF bytes.
    pub bytes: Vec<u8>,
    /// Number of pages.
    pub pages: u32,
}

/// A rendering failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError {
    /// Stage that failed.
    pub stage: FailureStage,
    /// Technical message.
    pub message: String,
}

impl RenderError {
    fn new(stage: FailureStage, message: impl Into<String>) -> Self {
        RenderError { stage, message: message.into() }
    }
}

/// Renders the document with the embedded template and fonts.
pub fn render(doc: &ResumeDoc) -> Result<RenderedPdf, RenderError> {
    let fonts = world::load_fonts();
    if fonts.is_empty() {
        return Err(RenderError::new(FailureStage::Fonts, "embedded fonts could not be loaded"));
    }
    let data = serde_json::to_vec(doc).map_err(|e| RenderError::new(FailureStage::Template, e.to_string()))?;
    let world = ResumeWorld::new(fonts, data);
    let compiled = catch_unwind(AssertUnwindSafe(|| typst::compile::<PagedDocument>(&world).output))
        .map_err(|p| RenderError::new(FailureStage::Render, panic_message(p.as_ref())))?;
    let document = compiled.map_err(|diags| RenderError::new(FailureStage::Template, join_diagnostics(&diags)))?;
    let options = typst_pdf::PdfOptions::default();
    let bytes = catch_unwind(AssertUnwindSafe(|| typst_pdf::pdf(&document, &options)))
        .map_err(|p| RenderError::new(FailureStage::Render, panic_message(p.as_ref())))?
        .map_err(|diags| RenderError::new(FailureStage::Render, join_diagnostics(&diags)))?;
    Ok(RenderedPdf { bytes, pages: document.pages().len() as u32 })
}

fn join_diagnostics(diags: &[typst::diag::SourceDiagnostic]) -> String {
    diags.iter().map(|d| d.message.to_string()).collect::<Vec<_>>().join("; ")
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".into())
}

/// Extracts the text of a PDF with `pdf-extract` in a separate thread.
///
/// A panic or an error of the extractor becomes [`Extraction::Error`]; going
/// past `timeout` becomes [`Extraction::TimedOut`] (the thread is abandoned).
pub fn extract_text(bytes: &[u8], timeout: Duration) -> Extraction {
    let (tx, rx) = mpsc::channel();
    let data = bytes.to_vec();
    let spawned = std::thread::Builder::new().name("pdf-extract".into()).spawn(move || {
        let result = catch_unwind(AssertUnwindSafe(|| pdf_extract::extract_text_from_mem(&data)));
        let extraction = match result {
            Ok(Ok(text)) => Extraction::Ok { text },
            Ok(Err(e)) => Extraction::Error { message: e.to_string() },
            Err(p) => Extraction::Error { message: format!("extractor panicked: {}", panic_message(p.as_ref())) },
        };
        let _ = tx.send(extraction);
    });
    if let Err(e) = spawned {
        return Extraction::Error { message: format!("could not start the extractor: {e}") };
    }
    match rx.recv_timeout(timeout) {
        Ok(extraction) => extraction,
        Err(mpsc::RecvTimeoutError::Timeout) => Extraction::TimedOut,
        Err(mpsc::RecvTimeoutError::Disconnected) => Extraction::Error { message: "extractor stopped".into() },
    }
}

/// Lowercase hex SHA-256 of the bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Renders, extracts and analyzes a resume (the helper protocol).
pub fn generate(req: &GenerateRequest) -> GenerateResponse {
    let outcome = match render(&req.doc) {
        Err(e) => GenerateOutcome::Failed { stage: e.stage, message: e.message },
        Ok(pdf) => {
            let extraction = extract_text(&pdf.bytes, Duration::from_millis(req.extraction_timeout_ms));
            let legibility = analyze_legibility(&req.doc, &extraction);
            GenerateOutcome::Generated {
                pdf_base64: base64::engine::general_purpose::STANDARD.encode(&pdf.bytes),
                sha256: sha256_hex(&pdf.bytes),
                pages: pdf.pages,
                versions: versions(),
                extraction,
                legibility,
            }
        }
    };
    GenerateResponse { outcome }
}
