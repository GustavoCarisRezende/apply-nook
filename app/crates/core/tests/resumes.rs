mod common;

use apply_nook_core::events::InvalidationReason;
use apply_nook_core::profile::*;
use apply_nook_core::resumes::assist::{ComparisonUnavailable, RequirementsView, SuggestionsView};
use apply_nook_core::resumes::*;
use apply_nook_core::*;
use apply_nook_pdf_model::SectionKind;
use common::*;

#[test]
fn draft_needs_experience_or_project() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let err = s
        .create_resume_version(&app.id, DraftInput { content: DraftContent::empty_default(), ..Default::default() }, &UI)
        .unwrap_err();
    assert_eq!(err.code(), Some(Code::DraftNeedsExperienceOrProject));
    let rev = draft(&s, &app.id, &ids);
    assert_eq!(rev.number, 1);
    assert_eq!(rev.state(), RevisionState::Draft);
    assert!(!rev.is_current());
    // Source revisions are recorded by the core.
    assert!(rev.content.items().all(|i| i.source_revision >= 1));
}

#[test]
fn approval_freezes_and_editing_withdraws_it() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = draft(&s, &app.id, &ids);
    let out = s.approve_revision(&rev.id, Some(rev.version), &UI).unwrap();
    assert!(out.revision.is_current());
    let (rid, v) = parse_revision_reference(&out.reference).unwrap();
    assert_eq!((rid.as_str(), v), (rev.id.as_str(), rev.version));
    assert_eq!(s.revision_reference(&rev.id).unwrap(), out.reference);

    // Same content: approval kept.
    let same = s
        .save_draft(&rev.id, Some(rev.version), DraftInput { content: rev.content.clone(), lang: None, ignored_suggestions: vec![] }, &UI)
        .unwrap();
    assert!(!same.changed && !same.approval_withdrawn);
    assert!(same.revision.is_current());

    // Adjusted text: approval withdrawn, version bumped, frozen copy unchanged.
    let mut c = rev.content.clone();
    c.sections[0].items[0].adjusted_text = Some("Liderei a migração do checkout\nReduzi o TTI".into());
    let edited = s
        .save_draft(&rev.id, Some(rev.version), DraftInput { content: c, lang: None, ignored_suggestions: vec![] }, &UI)
        .unwrap();
    assert!(edited.approval_withdrawn);
    assert_eq!(edited.revision.state(), RevisionState::ApprovalWithdrawn);
    assert_eq!(edited.revision.version, rev.version + 1);
    assert!(!edited.revision.is_current());
    assert_eq!(edited.revision.last_approval.as_ref().unwrap().invalidation_reason, Some(InvalidationReason::DraftEdited));
    let frozen = s.get_approval(&out.approval.id).unwrap();
    match &frozen.snapshot.sections[0].entries[0] {
        SnapshotEntry::Experience { bullets, adjusted, .. } => {
            assert_eq!(bullets.len(), 2);
            assert!(!adjusted);
        }
        other => panic!("{other:?}"),
    }
    // Stale version conflicts.
    let err = s.approve_revision(&rev.id, Some(rev.version), &UI).unwrap_err();
    assert!(matches!(err, CoreError::Conflict { .. }));
    let re = s.approve_revision(&rev.id, None, &UI).unwrap();
    assert!(re.revision.is_current());
}

#[test]
fn description_edit_and_used_profile_item_withdraw_approval_but_unused_does_not() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    // Unused item (Atlas experience) edited: approval kept.
    s.update_experience(
        &ids.atlas,
        ExperienceInput { role: "Dev Web".into(), org: "Atlas Varejo".into(), start: YearMonth::new(2019, 1), end: YearMonth::new(2022, 2), ..Default::default() },
        None,
    )
    .unwrap();
    assert!(s.get_revision(&rev.id).unwrap().is_current());
    // Used item (TypeScript skill) renamed: approval withdrawn.
    s.update_skill(&ids.ts, SkillInput { name: "TypeScript 5".into(), ..Default::default() }, None).unwrap();
    let r = s.get_revision(&rev.id).unwrap();
    assert!(!r.is_current());
    assert_eq!(r.last_approval.unwrap().invalidation_reason, Some(InvalidationReason::ProfileItemChanged));
    assert_eq!(s.stale_sources(&rev.id).unwrap(), vec![SourceRef::new(ProfileItemKind::Skill, &ids.ts)]);

    // Re-approve, then the description changes: withdrawn again, old version kept.
    s.approve_revision(&rev.id, None, &UI).unwrap();
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    let r = s.get_revision(&rev.id).unwrap();
    assert_eq!(r.last_approval.unwrap().invalidation_reason, Some(InvalidationReason::DescriptionEdited));
    s.approve_revision(&rev.id, None, &UI).unwrap();
    s.set_description(&app.id, &format!("{JOB_PT}\nNova linha."), &UI).unwrap();
    assert_eq!(s.list_descriptions(&app.id).unwrap().len(), 2);
    assert!(!s.get_revision(&rev.id).unwrap().is_current());
}

#[test]
fn new_version_starts_from_previous_selection_and_diff_is_reported() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let v1 = approved(&s, &app.id, &ids);
    let proposal = s.prepare_new_version(&app.id).unwrap();
    assert_eq!(proposal.number, 2);
    assert_eq!(proposal.based_on_revision_id.as_deref(), Some(v1.id.as_str()));
    let mut c = proposal.content.clone();
    for sec in &mut c.sections {
        match sec.kind {
            ResumeSection::Experience => sec.items.push(DraftItem::new(ProfileItemKind::Experience, &ids.atlas)),
            ResumeSection::Projects => sec.items.clear(),
            ResumeSection::Skills => {
                sec.items.retain(|i| i.source.id != ids.ts);
                sec.items.push(DraftItem::new(ProfileItemKind::Skill, &ids.a11y));
            }
            _ => {}
        }
    }
    c.sections[0].items[0].adjusted_text = Some("Texto novo".into());
    let v2 = s.create_resume_version(&app.id, DraftInput { content: c, lang: None, ignored_suggestions: vec![] }, &UI).unwrap();
    assert_eq!(v2.number, 2);
    assert!(!s.get_revision(&v1.id).unwrap().is_latest);
    assert!(!s.get_revision(&v1.id).unwrap().is_current(), "a newer version supersedes v1");
    let d = s.revision_diff(&v2.id).unwrap();
    assert_eq!(d.previous_number, Some(1));
    assert_eq!(d.added, vec![SourceRef::new(ProfileItemKind::Experience, &ids.atlas)]);
    assert_eq!(d.removed, vec![SourceRef::new(ProfileItemKind::Project, &ids.lib_project)]);
    assert_eq!(d.adjusted, vec![SourceRef::new(ProfileItemKind::Experience, &ids.vela)]);
    assert_eq!(d.skills_added, vec![ids.a11y.clone()]);
    assert_eq!(d.skills_removed, vec![ids.ts.clone()]);
    // Approving an older version is refused.
    assert_eq!(s.approve_revision(&v1.id, None, &UI).unwrap_err().code(), Some(Code::RevisionNotCurrent));
    // A never-approved latest draft can be discarded.
    s.discard_draft(&v2.id).unwrap();
    assert!(s.get_revision(&v1.id).unwrap().is_current());
    assert_eq!(s.discard_draft(&v1.id).unwrap_err().code(), Some(Code::DraftNotDiscardable));
}

#[test]
fn resume_doc_uses_frozen_copy_and_resume_language() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let rev = approved(&s, &app.id, &ids);
    let doc = s.revision_doc(&rev.id).unwrap();
    assert_eq!(doc.name, "Marina Duarte");
    assert_eq!(doc.contact, vec!["marina@example.com", "+55 11 90000-0000", "São Paulo, SP", "https://github.com/marina"]);
    assert_eq!(doc.sections[0].kind, SectionKind::Experience);
    assert_eq!(doc.sections[0].title, "Experiência");
    assert_eq!(doc.sections[0].entries[0].period.as_deref(), Some("mar 2022 – atual"));
    let skills = doc.sections.iter().find(|x| x.kind == SectionKind::Skills).unwrap();
    assert_eq!(skills.entries.len(), 1);
    assert_eq!(skills.entries[0].tags, vec!["React", "TypeScript"]);
    // Editing the profile does not change the approved copy (history download).
    s.update_identity(IdentityInput { display_name: "Marina D.".into(), ..Default::default() }, None).unwrap();
    assert_eq!(s.revision_doc(&rev.id).is_err(), true, "approval withdrawn and never generated");
    let preview = s.preview_doc(&rev.content, Lang::EnUs).unwrap();
    assert_eq!(preview.name, "Marina D.");
    assert_eq!(preview.sections[0].title, "Experience");
    assert_eq!(preview.sections[0].entries[0].period.as_deref(), Some("Mar 2022 – Present"));
}

#[test]
fn requirements_and_pilot_suggestions_follow_the_selection() {
    let (s, _) = store();
    let ids = seed_profile(&s);
    let app = new_app(&s, "Dev", "Rota");
    let mut c = DraftContent::empty_default();
    // Without a description the comparison is unavailable.
    assert_eq!(
        s.requirements_view(&app.id, &c, Lang::PtBr).unwrap(),
        RequirementsView::Unavailable(ComparisonUnavailable::NoDescription)
    );
    s.set_description(&app.id, JOB_PT, &UI).unwrap();
    assert_eq!(
        s.requirements_view(&app.id, &c, Lang::EnUs).unwrap(),
        RequirementsView::Unavailable(ComparisonUnavailable::LanguageMismatch { job: Lang::PtBr, resume: Lang::EnUs })
    );
    let RequirementsView::Available { requirements, job_skill_ids, in_selection, .. } =
        s.requirements_view(&app.id, &c, Lang::PtBr).unwrap()
    else {
        panic!("available")
    };
    assert!(!requirements.is_empty());
    assert_eq!(in_selection, 0);
    assert!(job_skill_ids.contains(&ids.react));
    let react_req = requirements.iter().find(|r| r.skills.iter().any(|x| x == "React")).unwrap();
    assert!(react_req.out_of_selection.contains(&"React".to_string()));
    assert!(react_req.include.contains(&SourceRef::new(ProfileItemKind::Skill, &ids.react)));

    // Pilot: the library project is linked to React, Acessibilidade and Jest (≥ 2 job skills).
    let SuggestionsView::Available { items, pending, .. } = s.pilot_suggestions(&app.id, &c, Lang::PtBr, &[]).unwrap() else {
        panic!("available")
    };
    let lib = items
        .iter()
        .find(|i| i.source == SourceRef::new(ProfileItemKind::Project, &ids.lib_project))
        .expect("library suggested");
    assert!(lib.matched.len() >= 2);
    assert!(pending > 0);
    let ignored = [SourceRef::new(ProfileItemKind::Project, &ids.lib_project)];
    let SuggestionsView::Available { items, .. } = s.pilot_suggestions(&app.id, &c, Lang::PtBr, &ignored).unwrap() else {
        panic!()
    };
    assert!(items.iter().any(|i| i.ignored));

    // Selecting Vela moves React into the selection.
    c.sections[0].items.push(DraftItem::new(ProfileItemKind::Experience, &ids.vela));
    let RequirementsView::Available { requirements, .. } = s.requirements_view(&app.id, &c, Lang::PtBr).unwrap() else {
        panic!()
    };
    let react_req = requirements.iter().find(|r| r.skills.iter().any(|x| x == "React")).unwrap();
    assert!(react_req.in_selection.contains(&"React".to_string()));
    assert!(react_req.evidence_in.iter().any(|e| e.label == "Vela Pagamentos"));
}
