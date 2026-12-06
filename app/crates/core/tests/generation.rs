mod common;

use apply_nook_core::events::{EventData, StatusReason};
use apply_nook_core::generation::*;
use apply_nook_core::mcp::{ClientKind, Scope};
use apply_nook_core::notifications::{NotificationKind, NotificationState};
use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine};
use apply_nook_core::profile::*;
use apply_nook_core::resumes::{DraftInput, DraftItem, ResumeSection};
use apply_nook_core::submissions::{SubmissionDetails, SubmissionState};
use apply_nook_core::*;
use chrono::Duration;
use common::*;

fn ready(m: ManualGeneration) -> (Generation, Option<submissions::Submission>, downloads::DownloadDecision) {
    match m {
        ManualGeneration::Ready { generation, presumed, decision, .. } => (generation, presumed, decision),
        other => panic!("{other:?}"),
    }
}

fn presumptions(s: &Store, app: &str) -> Vec<submissions::Submission> {
    s.list_submissions(app)
        .unwrap()
        .into_iter()
        .filter(|x| x.source == submissions::SubmissionSource::Generation)
        .collect()
}

fn setup(status: ApplicationStatus) -> (Store, std::sync::Arc<FixedClock>, Ids, applications::Application) {
    let (s, c) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Desenvolvedora Front-end Sênior", "Rota Fintech");
    if status != ApplicationStatus::Saved {
        s.change_status(&app.id, None, status, None, None, &UI).unwrap();
    }
    (s, c, ids, app)
}

#[test]
fn first_eligible_generation_presumes_submission_and_regeneration_keeps_it() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let (g1, presumed, decision) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(decision, downloads::DownloadDecision::Allowed);
    assert!(!g1.historical);
    let p = presumed.expect("presumed");
    assert_eq!(p.state, SubmissionState::Presumed);
    assert_eq!(p.revision_number, Some(1));
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
    let ev = s.list_events(&app.id).unwrap();
    assert!(ev.iter().any(|e| matches!(e.data, EventData::StatusChanged { reason: StatusReason::PresumedSubmission, revision_number: Some(1), .. })));

    // "Gerar de novo": same revision keeps the record, an interview stays in process.
    s.change_status(&app.id, None, ApplicationStatus::InProcess, None, None, &UI).unwrap();
    let (g2, presumed, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert!(presumed.is_none());
    assert_eq!(g2.number, 2);
    assert_eq!(presumptions(&s, &app.id).len(), 1);
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::InProcess);
    assert_eq!(s.list_generations(&app.id).unwrap().len(), 2);
}

#[test]
fn blocked_generation_preserves_status_until_an_eligible_one() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::FailedLegibility);
    let (g, presumed, decision) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(g.verdict, Verdict::Failed);
    assert!(presumed.is_none());
    assert!(!decision.allows());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Preparing);
    // An inconclusive regeneration of a revision with a proven failure stays blocked.
    engine.set_behavior(FakeBehavior::Inconclusive);
    let (_, presumed, decision) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert!(presumed.is_none() && !decision.allows());
    // A conclusive legible generation releases the bytes and applies the presumption.
    engine.set_behavior(FakeBehavior::Legible);
    let (_, presumed, decision) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert!(presumed.is_some() && decision.allows());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
    // A later failure keeps the history.
    engine.set_behavior(FakeBehavior::FailedLegibility);
    ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(presumptions(&s, &app.id)[0].state, SubmissionState::Presumed);
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
}

#[test]
fn supersede_then_discard_restores_previous_status_and_regeneration_keeps_decision() {
    let (s, _, ids, app) = setup(ApplicationStatus::Saved);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let v1 = approved(&s, &app.id, &ids);
    ready(s.generate_for_download(&v1.id, &engine).unwrap());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
    let mut c = s.prepare_new_version(&app.id).unwrap().content;
    c.sections[0].items.push(DraftItem::new(ProfileItemKind::Experience, &ids.atlas));
    let v2 = s.create_resume_version(&app.id, DraftInput { content: c, ..Default::default() }, &UI).unwrap();
    let v2 = s.approve_revision(&v2.id, None, &UI).unwrap().revision;
    let (_, p2, _) = ready(s.generate_for_download(&v2.id, &engine).unwrap());
    let p2 = p2.unwrap();
    let all = presumptions(&s, &app.id);
    assert_eq!(all.iter().filter(|x| x.state == SubmissionState::Presumed).count(), 1);
    assert!(all.iter().any(|x| x.state == SubmissionState::Superseded && x.revision_number == Some(1)));
    // Discard the newest: the presumption chain was the only cause of Sent → Saved.
    let d = s.discard_presumed_submission(&p2.id, &UI).unwrap();
    assert_eq!(d.state, SubmissionState::Discarded);
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Saved);
    // Regenerating the discarded revision preserves the decision.
    let (_, again, _) = ready(s.generate_for_download(&v2.id, &engine).unwrap());
    assert!(again.is_none());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Saved);
    // The person can still document a submission of that version later.
    let doc = s
        .register_submission(
            &app.id,
            SubmissionDetails { channel: Some("E-mail".into()), document: Some(submissions::DocumentRef::Revision { revision_id: v2.id.clone() }), ..Default::default() },
            &UI,
        )
        .unwrap();
    assert!(!doc.document_pending);
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
}

#[test]
fn discard_keeps_status_after_later_transition_or_documented_submission() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let rev = approved(&s, &app.id, &ids);
    let (_, p, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    s.change_status(&app.id, None, ApplicationStatus::InProcess, None, None, &UI).unwrap();
    s.change_status(&app.id, None, ApplicationStatus::Sent, None, Some("correção".into()), &UI).unwrap();
    s.discard_presumed_submission(&p.unwrap().id, &UI).unwrap();
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);

    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let (_, p, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    s.register_submission(&app.id, SubmissionDetails::default(), &UI).unwrap();
    s.discard_presumed_submission(&p.unwrap().id, &UI).unwrap();
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
}

#[test]
fn documenting_a_presumed_submission_keeps_the_generation_reference() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let rev = approved(&s, &app.id, &ids);
    let (g, p, _) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    let doc = s
        .document_submission(&p.unwrap().id, SubmissionDetails { sent_on: Some(date(2026, 12, 5)), channel: Some("Gupy".into()), ..Default::default() }, &UI)
        .unwrap();
    assert_eq!(doc.state, SubmissionState::Documented);
    assert_eq!(doc.generation_id.as_deref(), Some(g.id.as_str()));
    // Acceptance "Preservar a referência do envio": a new profile edit and PDF B keep it.
    s.update_identity(IdentityInput { display_name: "Marina D.".into(), ..Default::default() }, None).unwrap();
    s.approve_revision(&rev.id, None, &UI).unwrap();
    ready(s.generate_for_download(&rev.id, &engine).unwrap());
    let again = s.get_submission(&doc.id).unwrap();
    assert_eq!(again.generation_id.as_deref(), Some(g.id.as_str()));
    assert_eq!(again.generation_number, Some(1));
}

#[test]
fn archiving_during_generation_makes_the_result_historical() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let job = s.request_generation(&rev.id, Some(rev.version)).unwrap();
    assert_eq!(job.state, JobState::Pending);
    let leased = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    s.archive_application(&app.id, &UI).unwrap();
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let out = s.publish_job(&leased.job.id, &leased.attempt_token, engine.generate_doc(&leased.doc)).unwrap();
    let PublishOutcome::Published { generation, presumed } = out else { panic!("{out:?}") };
    assert!(generation.historical && generation.background);
    assert!(presumed.is_none());
    let app2 = s.unarchive_application(&app.id, &UI).unwrap();
    assert_eq!(app2.status, ApplicationStatus::Preparing);
    assert_eq!(s.list_generations(&app.id).unwrap().len(), 1);
}

trait GenDoc {
    fn generate_doc(&self, doc: &apply_nook_pdf_model::ResumeDoc) -> Result<apply_nook_pdf_model::GenerateOutcome>;
}
impl GenDoc for FakeEngine {
    fn generate_doc(&self, doc: &apply_nook_pdf_model::ResumeDoc) -> Result<apply_nook_pdf_model::GenerateOutcome> {
        apply_nook_core::pdf_engine::PdfEngine::generate(self, doc)
    }
}

#[test]
fn editing_a_used_source_after_request_publishes_historical_with_approved_copy() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    s.request_generation(&rev.id, None).unwrap();
    s.update_identity(IdentityInput { display_name: "Outro Nome".into(), ..Default::default() }, None).unwrap();
    let leased = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    assert_eq!(leased.doc.name, "Marina Duarte", "the accepted job uses the approved copy");
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let PublishOutcome::Published { generation, presumed } =
        s.publish_job(&leased.job.id, &leased.attempt_token, engine.generate_doc(&leased.doc)).unwrap()
    else {
        panic!()
    };
    assert!(generation.historical);
    assert!(presumed.is_none());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Preparing);
}

#[test]
fn editing_an_unused_source_keeps_the_revision_current() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    s.request_generation(&rev.id, None).unwrap();
    s.update_experience(&ids.atlas, ExperienceInput { role: "Outro".into(), org: "Atlas".into(), start: YearMonth::new(2019, 1), end: YearMonth::new(2020, 1), ..Default::default() }, None)
        .unwrap();
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let out = s.process_next_job(&engine).unwrap().unwrap();
    let PublishOutcome::Published { generation, presumed } = out.publish else { panic!() };
    assert!(!generation.historical);
    assert!(presumed.is_some());
}

#[test]
fn deleting_the_application_cancels_open_jobs() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let job = s.request_generation(&rev.id, None).unwrap();
    let leased = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    let out = s.delete_application(&app.id).unwrap();
    assert_eq!(out.cancelled_jobs, 1);
    let job = s.get_job(&job.id).unwrap();
    assert_eq!(job.state, JobState::Cancelled);
    assert_eq!(job.cancel_reason, Some(CancelReason::ApplicationDeleted));
    assert!(job.application_id.is_none());
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let res = s.publish_job(&job.id, &leased.attempt_token, engine.generate_doc(&leased.doc)).unwrap();
    assert!(matches!(res, PublishOutcome::Discarded { .. }));
    assert!(s.get_application(&app.id).is_err());
}

#[test]
fn cancel_wins_before_publication_and_preserves_a_finished_result() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    s.request_generation(&rev.id, None).unwrap();
    let leased = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    assert!(matches!(s.cancel_job(&leased.job.id).unwrap(), CancelOutcome::Cancelled { .. }));
    let res = s.publish_job(&leased.job.id, &leased.attempt_token, engine.generate_doc(&leased.doc)).unwrap();
    assert!(matches!(res, PublishOutcome::Discarded { .. }));
    assert!(s.list_generations(&app.id).unwrap().is_empty());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Preparing);

    let job = s.request_generation(&rev.id, None).unwrap();
    s.process_next_job(&engine).unwrap().unwrap();
    assert!(matches!(s.cancel_job(&job.id).unwrap(), CancelOutcome::AlreadyFinished { .. }));
    assert_eq!(s.get_job(&job.id).unwrap().state, JobState::Done);
}

#[test]
fn expired_lease_is_resumed_and_only_the_current_attempt_publishes_once() {
    let (s, clock, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    s.request_generation(&rev.id, None).unwrap();
    let first = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    assert!(s.acquire_job(Duration::seconds(60)).unwrap().is_none(), "exclusive while leased");
    clock.advance(Duration::seconds(120));
    let second = s.acquire_job(Duration::seconds(60)).unwrap().unwrap();
    assert_eq!(second.job.id, first.job.id);
    assert_eq!(second.job.attempts, 2);
    assert!(!s.extend_lease(&first.job.id, &first.attempt_token, JobStage::Analyzing, Duration::seconds(60)).unwrap());
    let stale = s.publish_job(&first.job.id, &first.attempt_token, engine.generate_doc(&first.doc)).unwrap();
    assert!(matches!(stale, PublishOutcome::Discarded { .. }));
    let ok = s.publish_job(&second.job.id, &second.attempt_token, engine.generate_doc(&second.doc)).unwrap();
    assert!(matches!(ok, PublishOutcome::Published { presumed: Some(_), .. }));
    assert_eq!(presumptions(&s, &app.id).len(), 1);
}

#[test]
fn render_failure_marks_job_failed_and_agent_gets_a_notification() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let conn = s.create_connection(ClientKind::ClaudeDesktop, "Claude Desktop").unwrap().connection;
    let conn = s.set_scopes(&conn.id, &[Scope::GeneratePdf, Scope::EditApplications]).unwrap().connection;
    let reply = s.mcp_request_generation(&conn, &s.revision_reference(&rev.id).unwrap(), None, "k1").unwrap();
    let engine = FakeEngine::new(FakeBehavior::RenderFailure);
    let out = s.process_next_job(&engine).unwrap().unwrap();
    assert!(matches!(out.publish, PublishOutcome::RenderFailed { .. }));
    let job = s.mcp_get_job(&conn, &reply.job_id).unwrap();
    assert_eq!(job.state, JobState::Failed);
    let pending = s.list_notifications(NotificationState::Pending, None).unwrap();
    assert_eq!(pending[0].kind, NotificationKind::PdfFailed);
    assert_eq!(pending[0].client_kind, Some(ClientKind::ClaudeDesktop));
    // "Tentar gerar de novo" enqueues a new job; the version stays approved.
    s.retry_generation_from_notification(&pending[0].id).unwrap();
    engine.set_behavior(FakeBehavior::Legible);
    let out = s.process_next_job(&engine).unwrap().unwrap();
    assert!(matches!(out.publish, PublishOutcome::Published { .. }));
    assert!(s.get_revision(&rev.id).unwrap().is_current());
    // Interface jobs produce no notification.
    assert_eq!(s.pending_notification_count().unwrap(), 0);
}

#[test]
fn requests_need_a_current_approved_revision() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = draft(&s, &app.id, &ids);
    assert_eq!(s.request_generation(&rev.id, None).unwrap_err().code(), Some(Code::RevisionNotApproved));
    let engine = FakeEngine::new(FakeBehavior::Legible);
    assert_eq!(
        s.generate_for_download(&rev.id, &engine).unwrap_err().code(),
        Some(Code::NothingToGenerate)
    );
    let rev = s.approve_revision(&rev.id, None, &UI).unwrap().revision;
    assert!(matches!(
        s.request_generation(&rev.id, Some(rev.version + 5)).unwrap_err(),
        CoreError::Conflict { .. }
    ));
}

#[test]
fn coverage_availability_depends_on_description_and_language() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let rev = approved(&s, &app.id, &ids);
    let (g, ..) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(g.coverage, Coverage::Unavailable(CoverageUnavailable::NoDescription));

    s.set_description(&app.id, "React", &UI).unwrap();
    let desc = s.current_description(&app.id).unwrap().unwrap();
    assert_eq!(desc.lang, None);
    let rev = s.approve_revision(&rev.id, None, &UI).unwrap().revision;
    let (g, ..) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(g.coverage, Coverage::Unavailable(CoverageUnavailable::LanguageUndetermined));

    // Confirming the language after generating creates a new description version
    // (the previous report stays historical) and requires a new approval.
    let confirmed = s.confirm_description_language(&desc.id, Lang::EnUs, &UI).unwrap();
    assert_eq!(confirmed.number, 2);
    assert!(confirmed.lang_confirmed);
    assert!(!s.get_revision(&rev.id).unwrap().is_current());
    let rev = s.approve_revision(&rev.id, None, &UI).unwrap().revision;
    let (g, ..) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(
        g.coverage,
        Coverage::Unavailable(CoverageUnavailable::LanguageMismatch { job: Lang::EnUs, resume: Lang::PtBr })
    );

    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let rev = s.approve_revision(&rev.id, None, &UI).unwrap().revision;
    let (g, ..) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    let Coverage::Available { lang, findings } = &g.coverage else { panic!("{:?}", g.coverage) };
    assert_eq!(*lang, Lang::PtBr);
    assert!(!findings.is_empty());
    assert_eq!(g.description_number, Some(3));

    engine.set_behavior(FakeBehavior::Inconclusive);
    let (g, _, decision) = ready(s.generate_for_download(&rev.id, &engine).unwrap());
    assert_eq!(g.coverage, Coverage::Unavailable(CoverageUnavailable::ExtractionUnavailable));
    assert_eq!(decision, downloads::DownloadDecision::AllowedWithWarning);
}

#[test]
fn resume_language_change_is_a_draft_edit() {
    let (s, _, ids, app) = setup(ApplicationStatus::Preparing);
    let rev = approved(&s, &app.id, &ids);
    let out = s
        .save_draft(&rev.id, None, DraftInput { content: rev.content.clone(), lang: Some(Lang::EnUs), ignored_suggestions: vec![] }, &UI)
        .unwrap();
    assert!(out.approval_withdrawn);
    let _ = ResumeSection::Experience;
}
