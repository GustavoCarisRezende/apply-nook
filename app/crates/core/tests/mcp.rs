mod common;

use apply_nook_core::applications::NewApplication;
use apply_nook_core::generation::{CancelReason, JobState};
use apply_nook_core::mcp::*;
use apply_nook_core::notifications::*;
use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine};
use apply_nook_core::profile::{ProfileItemKind, SourceRef};
use apply_nook_core::*;
use common::*;

fn conn(s: &Store, scopes: &[Scope]) -> Connection {
    let c = s.create_connection(ClientKind::ClaudeCode, "Claude Code").unwrap();
    let mut granted = c.connection.scopes.clone();
    granted.sort();
    let mut all = Scope::ALL.to_vec();
    all.sort();
    assert_eq!(granted, all, "a new connection starts with every scope");
    let authed = s.authenticate(&c.token).unwrap();
    assert!(authed.last_seen_at.is_some());
    s.set_scopes(&c.connection.id, scopes).unwrap().connection
}

fn req(title: &str, company: &str) -> NewApplication {
    NewApplication { title: title.into(), company: company.into(), ..Default::default() }
}

#[test]
fn tokens_authenticate_and_revocation_blocks_access() {
    let (s, _) = store();
    let c = s.create_connection(ClientKind::Codex, "Codex").unwrap();
    assert!(s.authenticate("wrong").is_err());
    s.revoke_connection(&c.connection.id).unwrap();
    let err = s.authenticate(&c.token).unwrap_err();
    assert_eq!(err.code(), Some(Code::ConnectionRevoked));
}

#[test]
fn read_and_edit_creates_directly_without_duplicates_and_replays_by_key() {
    let (s, _) = store();
    let c = conn(&s, &[Scope::ReadApplications, Scope::EditApplications]);
    let r = s.mcp_create_application(&c, "k1", req("Dev", "Lumi")).unwrap();
    assert_eq!(r.state, IntakeState::Resolved);
    let app_id = r.application_id.clone().unwrap();
    assert_eq!(s.get_application(&app_id).unwrap().origin, c.origin());
    // Replay: same state, no second application.
    let again = s.mcp_create_application(&c, "k1", req("Dev", "Lumi")).unwrap();
    assert_eq!(again, r);
    assert_eq!(s.list_applications(&Default::default()).unwrap().rows.len(), 1);
    // Same key, different content → conflict.
    let err = s.mcp_create_application(&c, "k1", req("Outra", "Lumi")).unwrap_err();
    assert_eq!(err.code(), Some(Code::IdempotencyKeyReused));
}

#[test]
fn duplicate_keeps_request_pending_and_agent_proposal_needs_desktop_confirmation() {
    let (s, _) = store();
    let existing = new_app(&s, "Desenvolvedora Front-end Sênior", "Rota Fintech");
    let c = conn(&s, &[Scope::ReadApplications, Scope::EditApplications]);
    let r = s.mcp_create_application(&c, "k", req("Desenvolvedora Front-end Senior", "rota fintech")).unwrap();
    assert_eq!(r.state, IntakeState::Pending);
    assert_eq!(r.duplicates.len(), 1);
    let p = s
        .mcp_propose_intake_resolution(&c, &r.intake_id, ProposedAction::UseExisting { application_id: existing.id.clone() }, vec![existing.id.clone()], "p1")
        .unwrap();
    assert_eq!(p.state, IntakeState::Pending, "an agent declaration does not resolve");
    let n = s.list_notifications(NotificationState::Pending, Some(NotificationGroup::Intake)).unwrap();
    assert_eq!(n.len(), 1);
    let NotificationPayload::IntakeRequest { proposal, duplicates, .. } = &n[0].payload else { panic!() };
    assert!(proposal.is_some());
    assert_eq!(duplicates.len(), 1);
    // The duplicates changed since they were shown → present again.
    let out = s.resolve_intake_notification(&n[0].id, IntakeDecision::UseExisting { application_id: existing.id.clone() }, &[]).unwrap();
    assert!(matches!(out, IntakeResolveOutcome::DataChanged { .. }));
    let out = s
        .resolve_intake_notification(&n[0].id, IntakeDecision::UseExisting { application_id: existing.id.clone() }, &[existing.id.clone()])
        .unwrap();
    let IntakeResolveOutcome::Done { intake } = out else { panic!() };
    assert_eq!(intake.state, IntakeState::Resolved);
    let r = s.mcp_get_intake(&c, &r.intake_id).unwrap();
    assert_eq!(r.application_id.as_deref(), Some(existing.id.as_str()));
    let resolved = s.list_notifications(NotificationState::Resolved, None).unwrap();
    assert_eq!(resolved[0].result, Some(ResolutionResult::UsedExisting));
    assert_eq!(resolved[0].link, Some(LinkTarget::Application { application_id: existing.id.clone() }));
}

#[test]
fn edit_without_read_always_waits_and_sees_only_its_request_state() {
    let (s, _) = store();
    new_app(&s, "Dev", "Rota");
    let c = conn(&s, &[Scope::EditApplications]);
    let with_dup = s.mcp_create_application(&c, "a", req("Dev", "Rota")).unwrap();
    let without = s.mcp_create_application(&c, "b", req("Outra vaga", "Lumi")).unwrap();
    for r in [&with_dup, &without] {
        assert_eq!(r.state, IntakeState::Pending);
        assert!(r.application_id.is_none() && r.duplicates.is_empty());
    }
    assert_eq!(s.pending_notification_count().unwrap(), 2);
    let n = s
        .list_notifications(NotificationState::Pending, None)
        .unwrap()
        .into_iter()
        .find(|n| matches!(&n.payload, NotificationPayload::IntakeRequest { intake_id, .. } if *intake_id == without.intake_id))
        .unwrap();
    s.resolve_intake_notification(&n.id, IntakeDecision::CreateDistinct, &[]).unwrap();
    let r = s.mcp_get_intake(&c, &without.intake_id).unwrap();
    assert_eq!(r.state, IntakeState::Resolved);
    assert!(r.application_id.is_none(), "no read scope: no application id");
    // Granting read later lets the agent get the linked application.
    let c = s.set_scopes(&c.id, &[Scope::EditApplications, Scope::ReadApplications]).unwrap().connection;
    assert!(s.mcp_get_intake(&c, &without.intake_id).unwrap().application_id.is_some());
    // Proposals need read + edit.
    let edit_only = conn(&s, &[Scope::EditApplications]);
    let err = s.mcp_propose_intake_resolution(&edit_only, &with_dup.intake_id, ProposedAction::Cancel, vec![], "x").unwrap_err();
    assert!(matches!(err, CoreError::Forbidden { .. }));
}

#[test]
fn removing_edit_cancels_pending_intakes_and_jobs_in_the_same_transaction() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let c = conn(&s, &[Scope::EditApplications, Scope::GeneratePdf, Scope::ReadApplications]);
    let intake = s.mcp_create_application(&c, "i", req("Dev", "Rota")).unwrap();
    assert_eq!(intake.state, IntakeState::Pending);
    let job = s.mcp_request_generation(&c, &rev.id, Some(rev.version), "g").unwrap();
    assert_eq!(job.state, JobState::Pending);
    let out = s.set_scopes(&c.id, &[Scope::ReadApplications, Scope::GeneratePdf]).unwrap();
    assert_eq!((out.cancelled_jobs, out.cancelled_intakes), (1, 1));
    // Granting again keeps the terminal states.
    let c = s.set_scopes(&c.id, &[Scope::ReadApplications, Scope::GeneratePdf, Scope::EditApplications]).unwrap().connection;
    let j = s.mcp_get_job(&c, &job.job_id).unwrap();
    assert_eq!((j.state, j.cancel_reason), (JobState::Cancelled, Some(CancelReason::PermissionRevoked)));
    assert_eq!(s.mcp_get_intake(&c, &intake.intake_id).unwrap().state, IntakeState::Cancelled);
    assert!(s.process_next_job(&FakeEngine::new(FakeBehavior::Legible)).unwrap().is_none());
    // Repeating the original key returns the same (cancelled) job, no new one.
    let again = s.mcp_request_generation(&c, &rev.id, Some(rev.version), "g").unwrap();
    assert_eq!(again.job_id, job.job_id);
    assert_eq!(s.list_jobs(10).unwrap().len(), 1);
    // A new key enqueues a new job.
    let fresh = s.mcp_request_generation(&c, &rev.id, Some(rev.version), "g2").unwrap();
    assert_ne!(fresh.job_id, job.job_id);
    // Cancelled notification is born resolved.
    let resolved = s.list_notifications(NotificationState::Resolved, Some(NotificationGroup::Pdf)).unwrap();
    assert_eq!(resolved[0].kind, NotificationKind::PdfCancelled);
}

#[test]
fn generation_needs_both_permissions_and_revocation_mid_run_discards_bytes() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    for scopes in [vec![Scope::GeneratePdf], vec![Scope::EditApplications]] {
        let c = conn(&s, &scopes);
        assert!(matches!(s.mcp_request_generation(&c, &rev.id, None, "k").unwrap_err(), CoreError::Forbidden { .. }));
    }
    assert!(s.list_jobs(10).unwrap().is_empty());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Saved);

    let c = conn(&s, &[Scope::GeneratePdf, Scope::EditApplications]);
    let reply = s.mcp_request_generation(&c, &s.revision_reference(&rev.id).unwrap(), None, "k").unwrap();
    let leased = s.acquire_job(chrono::Duration::seconds(60)).unwrap().unwrap();
    s.revoke_connection(&c.id).unwrap();
    let engine = FakeEngine::new(FakeBehavior::Legible);
    let out = s
        .publish_job(&leased.job.id, &leased.attempt_token, pdf_engine::PdfEngine::generate(&engine, &leased.doc))
        .unwrap();
    assert!(matches!(out, generation::PublishOutcome::Discarded { .. }));
    assert_eq!(s.get_job(&reply.job_id).unwrap().state, JobState::Cancelled);
    assert!(s.list_generations(&app.id).unwrap().is_empty());
}

#[test]
fn idempotent_generation_replay_after_edit_and_conflict_on_other_content() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let c = conn(&s, &[Scope::GeneratePdf, Scope::EditApplications, Scope::ReadApplications]);
    let first = s.mcp_request_generation(&c, &rev.id, Some(rev.version), "k").unwrap();
    // The revision is edited (approval withdrawn): replaying returns the original job.
    let mut content = rev.content.clone();
    content.sections[0].items[0].adjusted_text = Some("x".into());
    s.save_draft(&rev.id, None, resumes::DraftInput { content, ..Default::default() }, &UI).unwrap();
    let again = s.mcp_request_generation(&c, &rev.id, Some(rev.version), "k").unwrap();
    assert_eq!(again.job_id, first.job_id);
    let err = s.mcp_request_generation(&c, &rev.id, Some(rev.version + 1), "k").unwrap_err();
    assert_eq!(err.code(), Some(Code::IdempotencyKeyReused));
    // A new key needs a current approval.
    let err = s.mcp_request_generation(&c, &rev.id, None, "k2").unwrap_err();
    assert_eq!(err.code(), Some(Code::RevisionNotApproved));
    // Jobs of the interface need read access to be queried.
    let ui_job = {
        let r = s.approve_revision(&rev.id, None, &UI).unwrap().revision;
        s.request_generation(&r.id, None).unwrap()
    };
    let pdf_only = s.set_scopes(&c.id, &[Scope::GeneratePdf]).unwrap().connection;
    assert!(s.mcp_get_job(&pdf_only, &ui_job.id).is_err());
    assert!(s.mcp_get_job(&pdf_only, &first.job_id).is_ok());
}

#[test]
fn background_result_notifies_and_reports_presumption() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Quintal Tech");
    s.change_status(&app.id, None, ApplicationStatus::Preparing, None, None, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    let c = conn(&s, &[Scope::GeneratePdf, Scope::EditApplications]);
    let r = s.mcp_request_generation(&c, &rev.id, None, "k").unwrap();
    s.process_next_job(&FakeEngine::new(FakeBehavior::Legible)).unwrap();
    let j = s.mcp_get_job(&c, &r.job_id).unwrap();
    assert_eq!(j.state, JobState::Done);
    assert_eq!(j.historical, Some(false));
    assert!(j.presumed_submission);
    let counts = s.notification_counts().unwrap();
    assert_eq!(counts.pending_by_group[&NotificationGroup::Pdf], 1);
    let n = &s.list_notifications(NotificationState::Pending, None).unwrap()[0];
    assert_eq!(n.kind, NotificationKind::PdfReady);
    s.mark_notification_seen(&n.id).unwrap();
    assert_eq!(s.pending_notification_count().unwrap(), 0);
}

#[test]
fn profile_suggestions_change_profile_only_when_confirmed() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let c = conn(&s, &[Scope::ReadProfile]);
    let n = s
        .suggest_skill(&c.origin(), "Desempenho web", vec!["Web performance".into()], vec![SourceRef::new(ProfileItemKind::Experience, &ids.vela)], None)
        .unwrap();
    assert!(s.find_skill_by_name("Desempenho web").unwrap().is_none());
    let NotificationPayload::ProfileSkillSuggestion { evidence_labels, .. } = &n.payload else { panic!() };
    assert_eq!(evidence_labels, &vec!["Vela Pagamentos".to_string()]);
    s.confirm_suggestion(&n.id).unwrap();
    let skill = s.find_skill_by_name("web performance").unwrap().unwrap();
    assert_eq!(skill.experience_ids, vec![ids.vela.clone()]);
    let e = s.suggest_evidence(&c.origin(), &ids.jest, SourceRef::new(ProfileItemKind::Experience, &ids.vela), None).unwrap();
    let refused = s.refuse_suggestion(&e.id).unwrap();
    assert_eq!(refused.result, Some(ResolutionResult::Refused));
    assert!(!s.get_profile().unwrap().skill(&ids.jest).unwrap().experience_ids.contains(&ids.vela));
    assert_eq!(s.confirm_suggestion(&e.id).unwrap_err().code(), Some(Code::NotificationResolved));
}

#[test]
fn agent_draft_creates_notification_resolved_by_approval_or_discard() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi Saúde");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let c = conn(&s, &[Scope::PrepareResumes]);
    let rev = s
        .create_resume_version(&app.id, resumes::DraftInput { content: content(&ids), lang: Some(Lang::PtBr), ignored_suggestions: vec![] }, &c.origin())
        .unwrap();
    let n = &s.list_notifications(NotificationState::Pending, Some(NotificationGroup::Resume)).unwrap()[0];
    let NotificationPayload::DraftCreated { items_used, number, .. } = &n.payload else { panic!() };
    assert_eq!((*items_used, *number), (5, 1));
    s.discard_draft_from_notification(&n.id).unwrap();
    assert!(s.get_revision(&rev.id).is_err());
    let rev = s
        .create_resume_version(&app.id, resumes::DraftInput { content: content(&ids), lang: None, ignored_suggestions: vec![] }, &c.origin())
        .unwrap();
    s.approve_revision(&rev.id, None, &UI).unwrap();
    assert_eq!(s.notification_counts().unwrap().pending, 0);
}

#[test]
fn disabling_the_service_cancels_open_jobs_and_manual_generation_still_works() {
    let (s, clock) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    s.service_heartbeat("0.1.0").unwrap();
    assert_eq!(s.service_status().unwrap().effective_state(clock.now()), ServiceState::Active);
    clock.advance(chrono::Duration::minutes(5));
    assert_eq!(s.service_status().unwrap().effective_state(clock.now()), ServiceState::Unavailable);
    s.request_generation(&rev.id, None).unwrap();
    s.request_generation(&rev.id, None).unwrap();
    assert_eq!(s.disable_service().unwrap(), 2);
    let st = s.service_status().unwrap();
    assert_eq!((st.state, st.cancelled_on_disable), (ServiceState::Disabled, 2));
    assert!(s.list_jobs(10).unwrap().iter().all(|j| j.state == JobState::Cancelled));
    let m = s.generate_for_download(&rev.id, &FakeEngine::new(FakeBehavior::Legible)).unwrap();
    assert!(matches!(m, generation::ManualGeneration::Ready { .. }));
}
