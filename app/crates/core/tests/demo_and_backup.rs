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

/// Fails halfway through the copy, as a full disk or a crash would.
struct FailingReplacer;
impl DbReplacer for FailingReplacer {
    fn replace(&self, prepared: &rusqlite::Connection, live: &mut rusqlite::Connection) -> apply_nook_core::Result<()> {
        let copy = rusqlite::backup::Backup::new(prepared, live)?;
        assert_eq!(copy.step(3)?, rusqlite::backup::StepResult::More, "the copy must stop halfway");
        Err(std::io::Error::other("simulated copy failure").into())
    }
}

fn integrity(path: &std::path::Path) -> (String, String) {
    let c = rusqlite::Connection::open(path).unwrap();
    let ok = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    let mode = c.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
    (ok, mode)
}

fn titles(s: &Store) -> Vec<String> {
    let mut out: Vec<String> = s.list_applications(&ListQuery::default()).unwrap().rows.into_iter().map(|r| r.title).collect();
    out.sort();
    out
}

#[test]
fn a_failed_copy_keeps_the_previous_database() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = file_store(dir.path());
    new_app(&s, "Na cópia", "A");
    let backup = dir.path().join("b.backup");
    s.export_backup(&backup).unwrap();
    new_app(&s, "Depois", "B");
    let c = s.create_connection(ClientKind::Codex, "Codex").unwrap();
    s.set_scopes(&c.connection.id, &[Scope::ReadApplications]).unwrap();
    let err = s.restore_backup_with(&backup, &RestoreOptions::default(), &FailingReplacer).unwrap_err();
    assert_eq!(err.code(), Some(Code::RestoreSwapFailed));
    assert_eq!(s.list_applications(&ListQuery::default()).unwrap().rows.len(), 2);
    assert_eq!(s.list_connections().unwrap().len(), 1);
    new_app(&s, "Ainda funciona", "C");
    assert_eq!(integrity(&dir.path().join("apply-nook.db")), ("ok".into(), "wal".into()));
    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("restore") || n.contains("before-restore"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

/// The MCP service and the adapters keep the database open while the desktop restores it.
/// Windows does not let such a file be renamed, so the restore writes into it.
#[test]
fn restore_writes_into_the_open_file_without_renaming_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apply-nook.db");
    let (s, clock) = file_store(dir.path());
    new_app(&s, "Na cópia", "A");
    let backup = dir.path().join("b.backup");
    s.export_backup(&backup).unwrap();
    new_app(&s, "Depois", "B");
    let token = s.create_connection(ClientKind::Codex, "Codex").unwrap().token;
    let service = Store::open_no_migrate_with_clock(&path, clock).unwrap();
    assert!(service.authenticate(&token).is_ok());
    // A reader in the middle of a transaction does not hold the restore back.
    let reader = rusqlite::Connection::open(&path).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    let count = |c: &rusqlite::Connection| c.query_row("SELECT COUNT(*) FROM applications", [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count(&reader), 2);
    #[cfg(unix)]
    let inode = std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap());
    let seen = s.change_token().unwrap();

    s.restore_backup(&backup, &RestoreOptions::default()).unwrap();

    #[cfg(unix)]
    assert_eq!(inode, std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap()));
    assert_eq!(count(&reader), 2, "its snapshot is the one from before");
    reader.execute_batch("COMMIT").unwrap();
    assert_eq!(count(&reader), 1);
    assert_ne!(s.change_token().unwrap(), seen);
    assert_eq!(titles(&s), ["Na cópia"]);
    // The other process reads the restored data through the connection it already had.
    assert!(!service.is_stale().unwrap());
    assert_eq!(service.instance_id().unwrap(), s.instance_id().unwrap());
    assert_eq!(titles(&service), ["Na cópia"]);
    assert_eq!(service.authenticate(&token).unwrap_err().code(), Some(Code::InvalidToken));
    new_app(&service, "Do serviço", "C");
    assert_eq!(titles(&s), ["Do serviço", "Na cópia"]);
    assert_eq!(integrity(&path), ("ok".into(), "wal".into()));
}

#[test]
fn restore_waits_for_another_process_to_finish_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apply-nook.db");
    let (s, _) = file_store(dir.path());
    new_app(&s, "Na cópia", "A");
    let backup = dir.path().join("b.backup");
    s.export_backup(&backup).unwrap();
    new_app(&s, "Depois", "B");

    let writer = rusqlite::Connection::open(&path).unwrap();
    writer.execute_batch("BEGIN IMMEDIATE; UPDATE applications SET title = title;").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        writer.execute_batch("COMMIT").unwrap();
    });
    s.restore_backup(&backup, &RestoreOptions::default()).unwrap();
    release.join().unwrap();
    assert_eq!(titles(&s), ["Na cópia"]);
}

#[test]
fn restore_handles_a_database_with_another_page_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apply-nook.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA page_size = 8192; CREATE TABLE t (x); DROP TABLE t;")
        .unwrap();
    let (s, _) = file_store(dir.path());
    new_app(&s, "Na cópia", "A");
    let backup = dir.path().join("b.backup");
    s.export_backup(&backup).unwrap();
    new_app(&s, "Depois", "B");
    s.restore_backup(&backup, &RestoreOptions::default()).unwrap();
    assert_eq!(titles(&s), ["Na cópia"]);
    assert_eq!(integrity(&path), ("ok".into(), "wal".into()));
}

/// A PDF being generated while the restore happens must not land in the restored data.
#[test]
fn a_generation_running_during_the_restore_is_not_published() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = file_store(dir.path());
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let backup = dir.path().join("b.backup");
    s.export_backup(&backup).unwrap();
    s.request_generation(&rev.id, None).unwrap();
    let leased = s.acquire_job(chrono::Duration::seconds(60)).unwrap().unwrap();

    s.restore_backup(&backup, &RestoreOptions::default()).unwrap();

    let outcome = pdf_engine::PdfEngine::generate(&FakeEngine::new(FakeBehavior::Legible), &leased.doc);
    assert!(s.publish_job(&leased.job.id, &leased.attempt_token, outcome).is_err());
    assert!(s.application_detail(&app.id).unwrap().generations.is_empty());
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

#[test]
fn the_language_is_read_from_a_database_this_version_cannot_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("apply-nook.db");
    let (s, _) = file_store(dir.path());
    s.set_ui_language(Lang::EnUs).unwrap();
    rusqlite::Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
    assert!(Store::open(&path).is_err());
    assert_eq!(settings::saved_ui_language(&path), Some(Lang::EnUs));
    assert_eq!(settings::saved_ui_language(&dir.path().join("missing.db")), None);
    assert!(!dir.path().join("missing.db").exists());
}
