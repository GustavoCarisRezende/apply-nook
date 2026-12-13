mod common;

use apply_nook_core::actions::*;
use apply_nook_core::dashboard::{ListQuery, StatusTab};
use apply_nook_core::events::EventData;
use apply_nook_core::steps::*;
use apply_nook_core::*;
use chrono::{Duration, NaiveTime};
use common::*;

fn five_steps(s: &Store, app: &str) -> Vec<Step> {
    for t in ["Triagem", "RH", "Teste", "Entrevista técnica", "Proposta"] {
        s.add_step(
            app,
            NewStep {
                title: t.into(),
                ..Default::default()
            },
            &UI,
        )
        .unwrap();
    }
    s.list_steps(app).unwrap()
}

#[test]
fn steps_complete_strictly_in_order() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    let st = five_steps(&s, &app.id);
    assert_eq!(
        s.complete_step(&st[1].id, &UI).unwrap_err().code(),
        Some(Code::StepNotCurrent)
    );
    s.complete_step(&st[0].id, &UI).unwrap();
    s.complete_step(&st[1].id, &UI).unwrap();
    s.complete_step(&st[2].id, &UI).unwrap();
    assert_eq!(s.step_progress(&app.id).unwrap(), StepProgress { done: 3, total: 5 });
    assert_eq!(
        s.uncomplete_step(&st[1].id, &UI).unwrap_err().code(),
        Some(Code::StepNotLastDone)
    );
    let undone = s.uncomplete_step(&st[2].id, &UI).unwrap();
    assert!(!undone.done && undone.done_on.is_none());
    let done = s.complete_step(&st[2].id, &UI).unwrap();
    assert_eq!(done.done_on, Some(date(2026, 12, 5)));
    let events = s.list_events(&app.id).unwrap();
    assert!(events.iter().any(|e| matches!(e.data, EventData::StepUncompleted { .. })));
    s.set_step_comment(&st[2].id, Some("Foi bem".into())).unwrap();
    assert_eq!(s.list_steps(&app.id).unwrap()[2].comment.as_deref(), Some("Foi bem"));
}

#[test]
fn manage_steps_enforces_order_rules() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    let st = five_steps(&s, &app.id);
    s.complete_step(&st[0].id, &UI).unwrap();
    let st = s.list_steps(&app.id).unwrap();
    let edits = |v: &[Step]| v.iter().map(StepEdit::from).collect::<Vec<_>>();

    // Removing a done step is refused.
    let mut e = edits(&st);
    e.remove(0);
    assert_eq!(s.save_steps(&app.id, e, &UI).unwrap_err().code(), Some(Code::StepDoneCannotBeRemoved));

    // Moving a pending step before a done one is refused.
    let mut e = edits(&st);
    e.swap(0, 1);
    assert_eq!(s.save_steps(&app.id, e, &UI).unwrap_err().code(), Some(Code::StepInvalidOrder));

    // Marking a non-current step is refused.
    let mut e = edits(&st);
    e[2].done = true;
    assert_eq!(s.save_steps(&app.id, e, &UI).unwrap_err().code(), Some(Code::StepNotCurrent));

    // Valid: reorder pending, rename, remove pending, add untitled, mark current.
    let mut e = edits(&st);
    e.swap(2, 3);
    e[1].done = true;
    e[1].title = "Entrevista com RH".into();
    e.remove(4);
    e.push(StepEdit {
        title: "  ".into(),
        ..Default::default()
    });
    let saved = s.save_steps(&app.id, e, &UI).unwrap();
    assert_eq!(saved.len(), 5);
    assert_eq!(saved[1].title, "Entrevista com RH");
    assert!(saved[1].done);
    assert_eq!(saved[2].title, "Entrevista técnica");
    assert_eq!(saved[4].title, "");
    assert_eq!(saved[4].display_title(), UNTITLED_STEP_TITLE);
    let events = s.list_events(&app.id).unwrap();
    let edited = events
        .iter()
        .find_map(|e| match &e.data {
            EventData::StepsEdited { added, removed, reordered, .. } => Some((added.len(), removed.clone(), *reordered)),
            _ => None,
        })
        .unwrap();
    assert_eq!(edited, (1, vec!["Proposta".to_string()], true));
    assert!(events.iter().any(|e| matches!(e.data, EventData::StepCompleted { .. })));
}

#[test]
fn completing_linked_step_completes_action_and_next_step_becomes_next_action() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    let today = date(2026, 12, 5);
    let a = s
        .add_step(&app.id, NewStep { title: "Entrevista técnica".into(), planned_date: Some(today), planned_time: NaiveTime::from_hms_opt(15, 0, 0), ..Default::default() }, &UI)
        .unwrap();
    let b = s
        .add_step(&app.id, NewStep { title: "Proposta".into(), planned_date: Some(today + Duration::days(3)), ..Default::default() }, &UI)
        .unwrap();
    s.add_action(
        &app.id,
        ActionInput {
            description: "Entrevista técnica às 15h".into(),
            due_date: Some(today),
            due_time: NaiveTime::from_hms_opt(15, 0, 0),
            step_id: Some(a.id.clone()),
        },
        &UI,
    )
    .unwrap();
    let next = s.next_action(&app.id).unwrap().unwrap();
    assert!(matches!(next.source, NextActionSource::Action { .. }));
    assert_eq!(next.due_kind(today), DueKind::Today);
    let done = s.complete_next_action(&app.id, &UI).unwrap();
    assert!(matches!(done, CompletedNext::Step { .. }));
    assert!(s.list_actions(&app.id).unwrap().iter().all(|a| a.done));
    let next = s.next_action(&app.id).unwrap().unwrap();
    assert_eq!(next.source, NextActionSource::Step { step_id: b.id.clone() });
    assert_eq!(next.due_kind(today), DueKind::Upcoming);
}

#[test]
fn next_action_is_earliest_pending_undated_last() {
    let (s, _) = store();
    let app = new_app(&s, "Dev", "Rota");
    let d = date(2026, 12, 5);
    for (desc, due) in [("sem data", None), ("depois", Some(d + Duration::days(2))), ("antes", Some(d - Duration::days(1)))] {
        s.add_action(&app.id, ActionInput { description: desc.into(), due_date: due, ..Default::default() }, &UI)
            .unwrap();
    }
    assert_eq!(s.next_action(&app.id).unwrap().unwrap().description, "antes");
}

#[test]
fn focus_filters_have_exact_boundaries_and_match_home_cards() {
    let (s, _) = store();
    let today = date(2026, 12, 5);
    let mk = |title: &str, due: Option<chrono::NaiveDate>| {
        let a = new_app(&s, title, "Empresa");
        if due.is_some() || title == "undated" {
            s.add_action(&a.id, ActionInput { description: format!("ação {title}"), due_date: due, ..Default::default() }, &UI)
                .unwrap();
        }
        a
    };
    mk("overdue", Some(today - Duration::days(1)));
    mk("today", Some(today));
    mk("tomorrow", Some(today + Duration::days(1)));
    mk("plus7", Some(today + Duration::days(7)));
    mk("plus8", Some(today + Duration::days(8)));
    mk("undated", None);
    let closed = mk("closed-overdue", Some(today - Duration::days(3)));
    s.change_status(&closed.id, None, ApplicationStatus::Closed, Some(CloseReason::Rejected), None, &UI).unwrap();
    let archived = mk("archived-today", Some(today));
    s.archive_application(&archived.id, &UI).unwrap();

    let home = s.home_summary().unwrap();
    assert_eq!((home.focus.overdue, home.focus.today, home.focus.next7, home.focus.to_document), (1, 1, 2, 0));
    let list = s.list_applications(&ListQuery::default()).unwrap();
    assert_eq!(list.focus_counts, home.focus);
    for focus in Focus::CARDS {
        let rows = s
            .list_applications(&ListQuery { focus, ..Default::default() })
            .unwrap()
            .rows;
        assert_eq!(rows.len(), home.focus.get(focus), "{focus:?}");
    }
    // Closed tab + overdue focus: closed applications never count.
    let rows = s
        .list_applications(&ListQuery { status: StatusTab::Closed, focus: Focus::Overdue, search: String::new() })
        .unwrap()
        .rows;
    assert!(rows.is_empty());
    // Sorted by next action: overdue, today, tomorrow, +7, +8, then undated rows.
    let titles: Vec<String> = list.rows.iter().map(|r| r.title.clone()).collect();
    assert_eq!(&titles[..5], ["overdue", "today", "tomorrow", "plus7", "plus8"]);
    assert_eq!(list.rows[0].next_action_due, DueKind::Overdue);
}

#[test]
fn home_pie_and_weekly_activity() {
    let (s, clock) = store();
    // Two weeks ago: one application created.
    clock.advance(Duration::days(-14));
    let old = new_app(&s, "Antiga", "X");
    clock.advance(Duration::days(14));
    let a = new_app(&s, "Nova", "Y");
    let st = s.add_step(&a.id, NewStep { title: "Triagem".into(), ..Default::default() }, &UI).unwrap();
    s.complete_step(&st.id, &UI).unwrap();
    s.change_status(&old.id, None, ApplicationStatus::InProcess, None, None, &UI).unwrap();
    let home = s.home_summary().unwrap();
    assert_eq!(home.total_active, 2);
    assert!(home.status_counts.contains(&(ApplicationStatus::InProcess, 1)));
    assert!(home.status_counts.contains(&(ApplicationStatus::Saved, 1)));
    assert_eq!(home.activity.len(), 8);
    let current = home.activity.last().unwrap();
    assert_eq!(current.week_start, date(2026, 11, 30));
    assert_eq!(current.applications_created, 1);
    assert_eq!(current.steps_and_feedback, 1);
    assert_eq!(home.activity[5].applications_created, 1);
    assert_eq!(home.weeks_with_activity, 2);
}
