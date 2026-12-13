#![allow(dead_code)]

use apply_nook_core::applications::{Application, NewApplication};
use apply_nook_core::profile::*;
use apply_nook_core::resumes::{DraftContent, DraftInput, DraftItem, Revision};
use apply_nook_core::*;
use chrono::NaiveDate;
use std::sync::Arc;

pub const UI: Origin = Origin::Ui;

pub fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// In-memory store with a clock at 2026-12-05 10:00 (UTC-3), a Saturday.
pub fn store() -> (Store, Arc<FixedClock>) {
    let clock = Arc::new(FixedClock::at_local(date(2026, 12, 5), 10, 0));
    (Store::open_in_memory_with_clock(clock.clone()).unwrap(), clock)
}

pub fn file_store(dir: &std::path::Path) -> (Store, Arc<FixedClock>) {
    let clock = Arc::new(FixedClock::at_local(date(2026, 12, 5), 10, 0));
    (
        Store::open_with_clock(dir.join("apply-nook.db"), clock.clone()).unwrap(),
        clock,
    )
}

pub fn new_app(store: &Store, title: &str, company: &str) -> Application {
    store
        .create_application(
            NewApplication {
                title: title.into(),
                company: company.into(),
                ..Default::default()
            },
            &UI,
        )
        .unwrap()
}

pub const JOB_PT: &str = "Procuramos uma pessoa desenvolvedora front-end sênior para o time de pagamentos.\n\
Requisitos:\n- Experiência com React e TypeScript\n- Conhecimento de acessibilidade\n\
Diferenciais:\n- Testes automatizados com Jest\n- Experiência com GraphQL\n\
Você vai trabalhar com o time de produto para construir interfaces acessíveis e rápidas.";

pub struct Ids {
    pub vela: String,
    pub atlas: String,
    pub lib_project: String,
    pub react: String,
    pub ts: String,
    pub a11y: String,
    pub jest: String,
    pub github: String,
    pub english: String,
}

pub fn seed_profile(store: &Store) -> Ids {
    store
        .update_identity(
            IdentityInput {
                display_name: "Marina Duarte".into(),
                headline: Some("Desenvolvedora Front-end".into()),
                email: Some("marina@example.com".into()),
                phone: Some("+55 11 90000-0000".into()),
                location: Some("São Paulo, SP".into()),
            },
            None,
        )
        .unwrap();
    let react = store
        .add_skill(SkillInput {
            name: "React".into(),
            aliases: vec!["React.js".into(), "ReactJS".into()],
            ..Default::default()
        })
        .unwrap();
    let ts = store
        .add_skill(SkillInput {
            name: "TypeScript".into(),
            ..Default::default()
        })
        .unwrap();
    let a11y = store
        .add_skill(SkillInput {
            name: "Acessibilidade".into(),
            aliases: vec!["a11y".into()],
            ..Default::default()
        })
        .unwrap();
    let jest = store
        .add_skill(SkillInput {
            name: "Jest".into(),
            ..Default::default()
        })
        .unwrap();
    let vela = store
        .add_experience(ExperienceInput {
            role: "Desenvolvedora Front-end".into(),
            org: "Vela Pagamentos".into(),
            location: Some("São Paulo · Híbrido".into()),
            start: YearMonth::new(2022, 3),
            current: true,
            bullets: vec!["- Liderei a migração do checkout para React".into(), "- Reduzi o tempo de carregamento em 40%".into()],
            skill_ids: vec![react.id.clone(), ts.id.clone(), a11y.id.clone()],
            ..Default::default()
        })
        .unwrap();
    let atlas = store
        .add_experience(ExperienceInput {
            role: "Desenvolvedora Web".into(),
            org: "Atlas Varejo".into(),
            start: YearMonth::new(2019, 1),
            end: YearMonth::new(2022, 2),
            bullets: vec!["- Mantive o site de e-commerce".into()],
            skill_ids: vec![],
            ..Default::default()
        })
        .unwrap();
    let lib = store
        .add_project(ProjectInput {
            name: "Biblioteca de componentes acessíveis".into(),
            context: Some("Open source".into()),
            period: Some("2024".into()),
            description: Some("Componentes React com foco em acessibilidade.".into()),
            skill_ids: vec![react.id.clone(), a11y.id.clone(), jest.id.clone()],
            ..Default::default()
        })
        .unwrap();
    let github = store
        .add_link(LinkInput {
            link_type: LinkType::CodeRepository,
            title: "GitHub".into(),
            url: "https://github.com/marina".into(),
            note: None,
        })
        .unwrap();
    let english = store
        .add_language(LanguageInput {
            name: "Inglês".into(),
            level: Some(LanguageLevel::Advanced),
        })
        .unwrap();
    Ids {
        vela: vela.id,
        atlas: atlas.id,
        lib_project: lib.id,
        react: react.id,
        ts: ts.id,
        a11y: a11y.id,
        jest: jest.id,
        github: github.id,
        english: english.id,
    }
}

/// Content: Vela experience + library project + React/TypeScript skills + GitHub.
pub fn content(ids: &Ids) -> DraftContent {
    let mut c = DraftContent::empty_default();
    c.contact.link_ids = vec![ids.github.clone()];
    for s in &mut c.sections {
        match s.kind {
            resumes::ResumeSection::Experience => s.items.push(DraftItem::new(ProfileItemKind::Experience, &ids.vela)),
            resumes::ResumeSection::Projects => s.items.push(DraftItem::new(ProfileItemKind::Project, &ids.lib_project)),
            resumes::ResumeSection::Skills => {
                s.items.push(DraftItem::new(ProfileItemKind::Skill, &ids.react));
                s.items.push(DraftItem::new(ProfileItemKind::Skill, &ids.ts));
            }
            resumes::ResumeSection::Languages => s.items.push(DraftItem::new(ProfileItemKind::Language, &ids.english)),
            _ => {}
        }
    }
    c
}

pub fn draft(store: &Store, app_id: &str, ids: &Ids) -> Revision {
    store
        .create_resume_version(
            app_id,
            DraftInput {
                content: content(ids),
                lang: Some(Lang::PtBr),
                ignored_suggestions: vec![],
            },
            &UI,
        )
        .unwrap()
}

pub fn approved(store: &Store, app_id: &str, ids: &Ids) -> Revision {
    let rev = draft(store, app_id, ids);
    store.approve_revision(&rev.id, Some(rev.version), &UI).unwrap().revision
}
