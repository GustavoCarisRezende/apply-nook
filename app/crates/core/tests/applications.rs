mod common;

use apply_nook_core::actions::Focus;
use apply_nook_core::applications::*;
use apply_nook_core::dashboard::{ListQuery, StatusTab};
use apply_nook_core::events::EventData;
use apply_nook_core::submissions::SubmissionState;
use apply_nook_core::*;
use common::*;

#[test]
fn quick_add_requires_title_and_company() {
    let (s, _) = store();
    let err = s
        .create_application(
            NewApplication {
                title: " ".into(),
                company: "Rota".into(),
                ..Default::default()
            },
            &UI,
        )
        .unwrap_err();
    assert_eq!(err.code(), Some(Code::RequiredField));
    let app = new_app(&s, "Dev", "Rota");
    assert_eq!(app.status, ApplicationStatus::Saved);
    assert!(app.is_active());
}

#[test]
fn acceptance_register_opportunity_and_find_it() {
    let (s, _) = store();
    let app = s
        .create_application(
            NewApplication {
                title: "Desenvolvedora Front-end Sênior".into(),
                company: "Rota Fintech".into(),
                url: Some("https://rota.example/jobs/42".into()),
                description: Some(JOB_PT.into()),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    let list = s
        .list_applications(&ListQuery {
            search: "senior rota".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(list.rows.is_empty(), "search matches title OR company, not both words across");
    let list = s
        .list_applications(&ListQuery {
            search: "FRONT-END SENIOR".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list.rows.len(), 1);
    let desc = s.current_description(&app.id).unwrap().unwrap();
    assert_eq!(desc.text, JOB_PT);
    assert_eq!(desc.number, 1);
    assert_eq!(desc.lang, Some(Lang::PtBr));
}

#[test]
fn duplicates_by_url_or_normalized_title_company() {
    let (s, _) = store();
    let a = s
        .create_application(
            NewApplication {
                title: "Desenvolvedora Front-end Sênior".into(),
                company: "Rota Fintech".into(),
                url: Some("https://www.rota.example/jobs/42/".into()),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    let d = s.find_duplicates("desenvolvedora front-end senior", "ROTA fintech", None).unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].matched_by, DuplicateMatchKind::TitleAndCompany);
    let d = s.find_duplicates("Outra", "Outra", Some("http://rota.example/jobs/42?utm=1")).unwrap();
    assert_eq!(d[0].matched_by, DuplicateMatchKind::Url);
    assert_eq!(d[0].application_id, a.id);
    let out = s
        .create_application_checked(
            NewApplication {
                title: "Desenvolvedora Front-end Senior".into(),
                company: "Rota Fintech".into(),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    assert!(matches!(out, CreateOutcome::PossibleDuplicates { .. }));
}

#[test]
fn update_with_stale_version_conflicts_and_records_history() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    let updated = s
        .update_application(
            &app.id,
            Some(app.version),
            ApplicationPatch {
                location: Some(Some("Remoto".into())),
                work_mode: Some(Some(WorkMode::Remote)),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    assert_eq!(updated.version, app.version + 1);
    let err = s
        .update_application(&app.id, Some(app.version), ApplicationPatch::default(), &UI)
        .unwrap_err();
    assert!(matches!(err, CoreError::Conflict { .. }));
    let events = s.list_events(&app.id).unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(&e.data, EventData::DetailsEdited { fields } if fields.contains(&"location".to_string()))));
}

#[test]
fn closed_requires_reason_and_corrections_stay_in_history() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    let err = s
        .change_status(&app.id, None, ApplicationStatus::Closed, None, None, &UI)
        .unwrap_err();
    assert_eq!(err.code(), Some(Code::CloseReasonRequired));
    s.change_status(&app.id, None, ApplicationStatus::InProcess, None, None, &UI).unwrap();
    let app = s
        .change_status(&app.id, None, ApplicationStatus::Sent, None, Some("correção".into()), &UI)
        .unwrap();
    assert_eq!(app.status, ApplicationStatus::Sent);
    let changes = s
        .list_events(&app.id)
        .unwrap()
        .into_iter()
        .filter(|e| matches!(e.data, EventData::StatusChanged { .. }))
        .count();
    assert_eq!(changes, 2);
    let closed = s
        .change_status(&app.id, None, ApplicationStatus::Closed, Some(CloseReason::Rejected), None, &UI)
        .unwrap();
    assert_eq!(closed.close_reason, Some(CloseReason::Rejected));
    assert!(!closed.is_active());
}

#[test]
fn archive_hides_from_list_and_unarchive_restores_same_status() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    s.change_status(&app.id, None, ApplicationStatus::InProcess, None, None, &UI).unwrap();
    s.archive_application(&app.id, &UI).unwrap();
    assert!(s.list_applications(&ListQuery::default()).unwrap().rows.is_empty());
    let archived = s.list_archived("ROTA").unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].status, ApplicationStatus::InProcess);
    let back = s.unarchive_application(&app.id, &UI).unwrap();
    assert_eq!(back.status, ApplicationStatus::InProcess);
    assert_eq!(s.list_applications(&ListQuery::default()).unwrap().rows.len(), 1);
    let kinds: Vec<String> = s.list_events(&app.id).unwrap().iter().map(|e| e.data.kind()).collect();
    assert!(kinds.contains(&"archived".to_string()) && kinds.contains(&"unarchived".to_string()));
}

#[test]
fn already_sent_registers_documented_submission_with_unknown_details() {
    let (s, _) = store();
    let app = s
        .create_application(
            NewApplication {
                title: "Dev".into(),
                company: "Rota".into(),
                already_sent: Some(AlreadySent::default()),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    assert_eq!(app.status, ApplicationStatus::Sent);
    let subs = s.list_submissions(&app.id).unwrap();
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].state, SubmissionState::Documented);
    assert!(subs[0].document_pending);
    let list = s
        .list_applications(&ListQuery {
            focus: Focus::ToDocument,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list.rows.len(), 1);

    let later = s
        .create_application(
            NewApplication {
                title: "Dev 2".into(),
                company: "Lumi".into(),
                status: Some(ApplicationStatus::InProcess),
                already_sent: Some(AlreadySent {
                    external_file_name: Some("cv-lumi.pdf".into()),
                    channel: Some("LinkedIn".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    assert_eq!(later.status, ApplicationStatus::InProcess);
    let sub = &s.list_submissions(&later.id).unwrap()[0];
    assert!(!sub.document_pending);
    assert_eq!(sub.external_file_name.as_deref(), Some("cv-lumi.pdf"));
}

#[test]
fn notes_autosave_and_feedback_counts_in_history() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    s.save_notes(&app.id, "Preparar case").unwrap();
    let again = s.get_application(&app.id).unwrap();
    assert_eq!(again.notes, "Preparar case");
    assert_eq!(again.version, app.version, "notes do not bump the version");
    s.add_feedback(
        &app.id,
        NewFeedback {
            received_on: date(2026, 12, 4),
            channel: Some("E-mail".into()),
            content: "Aprovada na triagem".into(),
        },
        &UI,
    )
    .unwrap();
    assert_eq!(s.list_feedback(&app.id).unwrap().len(), 1);
    assert!(s
        .list_events(&app.id)
        .unwrap()
        .iter()
        .any(|e| matches!(e.data, EventData::Feedback { .. })));
}

#[test]
fn status_tab_counts_and_closed_tab() {
    let (s, _) = store();
    let a = new_app(&s, "A", "X");
    new_app(&s, "B", "Y");
    s.change_status(&a.id, None, ApplicationStatus::Closed, Some(CloseReason::Withdrawn), None, &UI)
        .unwrap();
    let list = s.list_applications(&ListQuery::default()).unwrap();
    assert_eq!(list.rows.len(), 1);
    assert_eq!(list.status_counts[&StatusTab::Active], 1);
    assert_eq!(list.status_counts[&StatusTab::Closed], 1);
    assert_eq!(list.active_count, 1);
    let closed = s
        .list_applications(&ListQuery {
            status: StatusTab::Closed,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(closed.rows[0].id, a.id);
}
