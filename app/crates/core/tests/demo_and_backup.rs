mod common;

use apply_nook_core::actions::Focus;
use apply_nook_core::backup::*;
use apply_nook_core::dashboard::{ListQuery, ResumeSummaryState};
use apply_nook_core::demo::seed_demo;
use apply_nook_core::generation::JobState;
use apply_nook_core::mcp::{ClientKind, Scope};
use apply_nook_core::notifications::{NotificationGroup, NotificationState};
use apply_nook_core::pdf_engine::{FakeBehavior, FakeEngine};
use apply_nook_core::*;
use common::*;

#[test]
fn demo_data_matches_the_design_canvas() {
    let (s, clock) = store();
    let summary = seed_demo(&s, &*clock).unwrap();
    assert!(summary.seeded);
    // Six requests, but the evidence suggestion travels in the package of the Lumi draft.
    assert_eq!(summary.pending_notifications, 5);
    let rota = s.application_detail(summary.rota_application_id.as_deref().unwrap()).unwrap();
    assert_eq!(rota.application.title, "Desenvolvedora Front-end Sênior");
    assert_eq!(rota.application.status, ApplicationStatus::InProcess);
    assert_eq!((rota.progress.done, rota.progress.total), (3, 5));
    let next = rota.next_action.unwrap();
    assert_eq!(next.due_date, Some(clock.today()));
    assert_eq!(next.due_time, chrono::NaiveTime::from_hms_opt(15, 0, 0));
    assert_eq!(rota.revisions.len(), 3);
    assert!(rota.revisions[0].is_current());
    assert_eq!(rota.resume.state, ResumeSummaryState::Sent);
    assert_eq!(rota.resume.version_number, Some(2));
    assert!(rota.application.origin.is_mcp());

    let home = s.home_summary().unwrap();
    assert!(home.focus.overdue >= 2, "{:?}", home.focus);
    assert!(home.focus.today >= 2);
    assert!(home.focus.next7 >= 2);
    assert!(home.focus.to_document >= 2);
    assert!(home.status_counts.iter().all(|(_, n)| *n > 0), "{:?}", home.status_counts);
    assert!(home.weeks_with_activity >= 5, "{:?}", home.activity);
    let list = s.list_applications(&ListQuery::default()).unwrap();
    assert_eq!(list.focus_counts, home.focus);
    assert!(list.rows.len() >= 11);
    assert_eq!(s.list_archived("").unwrap().len(), 2);
    let counts = s.notification_counts().unwrap();
    for g in NotificationGroup::ALL {
        assert!(counts.pending_by_group.get(g).copied().unwrap_or(0) >= 1, "{g:?}");
    }
    assert_eq!(counts.resolved_by_group[&NotificationGroup::Pdf], 1);
    assert!(s.list_connections().unwrap().iter().any(|c| c.client_kind == ClientKind::ClaudeDesktop));
    let profile = s.get_profile().unwrap();
    assert_eq!(profile.identity.display_name, "Marina Duarte");
    assert!(profile.skill_named("reactjs").is_some());
    // Seeding twice is a no-op.
    assert!(!seed_demo(&s, &*clock).unwrap().seeded);
    let _ = Focus::Any;
}

#[test]
fn backup_round_trip_restores_data_with_links_and_operational_state_reset() {
    let dir = tempfile::tempdir().unwrap();
    let (s, clock) = file_store(dir.path());
    seed_demo(&s, &*clock).unwrap();
    let ids_profile = s.get_profile().unwrap();
    let rota_id = s
        .list_applications(&ListQuery { search: "rota".into(), ..Default::default() })
        .unwrap()
        .rows[0]
        .id
        .clone();
    let before = s.application_detail(&rota_id).unwrap();
    let backup = dir.path().join("copia.backup");
    let summary = s.export_backup(&backup).unwrap();
    assert!(summary.size_bytes > 0);
    assert_eq!(s.settings().unwrap().last_backup.unwrap().path, backup);
    let text = std::fs::read_to_string(&backup).unwrap();
    assert!(!text.contains("token_hash") && !text.contains("idempotency"));

    // Changes after the backup are replaced; an open job is dropped.
    new_app(&s, "Depois da cópia", "Nova");
    let rev = s.current_revision(&rota_id).unwrap().unwrap();
    s.request_generation(&rev.id, None).unwrap();
    let inspection = s.inspect_backup(&backup).unwrap();
    assert_eq!(inspection.counts.applications, 15);
    assert_eq!(inspection.counts, summary.counts);
    assert_eq!(inspection.current_applications, 16);
    assert_eq!(inspection.jobs_to_cancel, 1);
    assert!(!inspection.will_upgrade);
    let old_instance = s.instance_id().unwrap();

    let out = s
        .restore_backup(&backup, &RestoreOptions { pre_restore_backup_dir: Some(dir.path().join("antes")) })
        .unwrap();
    assert!(out.pre_restore_backup.unwrap().path.exists());
    assert_eq!(out.cancelled_jobs, 1);
    assert!(out.approvals_made_historical >= 1);
    assert_ne!(s.instance_id().unwrap(), old_instance);
    assert!(s.list_jobs(50).unwrap().is_empty(), "queue restarts empty");
    assert!(s.list_connections().unwrap().is_empty(), "agents must reconnect");
    assert_eq!(s.pending_notification_count().unwrap(), 0);
    assert!(s.list_applications(&ListQuery { search: "depois".into(), ..Default::default() }).unwrap().rows.is_empty());

    let after = s.application_detail(&rota_id).unwrap();
    assert_eq!(after.steps, before.steps);
    assert_eq!(after.submissions, before.submissions);
    assert_eq!(after.generations.len(), before.generations.len());
    let not_invalidation = |e: &&events::Event| !matches!(e.data, events::EventData::ApprovalInvalidated { .. });
    assert_eq!(
        after.events.iter().filter(not_invalidation).cloned().collect::<Vec<_>>(),
        before.events.iter().filter(not_invalidation).cloned().collect::<Vec<_>>()
    );
    assert_eq!(s.get_profile().unwrap().skills, ids_profile.skills);
    // Approvals are kept as history: new first generations need a new approval.
    let r = after.revisions.iter().find(|r| r.number == 3).unwrap();
    assert!(!r.is_current() && r.last_approval.is_some());
    assert_eq!(s.request_generation(&r.id, None).unwrap_err().code(), Some(Code::RevisionNotApproved));
    // A generated version can still be downloaded from history.
    let v2 = after.revisions.iter().find(|r| r.number == 2).unwrap();
    let m = s.generate_for_download(&v2.id, &FakeEngine::new(FakeBehavior::Legible)).unwrap();
    assert!(matches!(m, generation::ManualGeneration::Ready { .. }));
    // Installation preferences survive.
    assert!(s.settings().unwrap().first_run_completed);
    // The store keeps working (WAL) and another process sees the new file.
    let other = Store::open_no_migrate(dir.path().join("apply-nook.db")).unwrap();
    assert_eq!(other.instance_id().unwrap(), s.instance_id().unwrap());
}

struct FailingSwapper;
impl DbSwapper for FailingSwapper {
    fn swap(&self, _prepared: &std::path::Path, live: &std::path::Path, displaced: &std::path::Path) -> std::io::Result<()> {
        std::fs::rename(live, displaced)?;
        Err(std::io::Error::other("simulated swap failure"))
    }
}

#[test]
fn failed_swap_keeps_the_previous_database() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = file_store(dir.path());
    new_app(&s, "Na cópia", "A");
    let backup = dir.path().join("b.backup");
    s.export_backup(&backup).unwrap();
    new_app(&s, "Depois", "B");
    let c = s.create_connection(ClientKind::Codex, "Codex").unwrap();
    s.set_scopes(&c.connection.id, &[Scope::ReadApplications]).unwrap();
    let err = s.restore_backup_with(&backup, &RestoreOptions::default(), &FailingSwapper).unwrap_err();
    assert_eq!(err.code(), Some(Code::RestoreSwapFailed));
    assert_eq!(s.list_applications(&ListQuery::default()).unwrap().rows.len(), 2);
    assert_eq!(s.list_connections().unwrap().len(), 1);
    new_app(&s, "Ainda funciona", "C");
    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("restore") || n.contains("before-restore"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn inspect_rejects_tampered_or_newer_or_broken_backups() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = file_store(dir.path());
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    approved(&s, &app.id, &ids);
    let path = dir.path().join("x.backup");
    s.export_backup(&path).unwrap();
    let original: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();

    let write = |v: &serde_json::Value| {
        let p = dir.path().join("t.backup");
        std::fs::write(&p, serde_json::to_vec(v).unwrap()).unwrap();
        p
    };
    let mut tampered = original.clone();
    tampered["data"]["tables"]["applications"][0]["title"] = "Outro".into();
    assert_eq!(s.inspect_backup(&write(&tampered)).unwrap_err().code(), Some(Code::BackupChecksumMismatch));

    let mut newer = original.clone();
    newer["schema_version"] = 99.into();
    assert_eq!(s.inspect_backup(&write(&newer)).unwrap_err().code(), Some(Code::BackupTooNew));

    let mut broken = original.clone();
    broken["data"]["tables"]["applications"] = serde_json::json!([]);
    let data = broken["data"].clone();
    broken["checksum"] = util::sha256_hex(serde_json::to_string(&data).unwrap().as_bytes()).into();
    assert_eq!(s.inspect_backup(&write(&broken)).unwrap_err().code(), Some(Code::BackupBrokenReferences));

    std::fs::write(dir.path().join("junk.backup"), b"not json").unwrap();
    assert_eq!(s.inspect_backup(&dir.path().join("junk.backup")).unwrap_err().code(), Some(Code::BackupInvalid));
    assert!(s.inspect_backup(&path).is_ok());
    let _ = (JobState::Pending, NotificationState::Pending);
}

#[test]
fn factory_reset_erases_everything_including_the_file_content() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apply-nook.db");
    let s = Store::open(&path).unwrap();
    seed_demo(&s, s.clock()).unwrap();
    s.set_first_run_completed(true).unwrap();
    s.set_theme(apply_nook_core::settings::Theme::Light).unwrap();
    let old = s.instance_id().unwrap();

    s.factory_reset().unwrap();

    let p = s.get_profile().unwrap();
    assert!(p.identity.display_name.is_empty() && p.experiences.is_empty() && p.skills.is_empty());
    assert!(s.list_applications(&ListQuery::default()).unwrap().rows.is_empty());
    assert!(s.list_archived("").unwrap().is_empty());
    assert!(s.list_connections().unwrap().is_empty());
    assert_eq!(s.pending_notification_count().unwrap(), 0);
    assert_eq!(s.settings().unwrap(), Store::open_in_memory().unwrap().settings().unwrap());
    assert!(!s.service_status().unwrap().installed);
    assert_ne!(s.instance_id().unwrap(), old);
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(13).any(|w| w == b"Marina Duarte"));

    // The database keeps working, here and for a new opening.
    drop(s);
    let s = Store::open(&path).unwrap();
    assert!(!s.settings().unwrap().first_run_completed);
    assert!(seed_demo(&s, s.clock()).unwrap().seeded);
}

#[test]
fn the_demo_never_touches_a_filled_database() {
    let (s, clock) = store();
    seed_profile(&s);
    let before = s.get_profile().unwrap();
    assert!(!seed_demo(&s, &*clock).unwrap().seeded);
    assert_eq!(s.get_profile().unwrap(), before);
    assert!(s.list_connections().unwrap().is_empty());
}
