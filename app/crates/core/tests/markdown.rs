//! Formatting rules: "- " is what makes a list item, and a change of formatting only
//! keeps the approvals.

mod common;

use apply_nook_core::*;
use common::*;

/// The sample posting with headings, bold and a blank line, same words and same lines.
fn formatted_job() -> String {
    JOB_PT
        .replace("Requisitos:", "**Requisitos:**")
        .replace("Diferenciais:", "\n## Diferenciais:")
        .replace("React e TypeScript", "**React** e *TypeScript*")
}

#[test]
fn formatting_the_description_keeps_the_approval() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    let gaps = s.revision_gaps(&rev.id).unwrap();

    let d = s.set_description(&app.id, &formatted_job(), &UI).unwrap();
    assert_eq!(d.number, 1, "the version is rewritten, not added");
    assert!(d.text.contains("## Diferenciais"));
    assert!(s.get_revision(&rev.id).unwrap().is_current());
    assert_eq!(s.revision_gaps(&rev.id).unwrap(), gaps, "markup changes nothing that is compared");
}

#[test]
fn joining_lines_is_not_a_reformat() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let rev = approved(&s, &app.id, &ids);
    let d = s.set_description(&app.id, &JOB_PT.replace('\n', " "), &UI).unwrap();
    assert_eq!(d.number, 2);
    assert!(!s.get_revision(&rev.id).unwrap().is_current());
}

#[test]
fn only_lines_with_a_dash_are_list_items_in_the_resume() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    s.update_experience(
        &ids.vela,
        profile::ExperienceInput {
            role: "Desenvolvedora Front-end".into(),
            org: "Vela Pagamentos".into(),
            start: YearMonth::new(2022, 3),
            current: true,
            bullets: vec!["Time de **pagamentos**".into(), "- Liderei a *migração*".into()],
            skill_ids: vec![ids.react.clone()],
            ..Default::default()
        },
        None,
    )
    .unwrap();
    let rev = approved(&s, &app.id, &ids);
    let doc = s.revision_doc(&rev.id).unwrap();
    let entry = doc.sections.iter().flat_map(|x| &x.entries).find(|e| e.title.starts_with("Desenvolvedora")).unwrap();
    assert_eq!(entry.bullets, vec!["Time de pagamentos", "Liderei a migração"]);
    assert_eq!(entry.unmarked, vec![0]);
}

#[test]
fn a_skill_only_in_the_skills_list_is_partial() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    // The experience text names React; TypeScript is linked and listed, never described.
    let rev = approved(&s, &app.id, &ids);
    let gaps = s.revision_gaps(&rev.id).unwrap();
    let gap = gaps.iter().find(|g| g.requirement.excerpt.contains("TypeScript")).expect("listed only");
    assert_eq!(gap.status, ats::SelectionStatus::Partial);
    assert_eq!(gap.listed_only, vec!["TypeScript"]);
    assert!(gap.missing.is_empty());
}
