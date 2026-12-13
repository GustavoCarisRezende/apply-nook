mod common;

use apply_nook_core::*;
use chrono::Duration;
use common::*;
use std::sync::Arc;

#[test]
fn two_processes_share_the_queue_and_acquisition_is_exclusive() {
    let dir = tempfile::tempdir().unwrap();
    let (desktop, clock) = file_store(dir.path());
    let ids = seed_profile(&desktop);
    let app = new_app(&desktop, "Dev", "Rota");
    let rev = approved(&desktop, &app.id, &ids);
    for _ in 0..5 {
        desktop.request_generation(&rev.id, None).unwrap();
    }
    let service = Arc::new(
        Store::open_no_migrate_with_clock(dir.path().join("apply-nook.db"), clock.clone()).unwrap(),
    );
    let desktop = Arc::new(desktop);
    let handles: Vec<_> = [service.clone(), desktop.clone(), service, desktop.clone()]
        .into_iter()
        .map(|s| {
            std::thread::spawn(move || {
                let mut got = Vec::new();
                while let Some(j) = s.acquire_job(Duration::seconds(60)).unwrap() {
                    got.push(j.job.id);
                }
                got
            })
        })
        .collect();
    let mut all: Vec<String> = handles.into_iter().flat_map(|h| h.join().unwrap()).collect();
    assert_eq!(all.len(), 5);
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 5, "no job acquired twice");
    assert!(desktop.list_jobs(10).unwrap().iter().all(|j| j.state == generation::JobState::Running));
}
