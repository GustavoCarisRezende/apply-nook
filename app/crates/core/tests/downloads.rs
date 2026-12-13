mod common;

use apply_nook_core::downloads::*;
use apply_nook_core::generation::*;
use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine, PdfEngine};
use apply_nook_core::profile::ProfileItemKind;
use apply_nook_core::resumes::{DraftInput, DraftItem};
use apply_nook_core::*;
use chrono::Duration;
use common::*;

fn ready(m: ManualGeneration) -> (Generation, Vec<u8>, DownloadDecision) {
    match m {
        ManualGeneration::Ready { generation, bytes, decision, .. } => (generation, bytes, decision),
        other => panic!("{other:?}"),
    }
}

fn second_version(s: &Store, app: &str, ids: &Ids) -> resumes::Revision {
    let mut c = s.prepare_new_version(app).unwrap().content;
    c.sections[0].items.push(DraftItem::new(ProfileItemKind::Experience, &ids.atlas));
    let v2 = s.create_resume_version(app, DraftInput { content: c, ..Default::default() }, &UI).unwrap();
    s.approve_revision(&v2.id, None, &UI).unwrap().revision
}

#[test]
fn saved_file_hash_matches_generation_and_has_no_effect_on_presumption() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let (g, bytes, decision) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(decision, DownloadDecision::Allowed);
    let dest = dir.path().join("Marina - Rota.pdf");
    let intent = s.begin_download(&g.id, &dest).unwrap();
    assert_eq!(intent.state, DownloadState::Intent);
    let DownloadOutcome::Saved { record } = s.finalize_download(&intent.id, &bytes).unwrap() else { panic!() };
    assert_eq!(record.state, DownloadState::Completed);
    assert_eq!(util::sha256_hex(&std::fs::read(&dest).unwrap()), g.sha256);
    assert_eq!(record.file_name, "Marina - Rota.pdf");
    // Only the destination received the PDF (no temp files left).
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    let subs_before = s.list_submissions(&app.id).unwrap();
    // Download from history after a new version: same presumption state.
    let v2 = second_version(&s, &app.id, &ids);
    let _ = v2;
    let (g_hist, bytes, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert!(g_hist.historical);
    let intent = s.begin_download(&g_hist.id, &dir.path().join("hist.pdf")).unwrap();
    s.finalize_download(&intent.id, &bytes).unwrap();
    assert_eq!(s.list_submissions(&app.id).unwrap(), subs_before);
    assert_eq!(s.list_downloads(&app.id).unwrap().len(), 2);
}

#[test]
fn proven_failure_blocks_revision_and_its_substitutes_until_conclusive() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let v1 = approved(&s, &app.id, &ids);
    // Background generation fails legibility; bytes are dropped.
    s.request_generation(&v1.id, None).unwrap();
    let engine = FakeEngine::new(FakeBehavior::FailedLegibility);
    s.process_next_job(&engine).unwrap();
    // Renderer update: regeneration of v1 is inconclusive → still blocked.
    engine.set_variant(1);
    engine.set_behavior(FakeBehavior::Inconclusive);
    let (g, _, d) = ready(s.generate_for_download(&v1.id, &engine).unwrap());
    assert!(matches!(d, DownloadDecision::Blocked(BlockReason::RequiresConclusiveVerification { failed_revision_number: 1, .. })));
    assert_eq!(s.begin_download(&g.id, std::path::Path::new("/tmp/x.pdf")).unwrap_err().code(), Some(Code::DownloadBlocked));
    // A substitute revision is also blocked when inconclusive.
    let v2 = second_version(&s, &app.id, &ids);
    let (_, _, d) = ready(s.generate_for_download(&v2.id, &engine).unwrap());
    assert!(!d.allows());
    // Conclusive legible bytes are released; the failure stays in history.
    engine.set_behavior(FakeBehavior::Legible);
    let (g2, _, d) = ready(s.generate_for_download(&v2.id, &engine).unwrap());
    assert_eq!(d, DownloadDecision::Allowed);
    assert_eq!(s.download_decision(&g2.id).unwrap(), DownloadDecision::Allowed);
    // The original, from history, stays blocked when inconclusive.
    engine.set_behavior(FakeBehavior::Inconclusive);
    let (_, _, d) = ready(s.generate_for_download(&v1.id, &engine).unwrap());
    assert!(!d.allows());
    assert!(s.list_generations(&app.id).unwrap().iter().any(|g| g.verdict == Verdict::Failed));
}

#[test]
fn renderer_update_between_background_and_download_keeps_both_generations() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    s.request_generation(&rev.id, None).unwrap();
    s.process_next_job(&engine).unwrap();
    engine.set_variant(2);
    let (g2, bytes, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    let gens = s.list_generations(&app.id).unwrap();
    assert_eq!(gens.len(), 2);
    assert_ne!(gens[0].sha256, gens[1].sha256);
    assert!(gens[1].background && !gens[0].background);
    assert_eq!(util::sha256_hex(&bytes), g2.sha256);
}

#[test]
fn failure_published_while_dialog_is_open_blocks_the_final_write() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let v1 = approved(&s, &app.id, &ids);
    s.request_generation(&v1.id, None).unwrap();
    let leased = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    // Substitute revision generated inconclusive: allowed with warning.
    let v2 = second_version(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Inconclusive);
    let (g, bytes, d) = ready(s.generate_for_download(&v2.id, &engine).unwrap());
    assert_eq!(d, DownloadDecision::AllowedWithWarning);
    let dest = dir.path().join("cv.pdf");
    let intent = s.begin_download(&g.id, &dest).unwrap();
    // The background failure of the origin revision is published meanwhile.
    let failing = FakeEngine::new(FakeBehavior::FailedLegibility);
    s.publish_job(&leased.job.id, &leased.attempt_token, failing.generate(&leased.doc)).unwrap();
    let out = s.finalize_download(&intent.id, &bytes).unwrap();
    assert!(matches!(out, DownloadOutcome::Blocked { decision: DownloadDecision::Blocked(_) }));
    assert!(!dest.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn write_failure_preserves_previous_file_and_record_failure_is_recoverable() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let (g, bytes, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    let dest = dir.path().join("cv.pdf");
    std::fs::write(&dest, b"previous file").unwrap();
    let intent = s.begin_download(&g.id, &dest).unwrap();
    let faults = DownloadFaults { fail_write: true, ..Default::default() };
    assert!(s.finalize_download_with_faults(&intent.id, &bytes, faults).is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), b"previous file");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "temp removed");
    // Retry, now with a failure of the final record after the file was published.
    let faults = DownloadFaults { fail_final_record: true, ..Default::default() };
    let out = s.finalize_download_with_faults(&intent.id, &bytes, faults).unwrap();
    let DownloadOutcome::SavedReferencePending { intent_id, path } = out else { panic!("{out:?}") };
    assert_eq!(path, dest);
    assert_eq!(s.pending_download_references().unwrap().len(), 1);
    // Wrong file is refused; the saved one completes the reference.
    let other = dir.path().join("other.pdf");
    std::fs::write(&other, b"nope").unwrap();
    assert_eq!(s.recover_download_reference(&intent_id, &other).unwrap_err().code(), Some(Code::HashMismatch));
    let rec = s.recover_download_reference(&intent_id, &dest).unwrap();
    assert_eq!(rec.state, DownloadState::Completed);
    assert!(s.pending_download_references().unwrap().is_empty());
}

#[test]
fn cancelled_download_keeps_presumption_and_wrong_bytes_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    s.change_status(&app.id, None, ApplicationStatus::Preparing, None, None, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let (g, _, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    let intent = s.begin_download(&g.id, &dir.path().join("a.pdf")).unwrap();
    assert_eq!(s.finalize_download(&intent.id, b"tampered").unwrap_err().code(), Some(Code::HashMismatch));
    s.cancel_download(&intent.id).unwrap();
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
    assert!(s.list_submissions(&app.id).unwrap()[0].needs_documenting());
    assert!(s.get_revision(&rev.id).unwrap().is_current());
}
