//! Agent facade (core::agent): scopes, data filtering, idempotency and resumable errors
//! (04-integracao-mcp.md and the MCP scenarios of 05-decisoes-e-criterios.md).

mod common;

use apply_nook_core::agent::*;
use apply_nook_core::applications::NewFeedback;
use apply_nook_core::batches::BatchState;
use apply_nook_core::generation::JobState;
use apply_nook_core::mcp::*;
use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine};
use apply_nook_core::profile::{EducationInput, ProfileItemKind, SkillInput, SourceRef};
use apply_nook_core::resumes::ResumeSection;
use apply_nook_core::*;
use common::*;

const ALL: &[Scope] = &[
    Scope::ReadApplications,
    Scope::EditApplications,
    Scope::ReadProfile,
    Scope::PrepareResumes,
    Scope::GeneratePdf,
];

fn connect(s: &Store, scopes: &[Scope]) -> (String, String) {
    let c = s.create_connection(ClientKind::ClaudeCode, "Claude Code").unwrap();
    s.set_scopes(&c.connection.id, scopes).unwrap();
    (c.connection.id, c.token)
}

fn create_input(key: &str, title: &str, company: &str) -> CreateApplicationInput {
    CreateApplicationInput {
        idempotency_key: key.into(),
        title: title.into(),
        company: company.into(),
        ..Default::default()
    }
}

/// Serialized output must not contain any protected value of the seeded profile.
fn assert_no_personal_data(value: &impl serde::Serialize) {
    let json = serde_json::to_string(value).unwrap().to_lowercase();
    for needle in ["marina", "duarte", "example.com", "90000", "github.com/marina", "nota privada"] {
        assert!(!json.contains(needle), "output leaks {needle:?}: {json}");
    }
}

fn draft_sections(ids: &Ids) -> Vec<DraftSectionInput> {
    vec![
        DraftSectionInput {
            kind: ResumeSection::Experience,
            items: vec![DraftItemInput {
                id: ids.vela.clone(),
                proposed_text: Some("Liderei a migração do checkout para React e TypeScript".into()),
            }],
        },
        DraftSectionInput {
            kind: ResumeSection::Skills,
            items: vec![
                DraftItemInput { id: ids.react.clone(), proposed_text: None },
                DraftItemInput { id: ids.ts.clone(), proposed_text: None },
            ],
        },
    ]
}

#[test]
fn every_operation_requires_its_scopes() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, &[]);
    let a = AgentSession::new(&s, &token);
    let denied = |r: Result<(), AgentError>, scopes: &[Scope]| {
        let e = r.unwrap_err();
        assert_eq!(e.code, ErrorCode::PermissionRequired, "{e:?}");
        for sc in scopes {
            assert!(e.missing_scopes.contains(sc), "{e:?} should list {sc}");
        }
    };
    denied(a.list_applications(Default::default()).map(|_| ()), &[Scope::ReadApplications]);
    denied(a.get_application(&app.id).map(|_| ()), &[Scope::ReadApplications]);
    denied(a.create_application(create_input("k", "A", "B")).map(|_| ()), &[Scope::EditApplications]);
    denied(a.get_intake_request("x").map(|_| ()), &[Scope::EditApplications]);
    denied(
        a.propose_intake_resolution(ProposeIntakeInput {
            intake_id: "x".into(),
            proposal: ProposedAction::Cancel,
            presented_application_ids: vec![],
            idempotency_key: "p".into(),
        })
        .map(|_| ()),
        &[Scope::EditApplications, Scope::ReadApplications],
    );
    denied(
        a.update_application(UpdateApplicationInput { application_id: app.id.clone(), ..Default::default() }).map(|_| ()),
        &[Scope::EditApplications],
    );
    denied(a.query_profile(Default::default()).map(|_| ()), &[Scope::ReadProfile]);
    denied(
        a.suggest_profile_skill(SuggestSkillInput { skill_name: "Go".into(), ..Default::default() }).map(|_| ()),
        &[Scope::ReadProfile],
    );
    denied(
        a.save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            revision_id: None,
            expected_version: None,
            lang: None,
            sections: draft_sections(&ids),
            idempotency_key: None,
        })
        .map(|_| ()),
        &[Scope::PrepareResumes],
    );
    denied(a.get_current_revision(&app.id).map(|_| ()), &[Scope::ReadApplications]);
    denied(
        a.request_pdf_generation(RequestGenerationInput { revision: "r".into(), expected_version: None, idempotency_key: "g".into() })
            .map(|_| ()),
        &[Scope::GeneratePdf],
    );
    denied(a.get_generation("j").map(|_| ()), &[Scope::GeneratePdf]);
    denied(a.get_analysis(GetAnalysisInput { generation_id: "g".into(), description_number: None }).map(|_| ()), &[Scope::GeneratePdf]);
    // Nothing was written.
    assert_eq!(s.list_applications(&Default::default()).unwrap().rows.len(), 1);
    assert!(s.list_revisions(&app.id).unwrap().is_empty());
}

#[test]
fn revocation_applies_to_an_open_session() {
    let (s, _) = store();
    let (conn_id, token) = connect(&s, &[Scope::ReadApplications]);
    let a = AgentSession::new(&s, &token);
    assert!(a.list_applications(Default::default()).is_ok());
    s.set_scopes(&conn_id, &[]).unwrap();
    assert_eq!(a.list_applications(Default::default()).unwrap_err().code, ErrorCode::PermissionRequired);
    s.revoke_connection(&conn_id).unwrap();
    assert_eq!(a.list_applications(Default::default()).unwrap_err().code, ErrorCode::Unauthorized);
    let bad = AgentSession::new(&s, "nope");
    assert_eq!(bad.list_applications(Default::default()).unwrap_err().code, ErrorCode::Unauthorized);
}

#[test]
fn outputs_never_contain_identity_contact_or_private_notes() {
    // "Restringir dados nas saídas MCP"
    let (s, _) = store();
    let ids = seed_profile(&s);
    s.update_experience(
        &ids.atlas,
        apply_nook_core::profile::ExperienceInput {
            role: "Desenvolvedora Web".into(),
            org: "Atlas Varejo".into(),
            start: YearMonth::new(2019, 1),
            end: YearMonth::new(2022, 2),
            bullets: vec![
                "Mantive o site de e-commerce".into(),
                "Contato de referência: marina@example.com".into(),
                "Projeto pessoal da Marina".into(),
            ],
            ..Default::default()
        },
        None,
    )
    .unwrap();
    let app = new_app(&s, "Desenvolvedora Front-end", "Rota");
    s.save_notes(&app.id, "nota privada: salário mínimo 10k").unwrap();
    s.set_description(&app.id, &format!("{JOB_PT}\nEnvie para Marina Duarte, marina@example.com, +55 11 90000-0000."), &UI)
        .unwrap();
    s.add_feedback(
        &app.id,
        NewFeedback { received_on: date(2026, 12, 1), channel: Some("e-mail".into()), content: "Recrutadora respondeu para marina@example.com".into() },
        &UI,
    )
    .unwrap();
    let rev = approved(&s, &app.id, &ids);
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);

    let view = a.get_application(&app.id).unwrap();
    assert_no_personal_data(&view);
    assert!(view.description.as_ref().unwrap().text.is_some(), "filtered, not hidden");
    assert_no_personal_data(&a.list_applications(Default::default()).unwrap());

    let facts = a.query_profile(QueryProfileInput { application_id: Some(app.id.clone()), ..Default::default() }).unwrap();
    assert_no_personal_data(&facts);
    let all = a.query_profile(Default::default()).unwrap();
    assert_no_personal_data(&all);
    let atlas = all.experiences.iter().find(|e| e.id == ids.atlas).unwrap();
    assert_eq!(atlas.bullets.len(), 2, "the inconclusive bullet is hidden, the mixed one filtered");
    assert!(all.hidden_excerpts >= 1);

    let draft = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            revision_id: Some(rev.id.clone()),
            expected_version: Some(rev.version),
            lang: None,
            sections: draft_sections(&ids),
            idempotency_key: None,
        })
        .unwrap();
    assert_no_personal_data(&draft);
    assert!(draft.approval_withdrawn);

    let conflict = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            revision_id: Some(rev.id.clone()),
            expected_version: Some(rev.version),
            lang: None,
            sections: draft_sections(&ids),
            idempotency_key: None,
        })
        .unwrap_err();
    assert_eq!(conflict.code, ErrorCode::VersionConflict);
    assert_no_personal_data(&conflict);

    // Generation + analysis with full scopes.
    s.approve_revision(&rev.id, None, &UI).unwrap();
    let cur = a.get_current_revision(&app.id).unwrap().current.unwrap();
    let job = a
        .request_pdf_generation(RequestGenerationInput { revision: cur.reference.unwrap(), expected_version: None, idempotency_key: "g1".into() })
        .unwrap();
    s.process_next_job(&FakeEngine::new(FakeBehavior::Legible)).unwrap().unwrap();
    let done = a.get_generation(&job.job_id).unwrap();
    assert_eq!(done.state, JobState::Done);
    let analysis = a.get_analysis(GetAnalysisInput { generation_id: done.generation_id.unwrap(), description_number: None }).unwrap();
    assert_no_personal_data(&analysis);
    match &analysis.coverage {
        CoverageView::Available { findings, .. } => assert!(findings.is_some()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_one_of_the_generation_permissions_is_refused() {
    // "Solicitar com uma das permissões"
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let rev = approved(&s, &app.id, &ids);
    let reference = s.revision_reference(&rev.id).unwrap();
    for scopes in [&[Scope::GeneratePdf][..], &[Scope::EditApplications][..]] {
        let (_, token) = connect(&s, scopes);
        let a = AgentSession::new(&s, &token);
        let e = a
            .request_pdf_generation(RequestGenerationInput { revision: reference.clone(), expected_version: None, idempotency_key: "k".into() })
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::PermissionRequired);
    }
    assert!(s.list_jobs(10).unwrap().is_empty());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Saved);
}

#[test]
fn edit_only_connection_gets_the_same_pending_answer_and_reads_after_grant() {
    // "Comparar respostas de duas conexões"
    let (s, _) = store();
    new_app(&s, "Desenvolvedora Front-end Sênior", "Rota Fintech");
    let (conn_id, token) = connect(&s, &[Scope::EditApplications]);
    let a = AgentSession::new(&s, &token);
    let dup = a.create_application(create_input("k1", "Desenvolvedora Front-end Senior", "rota fintech")).unwrap();
    let fresh = a.create_application(create_input("k2", "Analista", "Outra")).unwrap();
    for v in [&dup, &fresh] {
        assert_eq!(v.state, IntakeState::Pending);
        assert!(v.awaiting_desktop);
        assert!(v.application_id.is_none() && v.duplicates.is_empty());
        assert_eq!(v.guidance.len(), 1, "same initial answer with or without a match");
    }
    // The person creates a distinct record in the desktop.
    let intake = s.get_intake(&fresh.intake_id).unwrap();
    s.resolve_intake_notification(intake.notification_id.as_deref().unwrap(), IntakeDecision::CreateDistinct, &[]).unwrap();
    let resolved = a.get_intake_request(&fresh.intake_id).unwrap();
    assert_eq!(resolved.state, IntakeState::Resolved);
    assert!(resolved.application_id.is_none());
    assert_eq!(resolved.guidance[0].code, GuidanceCode::ResolvedContinueInDesktop);
    // Granting read lets the agent get the application.
    s.set_scopes(&conn_id, &[Scope::EditApplications, Scope::ReadApplications]).unwrap();
    let again = a.get_intake_request(&fresh.intake_id).unwrap();
    assert!(again.application_id.is_some());
    // Repeating the creation returns the current state.
    let replay = a.create_application(create_input("k2", "Analista", "Outra")).unwrap();
    assert_eq!(replay.application_id, again.application_id);
}

#[test]
fn idempotent_create_replays_and_conflicts() {
    let (s, _) = store();
    let (_, token) = connect(&s, &[Scope::EditApplications, Scope::ReadApplications]);
    let a = AgentSession::new(&s, &token);
    let first = a.create_application(create_input("k", "Dev", "Lumi")).unwrap();
    assert_eq!(first.state, IntakeState::Resolved);
    let again = a.create_application(create_input("k", "Dev", "Lumi")).unwrap();
    assert_eq!(again, first);
    let e = a.create_application(create_input("k", "Outra", "Lumi")).unwrap_err();
    assert_eq!(e.code, ErrorCode::IdempotencyConflict);
    let e = a.create_application(create_input("k3", "", "Lumi")).unwrap_err();
    assert_eq!((e.code, e.field.as_deref()), (ErrorCode::MissingData, Some("title")));
    assert_eq!(s.list_applications(&Default::default()).unwrap().rows.len(), 1);
}

#[test]
fn proposal_stays_pending_until_the_desktop_confirms() {
    let (s, _) = store();
    let existing = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, &[Scope::EditApplications, Scope::ReadApplications]);
    let a = AgentSession::new(&s, &token);
    let r = a.create_application(create_input("k", "Dev", "Lumi")).unwrap();
    assert_eq!(r.duplicates.len(), 1);
    assert!(r.guidance.iter().any(|g| g.code == GuidanceCode::PossibleDuplicate));
    let p = a
        .propose_intake_resolution(ProposeIntakeInput {
            intake_id: r.intake_id.clone(),
            proposal: ProposedAction::UseExisting { application_id: existing.id.clone() },
            presented_application_ids: vec![existing.id.clone()],
            idempotency_key: "p".into(),
        })
        .unwrap();
    assert_eq!(p.state, IntakeState::Pending);
}

#[test]
fn update_checks_version_and_refuses_out_of_order_steps() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, &[Scope::EditApplications, Scope::ReadApplications]);
    let a = AgentSession::new(&s, &token);
    let v = a.get_application(&app.id).unwrap().version;
    let up = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(v),
            changes: ApplicationChanges {
                status: Some(StatusChangeInput { to: ApplicationStatus::InProcess, close_reason: None, note: None }),
                steps: Some(StepsInput {
                    add: vec![
                        NewStepInput { title: "Triagem".into(), ..Default::default() },
                        NewStepInput { title: "Entrevista técnica".into(), ..Default::default() },
                    ],
                    ..Default::default()
                }),
                feedback: Some(FeedbackInput { received_on: date(2026, 12, 4), channel: None, content: "Retorno positivo".into() }),
                next_action: Some(NextActionInput { description: "Preparar entrevista".into(), due_date: Some(date(2026, 12, 8)), due_time: None }),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(up.applied, vec!["status", "steps", "feedback", "next_action"]);
    let view = up.application.unwrap();
    assert_eq!(view.status, ApplicationStatus::InProcess);
    assert_eq!(view.steps.len(), 2);
    // Old version → conflict with the current version (read scope).
    let e = a
        .update_application(UpdateApplicationInput { application_id: app.id.clone(), expected_version: Some(v), ..Default::default() })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::VersionConflict);
    assert_eq!(e.details.as_ref().unwrap()["current_version"], view.version);
    // Completing the second step before the first is refused with an explanation.
    let second = view.steps[1].id.clone();
    let e = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(view.version),
            changes: ApplicationChanges {
                feedback: Some(FeedbackInput { received_on: date(2026, 12, 5), channel: None, content: "x".into() }),
                steps: Some(StepsInput { complete_step_id: Some(second), ..Default::default() }),
                ..Default::default()
            },
        })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::StepOrder);
    assert!(e.message.contains("current step"));
    assert_eq!(s.list_feedback(&app.id).unwrap().len(), 1, "nothing applied on refusal");
    // The current step can be completed.
    let first = view.steps[0].id.clone();
    a.update_application(UpdateApplicationInput {
        application_id: app.id.clone(),
        expected_version: Some(view.version),
        changes: ApplicationChanges { steps: Some(StepsInput { complete_step_id: Some(first), ..Default::default() }), ..Default::default() },
    })
    .unwrap();
    // Closing needs a reason.
    let cur = a.get_application(&app.id).unwrap().version;
    let e = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(cur),
            changes: ApplicationChanges {
                status: Some(StatusChangeInput { to: ApplicationStatus::Closed, close_reason: None, note: None }),
                ..Default::default()
            },
        })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::MissingData);
}

#[test]
fn edit_only_update_and_already_sent() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, &[Scope::EditApplications]);
    let a = AgentSession::new(&s, &token);
    let up = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: None,
            changes: ApplicationChanges {
                already_sent: Some(AlreadySentInput { sent_on: Some(date(2026, 12, 1)), channel: Some("LinkedIn".into()), ..Default::default() }),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(up.application.is_none() && up.version.is_none());
    assert_eq!(s.get_application(&app.id).unwrap().status, ApplicationStatus::Sent);
    // Conflicts without read do not reveal the current version.
    let e = a
        .update_application(UpdateApplicationInput { application_id: app.id.clone(), expected_version: Some(1), ..Default::default() })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::VersionConflict);
    assert!(e.details.as_ref().unwrap().get("current_version").is_none());
}

#[test]
fn derived_references_without_read_scopes() {
    // "Verificar acesso por referências derivadas"
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    let reference = s.revision_reference(&rev.id).unwrap();
    let (conn_id, token) = connect(&s, &[Scope::GeneratePdf, Scope::EditApplications, Scope::PrepareResumes]);
    let a = AgentSession::new(&s, &token);
    assert_eq!(a.get_current_revision(&app.id).unwrap_err().code, ErrorCode::PermissionRequired);
    assert_eq!(a.query_profile(Default::default()).unwrap_err().code, ErrorCode::PermissionRequired);
    let job = a
        .request_pdf_generation(RequestGenerationInput { revision: reference, expected_version: None, idempotency_key: "g".into() })
        .unwrap();
    assert_eq!(job.state, JobState::Pending);
    assert!(job.guidance.iter().any(|g| g.code == GuidanceCode::ServiceUnavailable), "service not running yet");
    s.process_next_job(&FakeEngine::new(FakeBehavior::Legible)).unwrap();
    let done = a.get_generation(&job.job_id).unwrap();
    let gen_id = done.generation_id.clone().unwrap();
    let basic = a.get_analysis(GetAnalysisInput { generation_id: gen_id.clone(), description_number: None }).unwrap();
    match basic.coverage {
        CoverageView::Available { findings, requirements, .. } => {
            assert!(findings.is_none());
            assert!(requirements > 0);
        }
        other => panic!("{other:?}"),
    }
    assert!(basic.lost_fragments.is_none());
    // A draft saved without read scopes returns only its own references.
    let d = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            revision_id: None,
            expected_version: None,
            lang: None,
            sections: draft_sections(&ids),
            idempotency_key: Some("d1".into()),
        })
        .unwrap();
    assert!(d.content.is_none() && d.gaps.is_none());
    assert_eq!(d.number, 2);
    // Generations requested by the interface are not visible without read access.
    let ui_job = s.request_generation(&rev.id, None);
    assert!(ui_job.is_err(), "revision 1 is no longer the latest");
    // Granting read + profile unlocks the filtered findings.
    s.set_scopes(&conn_id, ALL).unwrap();
    let full = a.get_analysis(GetAnalysisInput { generation_id: gen_id, description_number: Some(99) }).unwrap();
    assert!(!full.description_matches);
    assert!(matches!(full.coverage, CoverageView::Available { findings: Some(_), .. }));
    // Drafts replay by key.
    let replay = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            revision_id: None,
            expected_version: None,
            lang: None,
            sections: draft_sections(&ids),
            idempotency_key: Some("d1".into()),
        })
        .unwrap();
    assert_eq!(replay.revision_id, d.revision_id);
    assert!(replay.content.is_some());
}

#[test]
fn repeating_a_generation_request_returns_the_original_job() {
    // "Repetir pedido de geração"
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let rev = approved(&s, &app.id, &ids);
    let other = new_app(&s, "Outra", "Empresa");
    let other_rev = approved(&s, &other.id, &ids);
    let (conn_id, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let req = || RequestGenerationInput { revision: rev.id.clone(), expected_version: Some(rev.version), idempotency_key: "g".into() };
    let job = a.request_pdf_generation(req()).unwrap();
    // Lost answer → same job.
    assert_eq!(a.request_pdf_generation(req()).unwrap().job_id, job.job_id);
    // Cancelled in the desktop → replay shows the cancellation, no new job.
    s.cancel_job(&job.job_id).unwrap();
    let again = a.request_pdf_generation(req()).unwrap();
    assert_eq!((again.job_id.as_str(), again.state), (job.job_id.as_str(), JobState::Cancelled));
    assert_eq!(again.guidance[0].code, GuidanceCode::GenerationCancelled);
    // Edited revision, revoked and granted again → still the same job.
    s.save_draft(&rev.id, None, apply_nook_core::resumes::DraftInput { content: content(&ids), lang: Some(Lang::EnUs), ignored_suggestions: vec![] }, &UI)
        .unwrap();
    s.set_scopes(&conn_id, &[]).unwrap();
    s.set_scopes(&conn_id, ALL).unwrap();
    assert_eq!(a.request_pdf_generation(req()).unwrap().job_id, job.job_id);
    assert_eq!(s.list_jobs(10).unwrap().len(), 1);
    // Same key, other content → conflict.
    let e = a
        .request_pdf_generation(RequestGenerationInput { revision: other_rev.id.clone(), expected_version: None, idempotency_key: "g".into() })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::IdempotencyConflict);
    // New key on the edited (unapproved) revision → review pending.
    let e = a
        .request_pdf_generation(RequestGenerationInput { revision: rev.id.clone(), expected_version: None, idempotency_key: "g2".into() })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::ReviewPending);
}

#[test]
fn spring_boot_brings_java_when_confirmed_and_is_a_review_point_otherwise() {
    let (s, _) = store();
    seed_profile(&s);
    let (_, token) = connect(&s, &[Scope::ReadProfile]);
    let a = AgentSession::new(&s, &token);
    let q = || QueryProfileInput { terms: vec!["Spring Boot".into()], ..Default::default() };
    let out = a.query_profile(q()).unwrap();
    let d = out.dependencies.iter().find(|d| d.skill == "Spring Boot").unwrap();
    assert_eq!(d.status, DependencyStatus::NeedsReview);
    assert!(out.guidance.iter().any(|g| g.code == GuidanceCode::DependencyNeedsReview));

    let exp = s.get_profile().unwrap().experiences[0].id.clone();
    let java = s
        .add_skill(SkillInput { name: "Java".into(), experience_ids: vec![exp.clone()], ..Default::default() })
        .unwrap();
    let out = a.query_profile(q()).unwrap();
    let d = out.dependencies.iter().find(|d| d.skill == "Spring Boot").unwrap();
    assert_eq!(d.status, DependencyStatus::ConfirmedInProfile);
    assert_eq!(d.skill_id.as_deref(), Some(java.id.as_str()));
    assert!(d.evidence.contains(&SourceRef::new(ProfileItemKind::Experience, exp)));
    assert!(out.skills.iter().any(|s| s.id == java.id));
}

#[test]
fn profile_suggestions_wait_for_the_person() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let (_, token) = connect(&s, &[Scope::ReadProfile]);
    let a = AgentSession::new(&s, &token);
    let v = a
        .suggest_profile_skill(SuggestSkillInput {
            skill_name: "GraphQL".into(),
            aliases: vec![],
            evidence: vec![SourceRef::new(ProfileItemKind::Experience, ids.vela.clone())],
            application_id: None,
        })
        .unwrap();
    assert_eq!(v.state, apply_nook_core::notifications::NotificationState::Pending);
    assert!(s.find_skill_by_name("GraphQL").unwrap().is_none(), "profile unchanged");
    let e = a.suggest_profile_skill(SuggestSkillInput { skill_name: "react".into(), ..Default::default() }).unwrap_err();
    assert_eq!(e.code, ErrorCode::RuleViolation);
    a.suggest_profile_evidence(SuggestEvidenceInput { skill_id: ids.jest.clone(), source: SourceRef::new(ProfileItemKind::Experience, ids.vela.clone()), application_id: None })
        .unwrap();
}

#[test]
fn draft_needs_confirmed_facts_and_reports_gaps() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let only_skills = SaveDraftInput {
        application_id: app.id.clone(),
        revision_id: None,
        expected_version: None,
        lang: None,
        sections: vec![DraftSectionInput { kind: ResumeSection::Skills, items: vec![DraftItemInput { id: ids.react.clone(), proposed_text: None }] }],
        idempotency_key: None,
    };
    assert_eq!(a.save_resume_draft(only_skills).unwrap_err().code, ErrorCode::InsufficientEvidence);
    let d = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            revision_id: None,
            expected_version: None,
            lang: Some(Lang::PtBr),
            sections: draft_sections(&ids),
            idempotency_key: None,
        })
        .unwrap();
    assert_eq!(d.state, apply_nook_core::resumes::RevisionState::Draft);
    assert!(d.gaps_count > 0);
    assert_eq!(d.gaps.as_ref().unwrap().len(), d.gaps_count);
    assert!(d.guidance.iter().any(|g| g.code == GuidanceCode::ReviewPending));
    // Contact data come from the person's defaults, never from the agent.
    let rev = s.get_revision(&d.revision_id).unwrap();
    assert!(rev.content.contact.email);
    // A DraftCreated notification was raised.
    let n = s.list_notifications(apply_nook_core::notifications::NotificationState::Pending, None).unwrap();
    assert!(n.iter().any(|n| n.kind == apply_nook_core::notifications::NotificationKind::DraftCreated));
    let cur = a.get_current_revision(&app.id).unwrap();
    assert!(cur.current.is_none());
    assert_eq!(cur.latest.unwrap().revision_id, d.revision_id);
}

#[test]
fn agents_propose_other_names_in_one_card() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let (_, token) = connect(&s, &[Scope::ReadProfile]);
    let a = AgentSession::new(&s, &token);
    let other = s.add_skill(SkillInput { name: "Vue".into(), ..Default::default() }).unwrap();
    let ask = |list: &[(&str, &[&str])]| {
        a.suggest_profile_aliases(SuggestAliasesInput {
            skills: list
                .iter()
                .map(|(id, names)| SkillAliasesInput { skill_id: id.to_string(), aliases: names.iter().map(|n| n.to_string()).collect() })
                .collect(),
            application_id: None,
        })
    };
    // "react" is a skill of its own and must not become another name of Vue.
    let v = ask(&[(&ids.react, &["Biblioteca React"]), (&other.id, &["Vue 3", "react", "VUE 3"])]).unwrap();
    assert!(s.find_skill_by_name("Vue 3").unwrap().is_none(), "profile unchanged until confirmed");
    s.confirm_suggestion(&v.notification_id).unwrap();
    assert_eq!(s.find_skill_by_name("vue 3").unwrap().unwrap().id, other.id);
    assert_eq!(s.find_skill_by_name("biblioteca react").unwrap().unwrap().id, ids.react);
    assert_eq!(s.find_skill_by_name("Vue").unwrap().unwrap().aliases, ["Vue 3"]);
    // Nothing new left to propose, unknown skills and missing permission.
    assert_eq!(ask(&[(&other.id, &["vue 3"])]).unwrap_err().code, ErrorCode::InvalidInput);
    assert!(ask(&[("nope", &["x"])]).is_err());
    let (_, no_scope) = connect(&s, &[Scope::EditApplications]);
    let input = SuggestAliasesInput { skills: vec![SkillAliasesInput { skill_id: other.id.clone(), aliases: vec!["V".into()] }], application_id: None };
    assert!(AgentSession::new(&s, &no_scope).suggest_profile_aliases(input).is_err());
}

#[test]
fn agent_registers_stages_and_benefits_from_the_posting() {
    let (s, _) = store();
    let (_, token) = connect(&s, &[Scope::EditApplications, Scope::ReadApplications]);
    let a = AgentSession::new(&s, &token);
    let mut input = create_input("k-posting", "Dev Back-end", "Ferrugem");
    input.description = Some("Etapas: triagem, entrevista com RH, teste técnico e entrevista final.".into());
    input.benefits = vec!["Vale-refeição".into(), " plano de saúde ".into(), "VALE-REFEIÇÃO".into(), "".into()];
    input.steps = vec![
        NewStepInput { title: "Triagem do currículo".into(), ..Default::default() },
        NewStepInput { title: "Entrevista com RH".into(), description: Some("30 minutos".into()), ..Default::default() },
        NewStepInput { title: "triagem do currículo".into(), ..Default::default() },
        NewStepInput { title: "Teste técnico".into(), ..Default::default() },
    ];
    let reply = a.create_application(input.clone()).unwrap();
    let id = reply.application_id.clone().expect("read scope returns the id");
    let view = a.get_application(&id).unwrap();
    assert_eq!(view.benefits, vec!["Vale-refeição", "plano de saúde"], "trimmed, without empties or repeats");
    let titles: Vec<_> = view.steps.iter().map(|x| x.title.as_deref().unwrap_or("")).collect();
    assert_eq!(titles, ["Triagem do currículo", "Entrevista com RH", "Teste técnico"]);
    assert_eq!(view.steps_total, 3);
    assert_eq!(view.steps_done, 0);

    // Repeating the request returns the same application, never a second process.
    let again = a.create_application(input).unwrap();
    assert_eq!(again.application_id.as_deref(), Some(id.as_str()));
    assert_eq!(a.get_application(&id).unwrap().steps_total, 3);

    // A step without a title is refused before anything is written.
    let mut bad = create_input("k-bad", "Dev", "Outra");
    bad.steps = vec![NewStepInput { title: "  ".into(), ..Default::default() }];
    assert!(a.create_application(bad).is_err());
}

#[test]
fn agent_completes_an_existing_application_without_duplicating_stages() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, &[Scope::EditApplications, Scope::ReadApplications]);
    let a = AgentSession::new(&s, &token);
    let stages = |names: &[&str]| StepsInput {
        add: names.iter().map(|n| NewStepInput { title: (*n).into(), ..Default::default() }).collect(),
        ..Default::default()
    };
    let v = a.get_application(&app.id).unwrap().version;
    let up = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(v),
            changes: ApplicationChanges {
                details: Some(DetailsInput { benefits: Some(vec!["Plano de saúde".into(), "Gympass".into()]), ..Default::default() }),
                steps: Some(stages(&["Triagem", "Teste técnico"])),
                ..Default::default()
            },
        })
        .unwrap();
    let v = up.version.unwrap();
    // Sending the whole list again only adds what is new; the new benefits replace the old ones.
    let up = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(v),
            changes: ApplicationChanges {
                details: Some(DetailsInput { benefits: Some(vec!["Gympass".into()]), ..Default::default() }),
                steps: Some(stages(&["triagem", "Teste técnico", "Entrevista final"])),
                ..Default::default()
            },
        })
        .unwrap();
    let view = up.application.unwrap();
    assert_eq!(view.benefits, vec!["Gympass"]);
    let titles: Vec<_> = view.steps.iter().map(|x| x.title.as_deref().unwrap_or("")).collect();
    assert_eq!(titles, ["Triagem", "Teste técnico", "Entrevista final"]);

    // An empty list clears the benefits.
    let up = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(view.version),
            changes: ApplicationChanges {
                details: Some(DetailsInput { benefits: Some(vec![]), ..Default::default() }),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(up.application.unwrap().benefits.is_empty());
}

#[test]
fn workflow_follows_the_saved_data_from_registration_to_the_analysis() {
    // "Fluxo por etapas": the stage is computed on every call, never stored.
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);

    let v = a.get_application(&app.id).unwrap();
    assert_eq!((v.workflow.stage, v.workflow.waiting_on), (WorkflowStage::Prepare, WaitingOn::Agent));
    assert_eq!(v.workflow.stage_number, Some(2));
    assert!(v.workflow.registration_gaps.contains(&"description".to_owned()), "{:?}", v.workflow.registration_gaps);
    assert_eq!(v.workflow.pending_for_person.total, 0);

    // A saved draft waits for the person: one notification, grouped under the application.
    let d = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            sections: draft_sections(&ids),
            idempotency_key: Some("d1".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!((d.workflow.stage, d.workflow.waiting_on), (WorkflowStage::Approval, WaitingOn::Person));
    assert_eq!(d.workflow.pending_for_person.draft_review, Some(1));
    assert!(d.guidance.iter().all(|g| g.code != GuidanceCode::OutOfStage), "first draft is in stage");
    let cur = a.get_current_revision(&app.id).unwrap();
    assert_eq!(cur.workflow.stage, WorkflowStage::Approval);

    // Approved in the desktop: the agent may generate; then the service works.
    s.approve_revision(&d.revision_id, Some(d.version), &UI).unwrap();
    let cur = a.get_current_revision(&app.id).unwrap();
    assert_eq!((cur.workflow.stage, cur.workflow.waiting_on), (WorkflowStage::Pdf, WaitingOn::Agent));
    let reference = cur.current.unwrap().reference.unwrap();
    let job = a
        .request_pdf_generation(RequestGenerationInput { revision: reference, expected_version: None, idempotency_key: "g".into() })
        .unwrap();
    let w = job.workflow.expect("the job's application still exists");
    assert_eq!((w.stage, w.waiting_on), (WorkflowStage::Pdf, WaitingOn::Service));

    // Analysis available: nothing left to generate.
    s.process_next_job(&FakeEngine::new(FakeBehavior::Legible)).unwrap().unwrap();
    let w = a.get_application(&app.id).unwrap().workflow;
    assert!(matches!(w.stage, WorkflowStage::Done | WorkflowStage::Adjust), "{:?}", w.stage);
}

#[test]
fn a_draft_saved_after_approval_is_guided_not_blocked() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    approved(&s, &app.id, &ids);
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let d = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            sections: draft_sections(&ids),
            idempotency_key: Some("late".into()),
            ..Default::default()
        })
        .unwrap();
    // The write worked and the answer says where the application was.
    assert!(d.guidance.iter().any(|g| g.code == GuidanceCode::OutOfStage), "{:?}", d.guidance);
    assert_eq!(d.workflow.stage, WorkflowStage::Approval);
}

#[test]
fn pending_registration_waits_for_the_person_with_or_without_read_access() {
    let (s, _) = store();
    new_app(&s, "Dev Rust", "Ferrugem");
    let (_, full) = connect(&s, ALL);
    let (_, edit_only) = connect(&s, &[Scope::EditApplications]);
    for (token, read) in [(&full, true), (&edit_only, false)] {
        let a = AgentSession::new(&s, token);
        let i = a.create_application(create_input(&format!("k-{read}"), "Dev Rust", "Ferrugem")).unwrap();
        assert!(i.awaiting_desktop);
        assert_eq!((i.workflow.stage, i.workflow.waiting_on), (WorkflowStage::Register, WaitingOn::Person));
        // Without read access only the total is revealed.
        assert_eq!(i.workflow.pending_for_person.total, 1);
        assert_eq!(i.workflow.pending_for_person.registration.is_some(), read);
        assert!(i.workflow.registration_gaps.is_empty());
    }
}

#[test]
fn suggestions_tied_to_an_application_are_counted_for_the_person() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let v = a
        .suggest_profile_skill(SuggestSkillInput {
            skill_name: "GraphQL".into(),
            evidence: vec![SourceRef::new(ProfileItemKind::Experience, ids.vela.clone())],
            application_id: Some(app.id.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(s.get_notification(&v.notification_id).unwrap().application_id.as_deref(), Some(app.id.as_str()));
    assert_eq!(s.pending_for_application(&app.id).unwrap().profile_suggestions, 1);
    assert_eq!(a.get_application(&app.id).unwrap().workflow.pending_for_person.profile_suggestions, Some(1));
    // Tying a suggestion to an application needs read_applications; an unknown id is refused.
    let (_, profile_only) = connect(&s, &[Scope::ReadProfile]);
    let tied = SuggestSkillInput { skill_name: "Go".into(), application_id: Some(app.id.clone()), ..Default::default() };
    assert_eq!(AgentSession::new(&s, &profile_only).suggest_profile_skill(tied).unwrap_err().code, ErrorCode::PermissionRequired);
    let ghost = SuggestSkillInput { skill_name: "Go".into(), application_id: Some("nope".into()), ..Default::default() };
    assert!(a.suggest_profile_skill(ghost).is_err());
}

#[test]
fn a_draft_and_the_suggestions_of_its_application_form_one_package() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, ALL);
    let (_, other_token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let suggest = |a: &AgentSession<'_>, name: &str, application_id: Option<&str>| {
        a.suggest_profile_skill(SuggestSkillInput {
            skill_name: name.into(),
            evidence: vec![SourceRef::new(ProfileItemKind::Experience, ids.vela.clone())],
            application_id: application_id.map(str::to_owned),
            ..Default::default()
        })
        .unwrap()
    };
    suggest(&a, "GraphQL", Some(&app.id));
    suggest(&a, "Rust", Some(&app.id));
    suggest(&a, "Go", None); // not tied to an application: stays on its own
    suggest(&AgentSession::new(&s, &other_token), "Elixir", Some(&app.id)); // another agent: its own card
    assert!(s.notification_packages().unwrap().is_empty(), "no draft yet");
    assert_eq!(s.pending_notification_count().unwrap(), 4);

    a.save_resume_draft(SaveDraftInput {
        application_id: app.id.clone(),
        sections: draft_sections(&ids),
        idempotency_key: Some("d".into()),
        ..Default::default()
    })
    .unwrap();
    let packages = s.notification_packages().unwrap();
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].suggestions.len(), 2);
    // Draft + 2 grouped suggestions = 1 request; Go and Elixir stay separate: 3 in the menu.
    assert_eq!(s.pending_notification_count().unwrap(), 3);
    let counts = s.notification_counts().unwrap();
    assert_eq!(counts.pending_by_group.get(&apply_nook_core::notifications::NotificationGroup::Profile), Some(&2));

    // Each suggestion is decided on its own; the package keeps what is still open.
    s.confirm_suggestion(&packages[0].suggestions[0].id).unwrap();
    assert_eq!(s.notification_packages().unwrap()[0].suggestions.len(), 1);
    // Once the draft is approved, the remaining suggestion goes back to being a card of its own.
    let rev = packages[0].draft.clone();
    let apply_nook_core::notifications::NotificationPayload::DraftCreated { revision_id, .. } = rev.payload else { panic!() };
    s.approve_revision(&revision_id, None, &UI).unwrap();
    assert!(s.notification_packages().unwrap().is_empty());
    assert_eq!(s.pending_notification_count().unwrap(), 3, "Rust, Go and Elixir");
}

#[test]
fn the_agent_is_told_once_when_the_person_answered_the_whole_batch() {
    // "Lote de pedidos": no signal per answer, one review when everything is answered.
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (conn_id, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let suggest = |name: &str| {
        a.suggest_profile_skill(SuggestSkillInput {
            skill_name: name.into(),
            evidence: vec![SourceRef::new(ProfileItemKind::Experience, ids.vela.clone())],
            application_id: Some(app.id.clone()),
            ..Default::default()
        })
        .unwrap()
    };
    let (s1, s2) = (suggest("GraphQL"), suggest("Rust"));
    let d = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            sections: draft_sections(&ids),
            idempotency_key: Some("d".into()),
            ..Default::default()
        })
        .unwrap();

    // One batch with the two suggestions and the draft, still open.
    let batch = s.pending_batch(&conn_id, &app.id).unwrap().unwrap();
    assert_eq!((batch.state, batch.total, batch.pending), (BatchState::Open, 3, 3));
    let w = a.get_application(&app.id).unwrap().workflow;
    assert_eq!(w.batch.as_ref().map(|b| b.id.as_str()), Some(batch.id.as_str()));
    let look = a.wait_for_batch(WaitForBatchInput { application_id: app.id.clone(), timeout_seconds: Some(0) }).unwrap();
    assert_eq!(look.state, BatchWait::Open);
    assert_eq!(look.guidance[0].code, GuidanceCode::BatchOpen);

    // Answers one by one: still open, nothing to review yet.
    s.confirm_suggestion(&s1.notification_id).unwrap();
    s.refuse_suggestion(&s2.notification_id).unwrap();
    assert_eq!(s.pending_batch(&conn_id, &app.id).unwrap().unwrap().state, BatchState::Open);
    s.approve_revision(&d.revision_id, Some(d.version), &UI).unwrap();

    // Everything answered: the workflow tells the agent to review, once.
    let w = a.get_application(&app.id).unwrap().workflow;
    let b = w.batch.expect("resolved batch is shown until the agent sees it");
    assert_eq!((b.state, b.pending), (BatchState::Resolved, 0));
    assert_eq!(w.waiting_on, WaitingOn::Agent);
    assert!(w.next_step.text.contains("Review the application now"), "{}", w.next_step.text);
    assert!(w.next_step.text.contains("1 confirmed, 1 refused, draft approved"), "{}", w.next_step.text);

    // wait_for_batch returns at once with the outcomes and marks the result as seen.
    let got = a.wait_for_batch(WaitForBatchInput { application_id: app.id.clone(), timeout_seconds: Some(5) }).unwrap();
    assert_eq!(got.state, BatchWait::Resolved);
    assert!(got.waited_seconds < 2);
    assert!(got.batch.unwrap().items.iter().all(|i| i.outcome.is_some()));
    let again = a.wait_for_batch(WaitForBatchInput { application_id: app.id.clone(), timeout_seconds: Some(0) }).unwrap();
    assert_eq!(again.state, BatchWait::None);
    assert!(a.get_application(&app.id).unwrap().workflow.batch.is_none());
}

#[test]
fn saving_a_draft_counts_as_the_review_and_a_new_round_starts_a_new_batch() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (conn_id, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let save = |key: &str| {
        a.save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            sections: draft_sections(&ids),
            idempotency_key: Some(key.into()),
            ..Default::default()
        })
        .unwrap()
    };
    let first = save("d1");
    let first_batch = s.pending_batch(&conn_id, &app.id).unwrap().unwrap();
    s.approve_revision(&first.revision_id, Some(first.version), &UI).unwrap();
    assert_eq!(s.pending_batch(&conn_id, &app.id).unwrap().unwrap().state, BatchState::Resolved);

    // The agent revises: a new draft is a new request, in a new batch; the old result is seen.
    save("d2");
    let second_batch = s.pending_batch(&conn_id, &app.id).unwrap().unwrap();
    assert_eq!(second_batch.state, BatchState::Open);
    assert_ne!(second_batch.id, first_batch.id);

    // Another agent's batch is not visible to this one, and PDF notices are never batched.
    let (_, other_token) = connect(&s, ALL);
    let other = AgentSession::new(&s, &other_token);
    let none = other.wait_for_batch(WaitForBatchInput { application_id: app.id.clone(), timeout_seconds: Some(0) }).unwrap();
    assert_eq!(none.state, BatchWait::None);
    let tied = s.list_notifications(apply_nook_core::notifications::NotificationState::Pending, None).unwrap();
    assert!(tied.iter().all(|n| n.batch_id.is_some() == matches!(n.kind, apply_nook_core::notifications::NotificationKind::DraftCreated)));
}

#[test]
fn waiting_for_a_batch_needs_read_access_and_a_known_application() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Lumi");
    let (_, no_read) = connect(&s, &[Scope::PrepareResumes]);
    let e = AgentSession::new(&s, &no_read)
        .wait_for_batch(WaitForBatchInput { application_id: app.id.clone(), timeout_seconds: Some(0) })
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::PermissionRequired);
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    assert!(a.wait_for_batch(WaitForBatchInput { application_id: "nope".into(), timeout_seconds: Some(0) }).is_err());
    assert_eq!(a.wait_for_batch(WaitForBatchInput::default()).unwrap_err().code, ErrorCode::MissingData);
}

#[test]
fn waiting_returns_as_soon_as_another_process_answers_the_batch() {
    // The desktop is another process writing to the same database file.
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = file_store(dir.path());
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let v = a
        .suggest_profile_skill(SuggestSkillInput {
            skill_name: "GraphQL".into(),
            evidence: vec![SourceRef::new(ProfileItemKind::Experience, ids.vela.clone())],
            application_id: Some(app.id.clone()),
            ..Default::default()
        })
        .unwrap();
    let path = dir.path().join("apply-nook.db");
    let id = v.notification_id.clone();
    let desktop = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let (d, _) = (Store::open_no_migrate(&path).unwrap(), ());
        d.confirm_suggestion(&id).unwrap();
    });
    let started = std::time::Instant::now();
    let got = a.wait_for_batch(WaitForBatchInput { application_id: app.id.clone(), timeout_seconds: Some(20) }).unwrap();
    desktop.join().unwrap();
    assert_eq!(got.state, BatchWait::Resolved);
    assert!(started.elapsed() < std::time::Duration::from_secs(10), "returned long before the timeout");
}

#[test]
fn query_profile_always_returns_education_and_every_experience() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    s.add_education(EducationInput {
        course: "Segurança da Informação".into(),
        institution: "Fatec".into(),
        ..Default::default()
    })
    .unwrap();
    let (_, token) = connect(&s, &[Scope::ReadProfile]);
    let a = AgentSession::new(&s, &token);
    // Terms that match nothing about education nor the Atlas experience.
    let out = a.query_profile(QueryProfileInput { terms: vec!["React".into()], ..Default::default() }).unwrap();
    assert_eq!(out.education.len(), 1, "education is never filtered out by the terms");
    assert!(out.guidance.iter().any(|g| g.code == GuidanceCode::EducationPriority));
    let atlas = out.experiences.iter().find(|e| e.id == ids.atlas).expect("every experience is returned");
    assert!(!atlas.matched);
    assert!(out.experiences.iter().find(|e| e.id == ids.vela).unwrap().matched);
    assert!(out.guidance.iter().any(|g| g.code == GuidanceCode::ExperiencesAllReturned));
    // An explicit kinds filter is still honoured.
    let only = a
        .query_profile(QueryProfileInput { kinds: vec![ProfileItemKind::Skill], ..Default::default() })
        .unwrap();
    assert!(only.education.is_empty() && only.experiences.is_empty());
}

#[test]
fn the_draft_answer_lists_the_education_and_experiences_it_left_out() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let edu = s
        .add_education(EducationInput { course: "Segurança da Informação".into(), institution: "Fatec".into(), ..Default::default() })
        .unwrap();
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let saved = a
        .save_resume_draft(SaveDraftInput {
            application_id: app.id.clone(),
            sections: draft_sections(&ids),
            idempotency_key: Some("d".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(saved.omitted.education.len(), 1);
    assert_eq!(saved.omitted.education[0].id, edu.id);
    assert_eq!(saved.omitted.experiences.len(), 1, "Atlas is not in the draft");
    assert!(saved.guidance.iter().any(|g| g.code == GuidanceCode::EducationOmitted));
    assert!(saved.guidance.iter().any(|g| g.code == GuidanceCode::ExperiencesOmitted));
}

#[test]
fn the_profile_review_lists_a_few_topics_and_skips_refused_ones() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let (_, token) = connect(&s, &[Scope::ReadProfile]);
    let a = AgentSession::new(&s, &token);
    let review = a.get_profile_review(ProfileReviewInput::default()).unwrap();
    assert!(review.opportunities.len() <= DEFAULT_TOPICS);
    // TypeScript and Acessibilidade are linked to Vela but no bullet describes them.
    let not_described = review
        .opportunities
        .iter()
        .find(|o| o.code == OpportunityCode::SkillNotDescribed && o.experience_id.as_deref() == Some(ids.vela.as_str()))
        .expect("skills linked but never described");
    assert!(not_described.skills.contains(&"TypeScript".to_string()));
    assert!(!not_described.skills.contains(&"React".to_string()), "React is in a bullet");
    assert!(review.guidance.iter().any(|g| g.code == GuidanceCode::ProfileInterview));
    // Atlas has a single bullet: a thin experience.
    assert!(review.opportunities.iter().any(|o| o.code == OpportunityCode::ThinExperience && o.experience_id.as_deref() == Some(ids.atlas.as_str())));
    assert_no_personal_data(&review);
    assert!(review.opportunities.windows(2).all(|w| w[0].priority <= w[1].priority));

    // The person refuses the bullets: the same topic does not come back.
    let (_, w) = connect(&s, ALL);
    let n = AgentSession::new(&s, &w)
        .suggest_profile_bullets(SuggestBulletsInput {
            experience_id: ids.vela.clone(),
            bullets: vec!["Escrevi componentes em TypeScript".into()],
            skill_ids: not_described.skill_ids.clone(),
            ..Default::default()
        })
        .unwrap();
    s.refuse_suggestion(&n.notification_id).unwrap();
    let again = a.get_profile_review(ProfileReviewInput::default()).unwrap();
    assert!(!again
        .opportunities
        .iter()
        .any(|o| o.code == OpportunityCode::SkillNotDescribed && o.experience_id.as_deref() == Some(ids.vela.as_str())));
}

#[test]
fn interview_suggestions_join_the_batch_and_confirming_changes_the_profile() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    let (conn_id, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let bullets = a
        .suggest_profile_bullets(SuggestBulletsInput {
            experience_id: ids.vela.clone(),
            bullets: vec!["Escrevi componentes em TypeScript".into()],
            skill_ids: vec![ids.ts.clone()],
            application_id: Some(app.id.clone()),
        })
        .unwrap();
    let project = a
        .suggest_profile_project(SuggestProjectInput {
            name: "Painel de métricas".into(),
            description: Some("Painel interno".into()),
            skill_ids: vec![ids.react.clone()],
            application_id: Some(app.id.clone()),
            ..Default::default()
        })
        .unwrap();
    // Without the application they stay loose cards.
    a.suggest_profile_project(SuggestProjectInput { name: "Solto".into(), ..Default::default() }).unwrap();
    // A skill that is not in the profile is refused: new skills go through suggest_profile_skill.
    assert!(a
        .suggest_profile_bullets(SuggestBulletsInput {
            experience_id: ids.vela.clone(),
            bullets: vec!["x".into()],
            skill_ids: vec!["nope".into()],
            ..Default::default()
        })
        .is_err());
    // Bad sizes are refused.
    assert!(a
        .suggest_profile_bullets(SuggestBulletsInput { experience_id: ids.vela.clone(), bullets: vec![], ..Default::default() })
        .is_err());
    assert!(a
        .suggest_profile_bullets(SuggestBulletsInput {
            experience_id: ids.vela.clone(),
            bullets: vec!["a".repeat(301)],
            ..Default::default()
        })
        .is_err());

    let batch = s.pending_batch(&conn_id, &app.id).unwrap().expect("the interview suggestions form the batch");
    assert_eq!(batch.items.len(), 2);
    assert!(batch.items.iter().all(|i| !i.label.is_empty()), "{:?}", batch.items);

    // Nothing changed before the person decides.
    assert_eq!(s.get_profile().unwrap().projects.len(), 1);
    let before = s.get_profile().unwrap().experiences.iter().find(|e| e.id == ids.vela).unwrap().clone();

    let rev = draft(&s, &app.id, &ids);
    let approved = s.approve_revision(&rev.id, Some(rev.version), &UI).unwrap().revision;

    s.confirm_suggestion(&bullets.notification_id).unwrap();
    s.confirm_suggestion(&project.notification_id).unwrap();
    let p = s.get_profile().unwrap();
    let vela = p.experiences.iter().find(|e| e.id == ids.vela).unwrap();
    assert_eq!(vela.bullets.len(), before.bullets.len() + 1);
    assert!(vela.bullets.iter().any(|b| b.contains("TypeScript")));
    assert!(vela.revision > before.revision);
    assert_eq!(p.projects.len(), 2);
    assert!(p.projects.iter().any(|x| x.name == "Painel de métricas" && x.skill_ids == vec![ids.react.clone()]));
    // The change to a fact the approved resume uses withdraws that approval.
    let now = s.get_revision(&approved.id).unwrap();
    assert_eq!(now.state(), apply_nook_core::resumes::RevisionState::ApprovalWithdrawn);
    // Confirming twice adds nothing twice.
    let again = a
        .suggest_profile_bullets(SuggestBulletsInput {
            experience_id: ids.vela.clone(),
            bullets: vec!["Escrevi componentes em TypeScript".into()],
            ..Default::default()
        })
        .unwrap();
    s.confirm_suggestion(&again.notification_id).unwrap();
    let vela = s.get_profile().unwrap().experiences.into_iter().find(|e| e.id == ids.vela).unwrap();
    assert_eq!(vela.bullets.len(), before.bullets.len() + 1);
}

#[test]
fn the_profile_review_and_the_suggestions_need_their_permissions() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let (_, none) = connect(&s, &[Scope::ReadApplications]);
    let a = AgentSession::new(&s, &none);
    assert!(a.get_profile_review(ProfileReviewInput::default()).is_err());
    assert!(a
        .suggest_profile_bullets(SuggestBulletsInput {
            experience_id: ids.vela.clone(),
            bullets: vec!["x".into()],
            ..Default::default()
        })
        .is_err());
}

#[test]
fn sending_back_what_was_read_keeps_the_description_and_the_approval() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Desenvolvedora Front-end", "Rota");
    let text = format!(
        "{JOB_PT}\nEmpresa fundada em 2010 - 2012, com sede em São Paulo, SP. Salário de 10.000 - 15.000. Contrato 2025-2026."
    );
    s.set_description(&app.id, &text, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);

    let read = a.get_application(&app.id).unwrap();
    assert_eq!(read.description.as_ref().unwrap().text.as_deref(), Some(text.as_str()));
    assert_eq!(read.redacted_excerpts, 0);
    let out = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(read.version),
            changes: ApplicationChanges { description: read.description.unwrap().text, ..Default::default() },
        })
        .unwrap();
    assert_eq!(out.application.unwrap().description_versions, 1);
    assert!(s.get_revision(&rev.id).unwrap().is_current(), "the approval is still valid");
}

#[test]
fn the_hidden_content_marker_is_never_written_back() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Desenvolvedora Front-end", "Rota");
    let text = format!("{JOB_PT}\nEnvie o currículo para rh@empresa.example.");
    s.set_description(&app.id, &text, &UI).unwrap();
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);

    let read = a.get_application(&app.id).unwrap();
    assert_eq!(read.redacted_excerpts, 1);
    let filtered = read.description.unwrap().text.unwrap();
    let err = a
        .update_application(UpdateApplicationInput {
            application_id: app.id.clone(),
            expected_version: Some(read.version),
            changes: ApplicationChanges {
                details: Some(DetailsInput { salary: Some("10k".into()), ..Default::default() }),
                description: Some(filtered),
                ..Default::default()
            },
        })
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
    assert_eq!(err.field.as_deref(), Some("description"));
    let kept = s.application_detail(&app.id).unwrap();
    assert_eq!(kept.application.salary, None, "nothing was written");
    assert_eq!(kept.description.unwrap().text, text);

    let mut sections = draft_sections(&ids);
    sections[0].items[0].proposed_text = Some("Liderei a migração [protected]".into());
    let err = a
        .save_resume_draft(SaveDraftInput { application_id: app.id.clone(), sections, ..Default::default() })
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
    assert!(s.list_revisions(&app.id).unwrap().is_empty());
}

#[test]
fn the_left_out_facts_have_no_labels_without_read_profile() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    s.add_education(EducationInput { course: "Segurança da Informação".into(), institution: "Fatec".into(), ..Default::default() })
        .unwrap();
    let app = new_app(&s, "Dev", "Lumi");
    let (_, token) = connect(&s, &[Scope::PrepareResumes]);
    let a = AgentSession::new(&s, &token);
    let saved = a
        .save_resume_draft(SaveDraftInput { application_id: app.id.clone(), sections: draft_sections(&ids), ..Default::default() })
        .unwrap();
    assert_eq!(saved.omitted.education.len(), 1);
    assert!(saved.omitted.education.iter().chain(&saved.omitted.experiences).all(|f| f.label.is_empty()));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(!json.contains("Fatec") && !json.contains("Atlas"), "{json}");
}

#[test]
fn agents_do_not_change_archived_applications() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Lumi");
    s.archive_application(&app.id, &UI).unwrap();
    let (_, token) = connect(&s, ALL);
    let a = AgentSession::new(&s, &token);
    let version = a.get_application(&app.id).unwrap().version;

    let update = a.update_application(UpdateApplicationInput {
        application_id: app.id.clone(),
        expected_version: Some(version),
        changes: ApplicationChanges {
            status: Some(StatusChangeInput { to: ApplicationStatus::Closed, close_reason: Some(CloseReason::Withdrawn), note: None }),
            ..Default::default()
        },
    });
    assert_eq!(update.unwrap_err().code, ErrorCode::ApplicationArchived);
    let draft = a.save_resume_draft(SaveDraftInput {
        application_id: app.id.clone(),
        sections: draft_sections(&ids),
        ..Default::default()
    });
    assert_eq!(draft.unwrap_err().code, ErrorCode::ApplicationArchived);
    let suggestion = a.suggest_profile_project(SuggestProjectInput {
        name: "Painel".into(),
        application_id: Some(app.id.clone()),
        ..Default::default()
    });
    assert_eq!(suggestion.unwrap_err().code, ErrorCode::ApplicationArchived);
}
