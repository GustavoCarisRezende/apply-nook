//! End-to-end check with the real `apply-nook-pdf` helper. Skipped when the helper has
//! not been built (set `APPLY_NOOK_PDF_BIN` or build `apply-nook-pdf` in the same target dir).

mod common;

use apply_nook_core::generation::ManualGeneration;
use apply_nook_core::pdf_engine::HelperEngine;
use apply_nook_core::*;
use common::*;

#[test]
fn real_helper_generates_and_analyses_an_approved_revision() {
    let Ok(engine) = HelperEngine::locate() else {
        eprintln!("apply-nook-pdf not built: skipping");
        return;
    };
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Desenvolvedora Front-end Sênior", "Rota Fintech");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    match s.generate_for_download(&rev.id, &engine).unwrap() {
        ManualGeneration::Ready { generation, bytes, decision, .. } => {
            eprintln!("helper {:?}: {} bytes", generation.versions, bytes.len());
            assert!(bytes.starts_with(b"%PDF"));
            assert_eq!(util::sha256_hex(&bytes), generation.sha256);
            assert_eq!(generation.verdict, generation::Verdict::Legible, "{:?}", generation.legibility);
            assert!(decision.allows());
            assert!(matches!(generation.coverage, generation::Coverage::Available { .. }), "{:?}", generation.coverage);
        }
        other => panic!("{other:?}"),
    }
}
