//! End-to-end tests of the helper: render with Typst, extract with
//! pdf-extract and check legibility.

use std::time::{Duration, Instant};

use apply_nook_pdf::{extract_text, generate, render, sha256_hex};
use apply_nook_pdf_model::{
    CheckStatus, DocEntry, DocSection, Extraction, GenerateOutcome, GenerateRequest, LegibilityReport,
    LegibilityVerdict, ResumeDoc, SectionKind,
};
use base64::Engine as _;

fn fixture(name: &str) -> ResumeDoc {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

struct Generated {
    bytes: Vec<u8>,
    pages: u32,
    text: String,
    legibility: LegibilityReport,
    elapsed: Duration,
}

fn run(doc: ResumeDoc) -> Generated {
    let started = Instant::now();
    let response = generate(&GenerateRequest { doc, extraction_timeout_ms: 20_000 });
    let elapsed = started.elapsed();
    match response.outcome {
        GenerateOutcome::Generated { pdf_base64, sha256, pages, extraction, legibility, versions } => {
            let bytes = base64::engine::general_purpose::STANDARD.decode(pdf_base64).unwrap();
            assert_eq!(sha256, sha256_hex(&bytes));
            assert_eq!(sha256.len(), 64);
            assert_eq!(versions.engine, "typst 0.15.1");
            let Extraction::Ok { text } = extraction else { panic!("extraction failed: {extraction:?}") };
            Generated { bytes, pages, text, legibility, elapsed }
        }
        GenerateOutcome::Failed { stage, message } => panic!("{stage:?}: {message}"),
    }
}

/// Asserts that the needles appear in the text in this order.
fn assert_in_order(text: &str, needles: &[&str]) {
    let mut from = 0;
    for needle in needles {
        match text[from..].find(needle) {
            Some(i) => from += i + needle.len(),
            None => panic!("{needle:?} missing or out of order in:\n{text}"),
        }
    }
}

#[test]
fn pt_br_two_page_resume_is_legible() {
    let g = run(fixture("resume-pt-BR.json"));
    println!("pt-BR: {} pages, {} bytes, generated and analyzed in {:?}", g.pages, g.bytes.len(), g.elapsed);
    assert_eq!(g.pages, 2);
    assert_eq!(g.legibility.verdict, LegibilityVerdict::Legible, "{:#?}", g.legibility);
    assert!(g.legibility.lost_fragments.is_empty());
    assert!(g.legibility.checks.iter().all(|c| c.status == CheckStatus::Pass), "{:#?}", g.legibility);
    assert_in_order(
        &g.text,
        &[
            "Ana Conceição Araújo",
            "ana.araujo@example.com",
            "linkedin.com/in/ana-araujo",
            "Experiência",
            "jan 2021 – atual",
            "C++ para C# e .NET",
            "Desenvolvedora de software",
            "mar 2018 – dez 2020",
            "Projetos",
            "Competências",
            "Formação",
            "Idiomas",
            "Certificações",
            "Trabalho voluntário",
            "https://ana-araujo.dev/portfolio",
        ],
    );
    assert!(g.text.contains('•'), "bullet glyphs survive");
    assert!(g.elapsed < Duration::from_secs(10), "generation took {:?}", g.elapsed);
}

#[test]
fn en_us_resume_is_legible() {
    let g = run(fixture("resume-en-US.json"));
    println!("en-US: {} page(s), generated and analyzed in {:?}", g.pages, g.elapsed);
    assert_eq!(g.legibility.verdict, LegibilityVerdict::Legible, "{:#?}", g.legibility);
    assert_in_order(&g.text, &["John Carter", "Experience", "Jan 2021 – Present", "C++ to C# on .NET 8", "Skills", "Education", "https://jcarter.dev"]);
}

/// A fragment that starts at the end of page 1 and ends at the start of page 2.
fn fragment_split_by_page_break(doc: &ResumeDoc, bytes: &[u8]) -> Option<String> {
    let pages = pdf_extract::extract_text_from_mem_by_pages(bytes).unwrap();
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (first, second) = (squash(&pages[0]), squash(&pages[1]));
    apply_nook_pdf_model::expected_fragments(doc).into_iter().find(|f| {
        let words: Vec<&str> = f.split_whitespace().collect();
        (1..words.len()).any(|k| first.ends_with(&words[..k].join(" ")) && second.starts_with(&words[k..].join(" ")))
    })
}

#[test]
fn content_crossing_the_page_break_is_extracted_in_order() {
    let filler = "Coordenação de uma iniciativa de qualidade com revisão de requisitos, testes de aceitação, \
                  documentação de decisões e acompanhamento de indicadores junto às áreas de negócio e de atendimento.";
    // A long project paragraph, pushed down by extra bullets until the page
    // break falls inside it (Typst keeps short list items whole).
    let split = (1..=12).find_map(|n| {
        let mut doc = fixture("resume-pt-BR.json");
        doc.sections[1].entries[0].text = Some([filler; 6].join(" "));
        for i in 1..=n {
            doc.sections[0].entries[1].bullets.push(format!("Ação {i}: {filler}"));
        }
        let g = run(doc.clone());
        assert_eq!(g.legibility.verdict, LegibilityVerdict::Legible, "{:#?}", g.legibility);
        fragment_split_by_page_break(&doc, &g.bytes).map(|f| (n, f))
    });
    let (n, fragment) = split.expect("some paragraph crosses the page break");
    println!("with {n} extra bullet(s), a {}-char paragraph crosses the page break", fragment.len());
}

#[test]
fn person_text_is_never_evaluated_as_markup() {
    let doc = ResumeDoc {
        lang: apply_nook_pdf_model::DocLang::EnUs,
        name: "Eve #panic(\"x\") *Bold* $x^2$".into(),
        headline: Some("<script> // not a comment ] [".into()),
        contact: vec!["eve@example.com".into()],
        sections: vec![DocSection {
            kind: SectionKind::Skills,
            title: "Skills".into(),
            entries: vec![DocEntry { tags: vec!["C++".into(), "#include".into(), "@ref".into()], ..Default::default() }],
        }],
    };
    let g = run(doc);
    assert_eq!(g.legibility.verdict, LegibilityVerdict::Legible, "{:#?}\n{}", g.legibility, g.text);
    assert!(g.text.contains("Eve #panic(\"x\") *Bold* $x^2$"), "{}", g.text);
}

#[test]
fn rendering_is_reproducible() {
    let a = render(&fixture("resume-en-US.json")).unwrap();
    let b = render(&fixture("resume-en-US.json")).unwrap();
    assert_eq!(sha256_hex(&a.bytes), sha256_hex(&b.bytes));
}

#[test]
fn extractor_failures_are_reported() {
    assert!(matches!(extract_text(b"not a pdf", Duration::from_secs(5)), Extraction::Error { .. }));
    let pdf = render(&fixture("resume-en-US.json")).unwrap();
    assert_eq!(extract_text(&pdf.bytes, Duration::ZERO), Extraction::TimedOut);
}

#[test]
fn cli_generate_and_version() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let bin = env!("CARGO_BIN_EXE_apply-nook-pdf");

    let out = Command::new(bin).arg("--version").output().unwrap();
    assert!(out.status.success());
    let versions: apply_nook_pdf_model::EngineVersions = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(versions.template, "classic-2");

    let req = GenerateRequest { doc: fixture("resume-en-US.json"), extraction_timeout_ms: 20_000 };
    let mut child = Command::new(bin).arg("generate").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(&serde_json::to_vec(&req).unwrap()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let resp: apply_nook_pdf_model::GenerateResponse = serde_json::from_slice(&out.stdout).unwrap();
    assert!(matches!(resp.outcome, GenerateOutcome::Generated { .. }));
}

#[test]
fn ats_comparison_on_real_extracted_text() {
    use apply_nook_ats::{compare_at, extract_requirements, merge_vocab, Classification, CompareInput, Lang};
    let g = run(fixture("resume-pt-BR.json"));
    let job = "Requisitos\n- Pelo menos cinco anos de experiência com Java\n- Experiência com Kotlin e PostgreSQL\n\
               - C++ ou Go\n\nDiferenciais\n- Experiência com Terraform";
    let vocab = merge_vocab(&[]);
    let reqs = extract_requirements(job, Lang::PtBr, &vocab);
    let input = CompareInput { requirements: &reqs, pdf_text: &g.text, lang: Lang::PtBr, vocab: &vocab, lost_fragments: &[], profile_skills: &[], described_skills: None };
    let classes: Vec<Classification> = compare_at(&input, 2026, 12).into_iter().map(|f| f.classification).collect();
    // Java: jan 2021 – atual (6 years); Kotlin+PostgreSQL in the 2018–2020 entry;
    // C++ in the first entry; Terraform absent.
    assert_eq!(classes, vec![Classification::Covered, Classification::Covered, Classification::Covered, Classification::Missing]);
}

#[test]
fn only_marked_lines_get_a_bullet() {
    let doc = ResumeDoc {
        lang: apply_nook_pdf_model::DocLang::EnUs,
        name: "Ana Prado".into(),
        headline: None,
        contact: vec!["ana@example.com".into()],
        sections: vec![DocSection {
            kind: SectionKind::Experience,
            title: "Experience".into(),
            entries: vec![DocEntry {
                title: "Developer".into(),
                bullets: vec!["Payments team.".into(), "Built the checkout".into(), "Payments again.".into()],
                unmarked: vec![0, 2],
                ..Default::default()
            }],
        }],
    };
    let g = run(doc);
    assert_eq!(g.legibility.verdict, LegibilityVerdict::Legible, "{:#?}\n{}", g.legibility, g.text);
    let line = |words: &str| g.text.lines().find(|l| l.contains(words)).unwrap_or_else(|| panic!("{words:?} in:\n{}", g.text)).trim().to_owned();
    assert_eq!(line("Payments team."), "Payments team.");
    assert!(line("Built the checkout").starts_with('•'), "{}", g.text);
    // A plain line right after a list item does not join it.
    assert_eq!(line("Payments again."), "Payments again.");
}
