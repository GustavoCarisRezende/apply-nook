//! `apply-nook-pdf`: PDF helper executable.
//!
//! - `apply-nook-pdf generate`: reads a `GenerateRequest` (JSON) from stdin and
//!   writes a `GenerateResponse` (JSON) to stdout.
//! - `apply-nook-pdf --version`: prints the `EngineVersions` JSON.
//! - `apply-nook-pdf render <in.json> <out.pdf>`: development helper; `in.json`
//!   holds a `ResumeDoc` or a `GenerateRequest`. Prints the analysis to stderr.

use std::io::{Read, Write};

use anyhow::{bail, Context, Result};
use apply_nook_pdf::{generate, versions};
use apply_nook_pdf_model::{GenerateOutcome, GenerateRequest, ResumeDoc};
use base64::Engine as _;

/// Default extraction time limit for `render`.
const DEFAULT_TIMEOUT_MS: u64 = 10_000;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] | ["version"] => print_json(&versions()),
        ["generate"] => cmd_generate(),
        ["render", input, output] => cmd_render(input, output),
        _ => {
            eprintln!("usage: apply-nook-pdf generate | --version | render <in.json> <out.pdf>");
            std::process::exit(2);
        }
    }
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

fn cmd_generate() -> Result<()> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).context("reading stdin")?;
    let req: GenerateRequest = serde_json::from_str(&input).context("invalid GenerateRequest")?;
    print_json(&generate(&req))
}

fn cmd_render(input: &str, output: &str) -> Result<()> {
    let raw = std::fs::read_to_string(input).with_context(|| format!("reading {input}"))?;
    let req = match serde_json::from_str::<GenerateRequest>(&raw) {
        Ok(req) => req,
        Err(_) => GenerateRequest {
            doc: serde_json::from_str::<ResumeDoc>(&raw).context("expected a ResumeDoc or a GenerateRequest")?,
            extraction_timeout_ms: DEFAULT_TIMEOUT_MS,
        },
    };
    let started = std::time::Instant::now();
    let response = generate(&req);
    match response.outcome {
        GenerateOutcome::Failed { stage, message } => bail!("{stage:?}: {message}"),
        GenerateOutcome::Generated { pdf_base64, pages, extraction, legibility, sha256, .. } => {
            let bytes = base64::engine::general_purpose::STANDARD.decode(pdf_base64)?;
            std::fs::write(output, &bytes).with_context(|| format!("writing {output}"))?;
            eprintln!("{output}: {pages} page(s), sha256 {sha256}, {:?}", started.elapsed());
            eprintln!("{}", serde_json::to_string_pretty(&legibility)?);
            if let apply_nook_pdf_model::Extraction::Ok { text } = extraction {
                eprintln!("--- extracted text ---\n{text}");
            }
            Ok(())
        }
    }
}
