mod common;

use apply_nook_core::profile::*;
use apply_nook_core::*;
use common::*;

#[test]
fn skill_names_and_aliases_are_unique_case_insensitively() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let err = s
        .add_skill(SkillInput { name: "reactjs".into(), ..Default::default() })
        .unwrap_err();
    match err {
        CoreError::NameTaken { existing_name, existing_id, .. } => {
            assert_eq!(existing_name, "React");
            assert_eq!(existing_id, ids.react);
        }
        other => panic!("{other:?}"),
    }
    let err = s
        .add_skill(SkillInput { name: "Vue".into(), aliases: vec!["TYPESCRIPT".into()], ..Default::default() })
        .unwrap_err();
    assert_eq!(err.code(), Some(Code::SkillNameTaken));
    // Editing a skill may keep its own names.
    s.update_skill(
        &ids.react,
        SkillInput { name: "React".into(), aliases: vec!["react.js".into(), "React JS".into()], experience_ids: vec![ids.vela.clone()], project_ids: vec![] },
        None,
    )
    .unwrap();
    assert_eq!(s.find_skill_by_name("react js").unwrap().unwrap().id, ids.react);
    // The alias given up is free again.
    s.add_skill(SkillInput { name: "ReactJS".into(), ..Default::default() }).unwrap();
    s.add_skill(SkillInput { name: "Next.js".into(), ..Default::default() }).unwrap();
}

#[test]
fn evidence_links_work_in_both_directions() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let p = s.get_profile().unwrap();
    let react = p.skill(&ids.react).unwrap();
    assert!(react.experience_ids.contains(&ids.vela));
    assert!(react.project_ids.contains(&ids.lib_project));
    assert_eq!(react.evidence_count(), 2);
    // Linking from the skill side shows on the experience.
    s.link_skill_evidence(&ids.jest, &SourceRef::new(ProfileItemKind::Experience, &ids.atlas)).unwrap();
    let p = s.get_profile().unwrap();
    assert!(p.experience(&ids.atlas).unwrap().skill_ids.contains(&ids.jest));
    // Deleting a skill removes its links.
    s.delete_profile_item(&SourceRef::new(ProfileItemKind::Skill, &ids.jest)).unwrap();
    let p = s.get_profile().unwrap();
    assert!(p.project(&ids.lib_project).unwrap().skill_ids.iter().all(|x| x != &ids.jest));
    assert!(s
        .delete_profile_item(&SourceRef::new(ProfileItemKind::Identity, IDENTITY_ID))
        .is_err());
}

#[test]
fn revision_bumps_only_when_content_changes() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let exp = s.get_profile().unwrap().experience(&ids.vela).unwrap().clone();
    let input = ExperienceInput {
        role: exp.role.clone(),
        org: exp.org.clone(),
        location: exp.location.clone(),
        start: Some(exp.start),
        end: exp.end,
        current: exp.current,
        bullets: exp.bullets.clone(),
        skill_ids: exp.skill_ids.clone(),
    };
    let same = s.update_experience(&ids.vela, input.clone(), Some(exp.revision)).unwrap();
    assert_eq!(same.revision, exp.revision);
    let changed = s
        .update_experience(&ids.vela, ExperienceInput { role: "Desenvolvedora Front-end Pleno".into(), ..input.clone() }, Some(exp.revision))
        .unwrap();
    assert_eq!(changed.revision, exp.revision + 1);
    let err = s.update_experience(&ids.vela, input, Some(exp.revision)).unwrap_err();
    assert!(matches!(err, CoreError::Conflict { .. }));
}

#[test]
fn experience_validation_and_duration() {
    let (s, _) = store();
    let err = s
        .add_experience(ExperienceInput { role: "Dev".into(), org: "X".into(), ..Default::default() })
        .unwrap_err();
    assert_eq!(err.code(), Some(Code::RequiredField));
    let ids = seed_profile(&s);
    let p = s.get_profile().unwrap();
    // Current experiences first.
    assert_eq!(p.experiences[0].id, ids.vela);
    let d = experience_duration(p.experience(&ids.vela).unwrap(), date(2026, 12, 5));
    assert_eq!((d.years, d.months), (4, 10)); // mar 2022 – dez 2026 inclusive = 58 months
    let d = experience_duration(p.experience(&ids.atlas).unwrap(), date(2026, 12, 5));
    assert_eq!((d.years, d.months), (3, 2));
}

#[test]
fn identity_requires_display_name() {
    let (s, _) = store();
    let err = s.update_identity(IdentityInput::default(), None).unwrap_err();
    assert_eq!(err.code(), Some(Code::RequiredField));
    seed_profile(&s);
    assert_eq!(s.get_profile().unwrap().identity.display_name, "Marina Duarte");
}

fn course(level: Option<EducationLevel>, other: Option<&str>) -> EducationInput {
    EducationInput {
        course: "Enfermagem".into(),
        institution: "Senac".into(),
        level,
        level_other: other.map(Into::into),
        ..Default::default()
    }
}

#[test]
fn education_type_is_optional_and_other_needs_a_text() {
    let (s, _) = store();
    assert_eq!(s.add_education(course(None, None)).unwrap().level, None);
    // The free text only belongs to "Outro".
    let e = s.add_education(course(Some(EducationLevel::Technical), Some("ignorado"))).unwrap();
    assert_eq!((e.level, e.level_other.clone()), (Some(EducationLevel::Technical), None));
    assert_eq!(education_level_text(e.level, None, Lang::PtBr).unwrap(), "Ensino técnico");

    let err = s.update_education(&e.id, course(Some(EducationLevel::Other), Some("  ")), None).unwrap_err();
    assert!(matches!(err, CoreError::Validation { field: Some("level_other"), .. }), "{err:?}");
    let e2 = s.update_education(&e.id, course(Some(EducationLevel::Other), Some("Residência")), None).unwrap();
    assert!(e2.revision > e.revision);
    assert_eq!(education_level_text(e2.level, e2.level_other.as_deref(), Lang::EnUs).unwrap(), "Residência");
}

#[test]
fn databases_from_before_the_education_type_are_upgraded() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../src/db/migrations/0001_initial.sql")).unwrap();
    old.execute_batch(
        "INSERT INTO education (id, course, institution, position, created_at, updated_at)
         VALUES ('e1', 'Letras', 'UFPR', 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
         PRAGMA user_version = 1;",
    )
    .unwrap();
    drop(old);
    let p = Store::open(&path).unwrap().get_profile().unwrap();
    assert_eq!((p.education[0].course.as_str(), p.education[0].level), ("Letras", None));
}

#[test]
fn pasted_lists_become_skill_names() {
    let names = |t: &str| parse_skill_list(t);
    assert_eq!(names("React, TypeScript; Node.js\n- CI/CD\n• C++\n1. .NET\n2) C#"), ["React", "TypeScript", "Node.js", "CI/CD", "C++", ".NET", "C#"]);
    assert_eq!(names("3D, 5S, react, REACT,, \n\n"), ["3D", "5S", "react"]);
    assert_eq!(names("AWS (EC2, S3), Comunicação."), ["AWS (EC2, S3)", "Comunicação"]);
    assert!(names(" \n, ;").is_empty());
}

#[test]
fn skills_are_added_in_bulk_and_existing_names_are_kept() {
    let (s, _) = store();
    s.add_skill(SkillInput { name: "React".into(), aliases: vec!["ReactJS".into()], ..Default::default() }).unwrap();
    let out = s.add_skills(&parse_skill_list("Vue, reactjs, REACT, Go")).unwrap();
    assert_eq!(out.added.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Vue", "Go"]);
    assert_eq!(out.existing, ["reactjs", "REACT"]);
    assert_eq!(s.get_profile().unwrap().skills.len(), 3);
}

#[test]
fn changing_only_other_names_keeps_the_skill_revision() {
    let (s, _) = store();
    let k = s.add_skill(SkillInput { name: "React".into(), ..Default::default() }).unwrap();
    let input = |name: &str| SkillInput { name: name.into(), aliases: vec!["ReactJS".into()], ..Default::default() };
    assert_eq!(s.update_skill(&k.id, input("React"), None).unwrap().revision, k.revision);
    assert!(s.update_skill(&k.id, input("React.js"), None).unwrap().revision > k.revision);
}
