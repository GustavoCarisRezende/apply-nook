//! Access to the PDF engine: the `apply-nook-pdf` helper process, or a fake for tests.

use crate::error::{CoreError, Result};
use apply_nook_pdf_model::{
    expected_fragments, CheckCode, CheckStatus, EngineVersions, Extraction, FailureStage,
    GenerateOutcome, GenerateRequest, GenerateResponse, LegibilityCheck, LegibilityReport,
    LegibilityVerdict, ResumeDoc,
};
use base64::Engine as _;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Environment variable with the path of the helper executable.
pub const PDF_BIN_ENV: &str = "APPLY_NOOK_PDF_BIN";

/// Default time limit for the text extraction inside the helper.
pub const DEFAULT_EXTRACTION_TIMEOUT_MS: u64 = 10_000;

/// Generates and analyses a PDF for a resume document.
///
/// `Err` means the engine could not be run at all (missing helper, crash, invalid
/// answer); callers treat it like a render failure.
pub trait PdfEngine: Send + Sync {
    /// Renders `doc`, extracts its text and analyses legibility.
    fn generate(&self, doc: &ResumeDoc) -> Result<GenerateOutcome>;
}

/// Runs `apply-nook-pdf generate` as a child process (JSON on stdin/stdout).
#[derive(Debug, Clone)]
pub struct HelperEngine {
    path: PathBuf,
    extraction_timeout_ms: u64,
    process_timeout: Duration,
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "apply-nook-pdf.exe"
    } else {
        "apply-nook-pdf"
    }
}

impl HelperEngine {
    /// Engine using the helper at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        HelperEngine {
            path: path.into(),
            extraction_timeout_ms: DEFAULT_EXTRACTION_TIMEOUT_MS,
            process_timeout: Duration::from_secs(60),
        }
    }

    /// Finds the helper: `$APPLY_NOOK_PDF_BIN`, next to the current executable, or (for
    /// development) in a sibling Cargo profile directory or `$CARGO_TARGET_DIR`.
    pub fn locate() -> Result<Self> {
        Self::candidates()
            .into_iter()
            .find(|p| p.is_file())
            .map(Self::new)
            .ok_or_else(|| CoreError::Engine(format!("{} not found", exe_name())))
    }

    fn candidates() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(p) = std::env::var_os(PDF_BIN_ENV) {
            out.push(PathBuf::from(p));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                out.push(dir.join(exe_name()));
                // cargo test binaries live in target/<profile>/deps
                if let Some(profile_dir) = dir.parent() {
                    out.push(profile_dir.join(exe_name()));
                    if let Some(target) = profile_dir.parent() {
                        for profile in ["debug", "release"] {
                            out.push(target.join(profile).join(exe_name()));
                        }
                    }
                }
            }
        }
        if let Some(t) = std::env::var_os("CARGO_TARGET_DIR") {
            for profile in ["debug", "release"] {
                out.push(Path::new(&t).join(profile).join(exe_name()));
            }
        }
        out
    }

    /// Path of the helper.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Changes the extraction time limit passed to the helper.
    pub fn with_extraction_timeout_ms(mut self, ms: u64) -> Self {
        self.extraction_timeout_ms = ms;
        self
    }

    /// Changes the overall time limit of the helper process.
    pub fn with_process_timeout(mut self, timeout: Duration) -> Self {
        self.process_timeout = timeout;
        self
    }

    /// `apply-nook-pdf --version`.
    pub fn versions(&self) -> Result<EngineVersions> {
        let out = crate::util::quiet_command(&self.path).arg("--version").output()?;
        if !out.status.success() {
            return Err(CoreError::Engine(String::from_utf8_lossy(&out.stderr).into_owned()));
        }
        serde_json::from_slice(&out.stdout).map_err(|e| CoreError::Engine(e.to_string()))
    }
}

impl PdfEngine for HelperEngine {
    fn generate(&self, doc: &ResumeDoc) -> Result<GenerateOutcome> {
        let request = serde_json::to_vec(&GenerateRequest {
            doc: doc.clone(),
            extraction_timeout_ms: self.extraction_timeout_ms,
        })?;
        let mut child = crate::util::quiet_command(&self.path)
            .arg("generate")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| CoreError::Engine(format!("cannot start {}: {e}", self.path.display())))?;
        let mut stdin = child.stdin.take().expect("piped stdin");
        let writer = std::thread::spawn(move || stdin.write_all(&request));
        let mut stdout = child.stdout.take().expect("piped stdout");
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            stdout.read_to_end(&mut buf).map(|_| buf)
        });
        let deadline = Instant::now() + self.process_timeout;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CoreError::Engine("pdf helper timed out".into()));
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        let _ = writer.join();
        let stdout = reader
            .join()
            .map_err(|_| CoreError::Engine("reader thread panicked".into()))??;
        if !status.success() {
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_string(&mut err);
            }
            return Err(CoreError::Engine(format!("pdf helper exited with {status}: {err}")));
        }
        let response: GenerateResponse =
            serde_json::from_slice(&stdout).map_err(|e| CoreError::Engine(format!("invalid helper answer: {e}")))?;
        Ok(response.outcome)
    }
}

/// Behaviour of the [`FakeEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeBehavior {
    /// PDF produced, text extracted, verdict `Legible`.
    Legible,
    /// PDF produced, extraction timed out, verdict `Inconclusive`.
    Inconclusive,
    /// PDF produced, relevant text lost, verdict `Failed`.
    FailedLegibility,
    /// No PDF (render stage failed).
    RenderFailure,
    /// The engine cannot be run (`Err`).
    Unavailable,
}

/// Deterministic engine for tests: the bytes depend on the document and on `variant`
/// (bump it to simulate a renderer update that changes the bytes).
#[derive(Debug)]
pub struct FakeEngine {
    state: Mutex<(FakeBehavior, u32, u32)>,
}

impl FakeEngine {
    /// Fake engine with a fixed behaviour.
    pub fn new(behavior: FakeBehavior) -> Self {
        FakeEngine {
            state: Mutex::new((behavior, 0, 0)),
        }
    }

    /// Changes the behaviour for the next calls.
    pub fn set_behavior(&self, behavior: FakeBehavior) {
        self.state.lock().expect("fake lock").0 = behavior;
    }

    /// Changes the byte variant (renderer/template "update").
    pub fn set_variant(&self, variant: u32) {
        self.state.lock().expect("fake lock").1 = variant;
    }

    /// Number of `generate` calls so far.
    pub fn calls(&self) -> u32 {
        self.state.lock().expect("fake lock").2
    }

    /// Versions reported by the fake.
    pub fn versions(variant: u32) -> EngineVersions {
        EngineVersions {
            engine: format!("fake-engine {variant}"),
            template: "classic-2".into(),
            fonts: "inter-4".into(),
            extractor: "fake-extract 1".into(),
            rules: apply_nook_pdf_model::RULES_VERSION.into(),
        }
    }
}

/// Plain text a perfect extraction would return for `doc`.
pub fn doc_text(doc: &ResumeDoc) -> String {
    let mut lines = vec![doc.name.clone()];
    lines.extend(doc.headline.clone());
    lines.extend(doc.contact.iter().cloned());
    for s in &doc.sections {
        lines.push(s.title.clone());
        for e in &s.entries {
            lines.push(e.title.clone());
            lines.extend(e.subtitle.clone());
            lines.extend(e.period.clone());
            lines.extend(e.text.clone());
            lines.extend(e.bullets.iter().map(|b| format!("• {b}")));
            if !e.tags.is_empty() {
                lines.push(e.tags.join(", "));
            }
        }
    }
    lines.join("\n")
}

fn report(verdict: LegibilityVerdict, lost: Vec<String>) -> LegibilityReport {
    let status = match verdict {
        LegibilityVerdict::Legible => CheckStatus::Pass,
        LegibilityVerdict::Inconclusive => CheckStatus::Warn,
        LegibilityVerdict::Failed => CheckStatus::Fail,
    };
    LegibilityReport {
        verdict,
        checks: vec![LegibilityCheck {
            code: CheckCode::TextExtracted,
            status,
            detail: None,
        }],
        lost_fragments: lost,
    }
}

impl PdfEngine for FakeEngine {
    fn generate(&self, doc: &ResumeDoc) -> Result<GenerateOutcome> {
        let (behavior, variant) = {
            let mut s = self.state.lock().expect("fake lock");
            s.2 += 1;
            (s.0, s.1)
        };
        let text = doc_text(doc);
        let bytes = format!("%PDF-1.7\n% fake variant {variant}\n{text}\n%%EOF").into_bytes();
        let generated = |extraction: Extraction, legibility: LegibilityReport| GenerateOutcome::Generated {
            pdf_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
            sha256: crate::util::sha256_hex(&bytes),
            pages: 1,
            versions: FakeEngine::versions(variant),
            extraction,
            legibility,
        };
        Ok(match behavior {
            FakeBehavior::Legible => generated(Extraction::Ok { text }, report(LegibilityVerdict::Legible, vec![])),
            FakeBehavior::Inconclusive => {
                generated(Extraction::TimedOut, report(LegibilityVerdict::Inconclusive, vec![]))
            }
            FakeBehavior::FailedLegibility => {
                let lost: Vec<String> = expected_fragments(doc).into_iter().skip(1).take(2).collect();
                let mut partial = text.clone();
                for l in &lost {
                    partial = partial.replace(l.as_str(), "");
                }
                generated(Extraction::Ok { text: partial }, report(LegibilityVerdict::Failed, lost))
            }
            FakeBehavior::RenderFailure => GenerateOutcome::Failed {
                stage: FailureStage::Render,
                message: "fake render failure".into(),
            },
            FakeBehavior::Unavailable => return Err(CoreError::Engine("fake engine unavailable".into())),
        })
    }
}
