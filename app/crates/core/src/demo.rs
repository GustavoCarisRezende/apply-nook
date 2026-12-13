//! Realistic pt-BR demo data for the desktop `--demo` flag and screenshots.
//!
//! A fictional front-end developer ("Marina Duarte") with a complete profile, ~15
//! applications across every status, steps, next actions (overdue, today, next 7
//! days), resume versions, generations (via the [`FakeEngine`]: metadata only, no
//! real PDF), submissions to document, MCP connections and one pending notification
//! of each kind. Timestamps are back-dated so the activity chart spans 8 weeks.

use crate::actions::ActionInput;
use crate::applications::{NewApplication, NewFeedback};
use crate::clock::Clock;
use crate::db::Store;
use crate::error::Result;
use crate::mcp::{ClientKind, IntakeReply, ProposedAction, Scope};
use crate::model::{ApplicationStatus, CloseReason, Lang, Origin, WorkMode, YearMonth};
use crate::pdf_engine::{FakeBehavior, FakeEngine};
use crate::profile::*;
use crate::resumes::{DraftContent, DraftInput, DraftItem, ResumeSection};
use crate::steps::{NewStep, StepEdit};
use crate::submissions::{DocumentRef, SubmissionDetails};
use crate::util::ts;
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What [`seed_demo`] created.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoSummary {
    /// False when the database already had applications (nothing was added).
    pub seeded: bool,
    pub applications: usize,
    /// Id of "Desenvolvedora Front-end Sênior · Rota Fintech" (detail screenshots).
    pub rota_application_id: Option<String>,
    pub pending_notifications: usize,
}

const ROTA_JOB: &str = "A Rota Fintech procura uma pessoa desenvolvedora front-end sênior para o time de pagamentos.\n\
\n\
**Requisitos:**\n\
- Experiência com React e TypeScript\n\
- Conhecimento de acessibilidade (WCAG)\n\
- Experiência com design systems\n\
\n\
**Diferenciais:**\n\
- Testes automatizados com Jest ou Testing Library\n\
- Experiência com GraphQL\n\
- Experiência com produtos financeiros\n\
\n\
Você vai trabalhar com produto e design para construir interfaces rápidas, acessíveis e confiáveis.";

const LUMI_JOB: &str = "Buscamos engenheira ou engenheiro de software front-end para a plataforma de telessaúde da Lumi.\n\
Requisitos: React, TypeScript e testes automatizados.\n\
Desejável: experiência com acessibilidade e Node.js.\n\
Trabalho remoto com encontros trimestrais em São Paulo.";

const NORTHWIND_JOB: &str = "Northwind Labs is hiring a Front-end Engineer to build our analytics dashboards.\n\
Requirements:\n- Strong experience with React and TypeScript\n- Experience with GraphQL APIs\n\
Nice to have:\n- Accessibility best practices\n- Design systems experience\n\
You will work closely with designers and backend engineers in a remote-first team.";

const QUINTAL_JOB: &str = "A Quintal Tech procura desenvolvedora ou desenvolvedor front-end pleno.\n\
Requisitos: experiência com Vue.js e JavaScript, CSS e testes automatizados.\n\
Diferencial: conhecimento de acessibilidade.\n\
Você vai evoluir o marketplace de hortas urbanas junto com o time de produto.";

struct Profile {
    skills: HashMap<&'static str, String>,
    vela: String,
    ondas: String,
    pixel: String,
    lib: String,
    finance: String,
    ufpe: String,
    links: Vec<String>,
    english: String,
    portuguese: String,
}

fn skill(store: &Store, name: &str, aliases: &[&str]) -> Result<String> {
    Ok(store
        .add_skill(SkillInput {
            name: name.into(),
            aliases: aliases.iter().map(|a| (*a).to_owned()).collect(),
            ..Default::default()
        })?
        .id)
}

fn seed_profile(store: &Store) -> Result<Profile> {
    store.update_identity(
        IdentityInput {
            display_name: "Marina Duarte".into(),
            headline: Some("Desenvolvedora Front-end".into()),
            email: Some("marina.duarte@example.com".into()),
            phone: Some("+55 11 98765-4321".into()),
            location: Some("São Paulo, SP".into()),
        },
        None,
    )?;
    let mut skills = HashMap::new();
    for (name, aliases) in [
        ("React", &["React.js", "ReactJS"][..]),
        ("TypeScript", &["TS"][..]),
        ("JavaScript", &["JS"][..]),
        ("Acessibilidade", &["a11y", "WCAG"][..]),
        ("Design systems", &["Design system"][..]),
        ("Testes automatizados", &["Jest", "Testing Library"][..]),
        ("Vue.js", &["Vue"][..]),
        ("GraphQL", &[][..]),
        ("CSS", &["CSS3", "Sass"][..]),
        ("Node.js", &["Node"][..]),
        ("Figma", &[][..]),
    ] {
        skills.insert(name, skill(store, name, aliases)?);
    }
    let ids = |names: &[&str]| names.iter().map(|n| skills[n].clone()).collect::<Vec<_>>();
    let vela = store
        .add_experience(ExperienceInput {
            role: "Desenvolvedora Front-end Pleno".into(),
            org: "Vela Pagamentos".into(),
            location: Some("São Paulo · Híbrido".into()),
            start: YearMonth::new(2022, 3),
            current: true,
            bullets: vec![
                "- Liderei a migração do checkout para **React** e **TypeScript**, usada por 2 milhões de clientes".into(),
                "- Criei o design system da empresa com 40 componentes acessíveis (WCAG 2.1 AA)".into(),
                "- Reduzi o tempo de carregamento do painel em 38% com divisão de código".into(),
            ],
            skill_ids: ids(&["React", "TypeScript", "Acessibilidade", "Design systems"]),
            ..Default::default()
        })?
        .id;
    let ondas = store
        .add_experience(ExperienceInput {
            role: "Desenvolvedora Front-end Júnior".into(),
            org: "Ondas Digital".into(),
            location: Some("Remoto".into()),
            start: YearMonth::new(2020, 2),
            end: YearMonth::new(2022, 2),
            bullets: vec![
                "- Desenvolvi telas de um app de reservas em Vue.js".into(),
                "- Implantei testes automatizados que cobriram 70% dos fluxos críticos".into(),
            ],
            skill_ids: ids(&["Vue.js", "JavaScript", "Testes automatizados", "CSS"]),
            ..Default::default()
        })?
        .id;
    let pixel = store
        .add_experience(ExperienceInput {
            role: "Estagiária de desenvolvimento web".into(),
            org: "Agência Pixel Norte".into(),
            location: Some("Recife · Presencial".into()),
            start: YearMonth::new(2019, 1),
            end: YearMonth::new(2020, 1),
            bullets: vec!["- Construí sites institucionais responsivos para 12 clientes".into()],
            skill_ids: ids(&["JavaScript", "CSS"]),
            ..Default::default()
        })?
        .id;
    let ufpe = store
        .add_education(EducationInput {
            course: "Bacharelado em Ciência da Computação".into(),
            institution: "Universidade Federal de Pernambuco".into(),
            start_year: Some(2015),
            end_year: Some(2019),
            status: Some(EducationStatus::Completed),
            level: Some(EducationLevel::Undergraduate),
            level_other: None,
        })?
        .id;
    store.add_education(EducationInput {
        course: "Especialização em Experiência do Usuário".into(),
        institution: "PUC-SP".into(),
        start_year: Some(2025),
        end_year: Some(2026),
        status: Some(EducationStatus::InProgress),
        level: Some(EducationLevel::Postgraduate),
        level_other: None,
    })?;
    let lib = store
        .add_project(ProjectInput {
            name: "Biblioteca de componentes acessíveis".into(),
            context: Some("Projeto open source".into()),
            period: Some("2024".into()),
            description: Some(
                "Biblioteca de componentes React com navegação por teclado e leitores de tela, usada por 3 empresas."
                    .into(),
            ),
            link: Some("https://example.com/marinaduarte/acessiveis".into()),
            skill_ids: ids(&["React", "Acessibilidade", "Design systems"]),
        })?
        .id;
    let finance = store
        .add_project(ProjectInput {
            name: "Painel de finanças pessoais".into(),
            context: Some("Projeto pessoal".into()),
            period: Some("2023".into()),
            description: Some("Aplicação em React e TypeScript com API GraphQL para acompanhar gastos.".into()),
            link: None,
            skill_ids: ids(&["React", "TypeScript", "GraphQL"]),
        })?
        .id;
    let mut links = Vec::new();
    for (t, title, url, note) in [
        (LinkType::CodeRepository, "GitHub", "https://example.com/git/marinaduarte", None),
        (LinkType::ProfessionalProfile, "LinkedIn", "https://example.com/in/marinaduarte", None),
        (LinkType::Portfolio, "Portfólio", "https://marinaduarte.example", Some("Estudos de caso")),
        (
            LinkType::Publication,
            "Acessibilidade em formulários de pagamento",
            "https://example.org/artigos/acessibilidade-pagamentos",
            Some("Publicado em mar 2024"),
        ),
    ] {
        links.push(
            store
                .add_link(LinkInput {
                    link_type: t,
                    title: title.into(),
                    url: url.into(),
                    note: note.map(str::to_owned),
                })?
                .id,
        );
    }
    let portuguese = store
        .add_language(LanguageInput {
            name: "Português".into(),
            level: Some(LanguageLevel::Native),
        })?
        .id;
    let english = store
        .add_language(LanguageInput {
            name: "Inglês".into(),
            level: Some(LanguageLevel::Advanced),
        })?
        .id;
    store.add_language(LanguageInput {
        name: "Espanhol".into(),
        level: Some(LanguageLevel::Intermediate),
    })?;
    store.add_certification(CertificationInput {
        name: "Web Accessibility Specialist (WAS)".into(),
        issuer: Some("IAAP".into()),
        year: Some(2023),
        url: None,
    })?;
    store.add_volunteer(VolunteerInput {
        role: "Mentora de front-end".into(),
        org: Some("Coletivo Portas Abertas".into()),
        period: Some("2021 – 2023".into()),
    })?;
    Ok(Profile {
        skills,
        vela,
        ondas,
        pixel,
        lib,
        finance,
        ufpe,
        links,
        english,
        portuguese,
    })
}

/// Resume content with the given experiences, projects and skills.
fn content(p: &Profile, exps: &[&str], projects: &[&str], skills: &[&str]) -> DraftContent {
    let mut c = DraftContent::empty_default();
    c.contact.link_ids = p.links.iter().take(2).cloned().collect();
    for s in &mut c.sections {
        let items: Vec<DraftItem> = match s.kind {
            ResumeSection::Experience => exps.iter().map(|e| DraftItem::new(ProfileItemKind::Experience, *e)).collect(),
            ResumeSection::Projects => projects
                .iter()
                .map(|e| DraftItem::new(ProfileItemKind::Project, *e))
                .collect(),
            ResumeSection::Skills => skills
                .iter()
                .map(|n| DraftItem::new(ProfileItemKind::Skill, p.skills[n].clone()))
                .collect(),
            ResumeSection::Education => vec![DraftItem::new(ProfileItemKind::Education, &p.ufpe)],
            ResumeSection::Languages => vec![
                DraftItem::new(ProfileItemKind::Language, &p.portuguese),
                DraftItem::new(ProfileItemKind::Language, &p.english),
            ],
            _ => vec![],
        };
        s.items = items;
    }
    c
}

struct Spec {
    title: &'static str,
    company: &'static str,
    location: &'static str,
    mode: WorkMode,
    source: &'static str,
    status: ApplicationStatus,
    close: Option<CloseReason>,
    created_days_ago: i64,
    last_days_ago: i64,
    steps: &'static [&'static str],
    done: usize,
}

const UI: Origin = Origin::Ui;

fn create(store: &Store, spec: &Spec, origin: &Origin, description: Option<&str>) -> Result<String> {
    let app = store.create_application(
        NewApplication {
            title: spec.title.into(),
            company: spec.company.into(),
            url: Some(format!(
                "https://vagas.example.com/{}",
                crate::util::normalize(spec.company).replace(' ', "-")
            )),
            source: Some(spec.source.into()),
            description: description.map(str::to_owned),
            location: Some(spec.location.into()),
            work_mode: Some(spec.mode),
            contract_type: Some("CLT".into()),
            salary: None,
            benefits: if description.is_some() {
                vec!["Vale-refeição".into(), "Plano de saúde e odontológico".into(), "Auxílio home office".into(), "Day off no aniversário".into()]
            } else {
                Vec::new()
            },
            steps: Vec::new(),
            status: None,
            already_sent: None,
        },
        origin,
    )?;
    for title in spec.steps {
        store.add_step(
            &app.id,
            NewStep {
                title: (*title).into(),
                ..Default::default()
            },
            &UI,
        )?;
    }
    Ok(app.id)
}

fn complete_steps(store: &Store, app: &str, n: usize, today: NaiveDate) -> Result<()> {
    let steps = store.list_steps(app)?;
    let edits = steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut e = StepEdit::from(s);
            if i < n {
                e.done = true;
                e.done_on = Some(today - Duration::days(((n - i) * 6) as i64));
            }
            e
        })
        .collect();
    store.save_steps(app, edits, &UI)?;
    Ok(())
}

fn set_status(store: &Store, app: &str, status: ApplicationStatus, close: Option<CloseReason>) -> Result<()> {
    if store.get_application(app)?.status != status {
        store.change_status(app, None, status, close, None, &UI)?;
    }
    Ok(())
}

/// Spreads the events of an application between `created_days_ago` and
/// `last_days_ago` (in sequence order) and back-dates the application itself.
fn backdate(store: &Store, now: DateTime<Utc>, app: &str, created_days_ago: i64, last_days_ago: i64) -> Result<()> {
    store.write(|ctx| {
        let seqs: Vec<i64> = crate::util::query_vec(
            ctx,
            "SELECT seq FROM events WHERE application_id = ?1 ORDER BY seq",
            [app],
            |r| Ok(r.get(0)?),
        )?;
        let start = now - Duration::days(created_days_ago) - Duration::hours(2);
        let end = now - Duration::days(last_days_ago) - Duration::hours(1);
        let n = seqs.len().max(2) as i64 - 1;
        for (i, seq) in seqs.iter().enumerate() {
            let at = start + (end - start) * (i as i32) / (n as i32);
            ctx.execute(
                "UPDATE events SET occurred_at = ?2, recorded_at = ?2 WHERE seq = ?1",
                params![seq, ts(at)],
            )?;
        }
        let first = ts(start);
        let last = ts(end);
        ctx.execute(
            "UPDATE applications SET created_at = ?2, updated_at = ?3 WHERE id = ?1",
            params![app, first, last],
        )?;
        for table in ["steps", "actions", "descriptions", "resume_revisions", "submissions", "generations", "feedback"] {
            ctx.execute(
                &format!("UPDATE {table} SET created_at = ?2 WHERE application_id = ?1"),
                params![app, last],
            )?;
        }
        ctx.execute(
            "UPDATE descriptions SET captured_at = ?2 WHERE application_id = ?1",
            params![app, first],
        )?;
        Ok(())
    })
}

fn action(store: &Store, app: &str, text: &str, due: Option<NaiveDate>, time: Option<(u32, u32)>, step: Option<String>) -> Result<()> {
    store.add_action(
        app,
        ActionInput {
            description: text.into(),
            due_date: due,
            due_time: time.and_then(|(h, m)| NaiveTime::from_hms_opt(h, m, 0)),
            step_id: step,
        },
        &UI,
    )?;
    Ok(())
}

/// Seeds the demo data. Does nothing unless the database is untouched: no applications,
/// no professional profile and no agent connection.
/// `clock` is the reference for relative dates ("today", "3 days ago").
pub fn seed_demo(store: &Store, clock: &dyn Clock) -> Result<DemoSummary> {
    let p = store.get_profile()?;
    let filled = !p.identity.display_name.trim().is_empty()
        || !(p.experiences.is_empty() && p.education.is_empty() && p.projects.is_empty() && p.skills.is_empty())
        || !(p.links.is_empty() && p.languages.is_empty() && p.certifications.is_empty() && p.volunteer.is_empty());
    if filled
        || !store.list_connections()?.is_empty()
        || !store.list_applications(&Default::default())?.rows.is_empty()
        || !store.list_archived("")?.is_empty()
    {
        return Ok(DemoSummary::default());
    }
    let now = clock.now();
    let today = clock.today();
    let p = seed_profile(store)?;
    let engine = FakeEngine::new(FakeBehavior::Legible);

    let claude_desktop_new = store.create_connection(ClientKind::ClaudeDesktop, "Claude Desktop")?;
    let claude_desktop = claude_desktop_new.connection;
    // The demo clients have already accessed the app (last access shown in Agente e MCP).
    store.authenticate(&claude_desktop_new.token)?;
    let claude_desktop = store
        .set_scopes(
            &claude_desktop.id,
            &[Scope::ReadApplications, Scope::EditApplications, Scope::ReadProfile, Scope::PrepareResumes, Scope::GeneratePdf],
        )?
        .connection;
    let claude_code_new = store.create_connection(ClientKind::ClaudeCode, "Claude Code")?;
    let claude_code = claude_code_new.connection;
    store.authenticate(&claude_code_new.token)?;
    let claude_code = store
        .set_scopes(&claude_code.id, &[Scope::ReadProfile, Scope::PrepareResumes, Scope::GeneratePdf, Scope::EditApplications])?
        .connection;
    store.service_heartbeat(env!("CARGO_PKG_VERSION"))?;

    let mut backdates: Vec<(String, i64, i64)> = Vec::new();

    // 1. Rota Fintech — Em processo 3/5, technical interview today 15:00, v2 sent, v3 approved.
    let rota_spec = Spec {
        title: "Desenvolvedora Front-end Sênior",
        company: "Rota Fintech",
        location: "São Paulo",
        mode: WorkMode::Hybrid,
        source: "LinkedIn",
        status: ApplicationStatus::InProcess,
        close: None,
        created_days_ago: 25,
        last_days_ago: 1,
        steps: &["Triagem", "Entrevista com RH", "Teste prático", "Entrevista técnica", "Conversa com a liderança"],
        done: 3,
    };
    let rota = create(store, &rota_spec, &claude_desktop.origin(), Some(ROTA_JOB))?;
    let v1 = store.create_resume_version(
        &rota,
        DraftInput {
            content: content(&p, &[&p.vela, &p.ondas], &[], &["React", "TypeScript", "JavaScript"]),
            lang: Some(Lang::PtBr),
            ignored_suggestions: vec![],
        },
        &UI,
    )?;
    store.approve_revision(&v1.id, None, &UI)?;
    let mut c2 = content(&p, &[&p.vela, &p.ondas], &[&p.lib], &["React", "TypeScript", "Acessibilidade", "Design systems"]);
    c2.sections[0].items[0].adjusted_text = Some(
        "- Liderei a migração do checkout para **React** e **TypeScript**, usada por 2 milhões de clientes\n\
         - Criei o design system da empresa com 40 componentes acessíveis (WCAG 2.1 AA)\n\
         - Reduzi o tempo de carregamento do painel em 38% com divisão de código e cache"
            .into(),
    );
    let v2 = store.create_resume_version(&rota, DraftInput { content: c2, lang: None, ignored_suggestions: vec![] }, &UI)?;
    store.approve_revision(&v2.id, None, &UI)?;
    if let crate::generation::ManualGeneration::Ready { presumed: Some(sub), generation, .. } =
        store.generate_for_download(&v2.id, &engine)?
    {
        store.document_submission(
            &sub.id,
            SubmissionDetails {
                sent_on: Some(today - Duration::days(18)),
                channel: Some("Gupy".into()),
                note: Some("Enviado junto com a carta de apresentação".into()),
                document: Some(DocumentRef::Generation {
                    generation_id: generation.id,
                }),
            },
            &UI,
        )?;
    }
    complete_steps(store, &rota, 3, today)?;
    set_status(store, &rota, ApplicationStatus::InProcess, None)?;
    let mut c3 = content(
        &p,
        &[&p.vela, &p.ondas],
        &[&p.lib, &p.finance],
        &["React", "TypeScript", "Acessibilidade", "Design systems", "Testes automatizados", "GraphQL"],
    );
    c3.sections[0].items[0].adjusted_text = Some(
        "- Liderei a migração do checkout para **React** e **TypeScript**, usada por 2 milhões de clientes\n\
         - Criei o design system da empresa com 40 componentes acessíveis (WCAG 2.1 AA)\n\
         - Reduzi o tempo de carregamento do painel em 38% com divisão de código e cache\n\
         - Mentorei 3 pessoas desenvolvedoras no time de pagamentos"
            .into(),
    );
    let v3 = store.create_resume_version(&rota, DraftInput { content: c3, lang: None, ignored_suggestions: vec![] }, &UI)?;
    store.approve_revision(&v3.id, None, &UI)?;
    let steps = store.list_steps(&rota)?;
    store.save_steps(
        &rota,
        steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut e = StepEdit::from(s);
                if i == 3 {
                    e.planned_date = Some(today);
                    e.planned_time = NaiveTime::from_hms_opt(15, 0, 0);
                    e.description = Some("Pareamento com duas pessoas do time de pagamentos. Revisar o case do checkout.".into());
                }
                if i == 2 {
                    e.comment = Some("Pediram para detalhar as decisões de acessibilidade na entrevista técnica.".into());
                }
                e
            })
            .collect(),
        &UI,
    )?;
    action(store, &rota, "Entrevista técnica com o time de pagamentos", Some(today), Some((15, 0)), Some(steps[3].id.clone()))?;
    store.add_feedback(
        &rota,
        NewFeedback {
            received_on: today - Duration::days(4),
            channel: Some("E-mail".into()),
            content: "Aprovada no teste prático. Entrevista técnica agendada.".into(),
        },
        &UI,
    )?;
    store.save_notes(
        &rota,
        "Perguntar sobre o roadmap do novo checkout.\nRelembrar números da migração (38% mais rápido).",
    )?;
    backdates.push((rota.clone(), rota_spec.created_days_ago, rota_spec.last_days_ago));

    // Specs of the other applications.
    let specs = [
        Spec { title: "Engenheira de Software Front-end", company: "Lumi Saúde", location: "Remoto", mode: WorkMode::Remote, source: "Site da empresa", status: ApplicationStatus::Preparing, close: None, created_days_ago: 6, last_days_ago: 0, steps: &["Triagem", "Entrevista com RH", "Desafio técnico", "Entrevista final"], done: 0 },
        Spec { title: "Desenvolvedora Front-end Pleno", company: "Quintal Tech", location: "Belo Horizonte", mode: WorkMode::Hybrid, source: "Indicação", status: ApplicationStatus::Preparing, close: None, created_days_ago: 12, last_days_ago: 0, steps: &["Triagem", "Entrevista técnica", "Proposta"], done: 0 },
        Spec { title: "Desenvolvedora Web", company: "Atlas Varejo", location: "São Paulo", mode: WorkMode::OnSite, source: "LinkedIn", status: ApplicationStatus::Sent, close: None, created_days_ago: 30, last_days_ago: 2, steps: &["Triagem", "Entrevista", "Proposta"], done: 1 },
        Spec { title: "Front-end Engineer", company: "Northwind Labs", location: "Remote", mode: WorkMode::Remote, source: "Wellfound", status: ApplicationStatus::Preparing, close: None, created_days_ago: 9, last_days_ago: 3, steps: &[], done: 0 },
        Spec { title: "Desenvolvedora Front-end", company: "Brisa Energia", location: "Recife", mode: WorkMode::Hybrid, source: "Indicação", status: ApplicationStatus::Saved, close: None, created_days_ago: 15, last_days_ago: 15, steps: &[], done: 0 },
        Spec { title: "Desenvolvedora Vue.js", company: "Cora Educação", location: "Remoto", mode: WorkMode::Remote, source: "Programathor", status: ApplicationStatus::Sent, close: None, created_days_ago: 20, last_days_ago: 10, steps: &["Triagem", "Teste técnico", "Entrevista"], done: 1 },
        Spec { title: "Front-end Sênior", company: "Ipê Bank", location: "São Paulo", mode: WorkMode::Hybrid, source: "LinkedIn", status: ApplicationStatus::InProcess, close: None, created_days_ago: 35, last_days_ago: 5, steps: &["Triagem", "Entrevista com RH", "Case técnico", "Entrevista final"], done: 2 },
        Spec { title: "Desenvolvedora Front-end", company: "Marea Turismo", location: "Florianópolis", mode: WorkMode::Remote, source: "Site da empresa", status: ApplicationStatus::Offer, close: None, created_days_ago: 50, last_days_ago: 3, steps: &["Triagem", "Entrevista técnica", "Entrevista com liderança", "Proposta"], done: 4 },
        Spec { title: "Desenvolvedora UI", company: "Fio Moda", location: "São Paulo", mode: WorkMode::OnSite, source: "Instagram", status: ApplicationStatus::Offer, close: None, created_days_ago: 42, last_days_ago: 6, steps: &["Triagem", "Portfólio", "Entrevista", "Proposta"], done: 3 },
        Spec { title: "Front-end Developer", company: "Caju Logística", location: "Campinas", mode: WorkMode::Hybrid, source: "Glassdoor", status: ApplicationStatus::Saved, close: None, created_days_ago: 1, last_days_ago: 1, steps: &[], done: 0 },
        Spec { title: "Desenvolvedora Front-end Pleno", company: "Pólen Agro", location: "Remoto", mode: WorkMode::Remote, source: "LinkedIn", status: ApplicationStatus::Closed, close: Some(CloseReason::Rejected), created_days_ago: 55, last_days_ago: 21, steps: &["Triagem", "Teste técnico", "Entrevista"], done: 2 },
        Spec { title: "Desenvolvedora Front-end", company: "Nimbus Cloud", location: "Remoto", mode: WorkMode::Remote, source: "LinkedIn", status: ApplicationStatus::Closed, close: Some(CloseReason::Withdrawn), created_days_ago: 48, last_days_ago: 30, steps: &["Triagem", "Entrevista"], done: 1 },
        Spec { title: "Desenvolvedora Web Júnior", company: "Tatu Games", location: "Porto Alegre", mode: WorkMode::OnSite, source: "Site da empresa", status: ApplicationStatus::Sent, close: None, created_days_ago: 52, last_days_ago: 40, steps: &["Triagem", "Entrevista"], done: 0 },
        Spec { title: "Front-end Pleno", company: "Vértice Seguros", location: "Curitiba", mode: WorkMode::Hybrid, source: "LinkedIn", status: ApplicationStatus::InProcess, close: None, created_days_ago: 44, last_days_ago: 28, steps: &["Triagem", "Entrevista técnica", "Proposta"], done: 1 },
    ];

    let mut ids = HashMap::new();
    for spec in &specs {
        let origin = if spec.company == "Lumi Saúde" { claude_code.origin() } else { UI.clone() };
        let desc = match spec.company {
            "Lumi Saúde" => Some(LUMI_JOB),
            "Northwind Labs" => Some(NORTHWIND_JOB),
            "Quintal Tech" => Some(QUINTAL_JOB),
            "Atlas Varejo" | "Ipê Bank" | "Marea Turismo" => Some(ROTA_JOB),
            _ => None,
        };
        let id = create(store, spec, &origin, desc)?;
        complete_steps(store, &id, spec.done, today)?;
        ids.insert(spec.company, id);
    }

    // Lumi Saúde: draft v1 created by Claude Code, pending review (notification).
    store.create_resume_version(
        &ids["Lumi Saúde"],
        DraftInput {
            content: content(&p, &[&p.vela], &[&p.lib], &["React", "TypeScript", "Testes automatizados"]),
            lang: Some(Lang::PtBr),
            ignored_suggestions: vec![],
        },
        &claude_code.origin(),
    )?;
    set_status(store, &ids["Lumi Saúde"], ApplicationStatus::Preparing, None)?;
    action(store, &ids["Lumi Saúde"], "Revisar o rascunho do currículo", Some(today + Duration::days(1)), None, None)?;

    // Quintal Tech: v1 generated in background by Claude Desktop → presumed submission.
    set_status(store, &ids["Quintal Tech"], ApplicationStatus::Preparing, None)?;
    let q = store.create_resume_version(
        &ids["Quintal Tech"],
        DraftInput {
            content: content(&p, &[&p.vela, &p.ondas], &[], &["Vue.js", "JavaScript", "CSS", "Testes automatizados"]),
            lang: Some(Lang::PtBr),
            ignored_suggestions: vec![],
        },
        &UI,
    )?;
    let q = store.approve_revision(&q.id, None, &UI)?;
    store.mcp_request_generation(&claude_desktop, &q.reference, None, "demo-quintal-1")?;
    store.process_next_job(&engine)?;

    // Atlas Varejo: v1 sent (documented), v2 failed to render in background.
    set_status(store, &ids["Atlas Varejo"], ApplicationStatus::Preparing, None)?;
    let a1 = store.create_resume_version(
        &ids["Atlas Varejo"],
        DraftInput { content: content(&p, &[&p.vela], &[], &["React", "JavaScript"]), lang: Some(Lang::PtBr), ignored_suggestions: vec![] },
        &UI,
    )?;
    store.approve_revision(&a1.id, None, &UI)?;
    if let crate::generation::ManualGeneration::Ready { presumed: Some(sub), .. } = store.generate_for_download(&a1.id, &engine)? {
        store.document_submission(
            &sub.id,
            SubmissionDetails { sent_on: Some(today - Duration::days(26)), channel: Some("LinkedIn".into()), ..Default::default() },
            &UI,
        )?;
    }
    let a2 = store.create_resume_version(
        &ids["Atlas Varejo"],
        DraftInput { content: content(&p, &[&p.vela, &p.pixel], &[], &["React", "JavaScript", "CSS"]), lang: None, ignored_suggestions: vec![] },
        &UI,
    )?;
    let a2 = store.approve_revision(&a2.id, None, &UI)?;
    store.mcp_request_generation(&claude_desktop, &a2.reference, None, "demo-atlas-2")?;
    store.process_next_job(&FakeEngine::new(FakeBehavior::RenderFailure))?;
    complete_steps(store, &ids["Atlas Varejo"], 1, today)?;
    action(store, &ids["Atlas Varejo"], "Responder e-mail da recrutadora", Some(today - Duration::days(3)), None, None)?;

    // Northwind Labs: English job; generation cancelled because "Gerar PDF" was removed.
    let n1 = store.create_resume_version(
        &ids["Northwind Labs"],
        DraftInput { content: content(&p, &[&p.vela], &[&p.finance], &["React", "TypeScript", "GraphQL"]), lang: Some(Lang::EnUs), ignored_suggestions: vec![] },
        &UI,
    )?;
    let n1 = store.approve_revision(&n1.id, None, &UI)?;
    store.mcp_request_generation(&claude_code, &n1.reference, None, "demo-northwind-1")?;
    store.set_scopes(&claude_code.id, &[Scope::ReadProfile, Scope::PrepareResumes, Scope::EditApplications])?;
    store.set_scopes(&claude_code.id, &[Scope::ReadProfile, Scope::PrepareResumes, Scope::GeneratePdf, Scope::EditApplications])?;

    // Brisa Energia: saved, overdue action.
    action(store, &ids["Brisa Energia"], "Pedir indicação para a Ana", Some(today - Duration::days(2)), None, None)?;

    // Cora Educação: already sent before registering, document pending; overdue follow-up.
    store.register_submission(
        &ids["Cora Educação"],
        SubmissionDetails { sent_on: Some(today - Duration::days(19)), channel: Some("E-mail".into()), ..Default::default() },
        &claude_desktop.origin(),
    )?;
    action(store, &ids["Cora Educação"], "Enviar follow-up para o time de recrutamento", Some(today - Duration::days(1)), None, None)?;

    // Ipê Bank: next step in 3 days.
    let ipe_steps = store.list_steps(&ids["Ipê Bank"])?;
    let mut edits: Vec<StepEdit> = ipe_steps.iter().map(StepEdit::from).collect();
    edits[2].planned_date = Some(today + Duration::days(3));
    edits[2].planned_time = NaiveTime::from_hms_opt(10, 30, 0);
    store.save_steps(&ids["Ipê Bank"], edits, &UI)?;
    set_status(store, &ids["Ipê Bank"], ApplicationStatus::InProcess, None)?;
    store.register_submission(
        &ids["Ipê Bank"],
        SubmissionDetails {
            sent_on: Some(today - Duration::days(33)),
            channel: Some("LinkedIn".into()),
            note: None,
            document: Some(DocumentRef::ExternalFile { name: "Marina-Duarte-CV-2026.pdf".into() }),
        },
        &UI,
    )?;
    store.add_feedback(
        &ids["Ipê Bank"],
        NewFeedback { received_on: today - Duration::days(5), channel: Some("Telefone".into()), content: "RH confirmou o case técnico para a próxima semana.".into() },
        &UI,
    )?;

    // Marea Turismo: offer with all steps done; answer within 2 days.
    set_status(store, &ids["Marea Turismo"], ApplicationStatus::Offer, None)?;
    action(store, &ids["Marea Turismo"], "Responder a proposta", Some(today + Duration::days(2)), Some((18, 0)), None)?;
    // Fio Moda: offer with one pending step, next week.
    set_status(store, &ids["Fio Moda"], ApplicationStatus::Offer, None)?;
    action(store, &ids["Fio Moda"], "Negociar data de início", Some(today + Duration::days(6)), None, None)?;
    // Caju Logística: today, no time.
    action(store, &ids["Caju Logística"], "Ler o anúncio com calma e decidir", Some(today), None, None)?;
    // Closed ones.
    for c in ["Pólen Agro", "Nimbus Cloud"] {
        let spec = specs.iter().find(|s| s.company == c).expect("spec");
        set_status(store, &ids[c], ApplicationStatus::Sent, None)?;
        set_status(store, &ids[c], spec.status, spec.close)?;
    }
    store.add_feedback(
        &ids["Pólen Agro"],
        NewFeedback { received_on: today - Duration::days(21), channel: Some("E-mail".into()), content: "Seguiram com outra pessoa candidata.".into() },
        &UI,
    )?;
    // Archived ones.
    set_status(store, &ids["Tatu Games"], ApplicationStatus::Sent, None)?;
    set_status(store, &ids["Vértice Seguros"], ApplicationStatus::InProcess, None)?;
    store.archive_application(&ids["Tatu Games"], &UI)?;
    store.archive_application(&ids["Vértice Seguros"], &UI)?;

    // Pending agent requests: intake duplicate, skill and evidence suggestions.
    let reply: IntakeReply = store.mcp_create_application(
        &claude_desktop,
        "demo-intake-rota",
        NewApplication {
            title: "Desenvolvedora Front-end Sênior".into(),
            company: "Rota Fintech".into(),
            url: Some("https://rota.example.com/carreiras/front-end-senior".into()),
            description: Some(ROTA_JOB.into()),
            ..Default::default()
        },
    )?;
    store.mcp_propose_intake_resolution(
        &claude_desktop,
        &reply.intake_id,
        ProposedAction::UseExisting { application_id: rota.clone() },
        vec![rota.clone()],
        "demo-proposal-rota",
    )?;
    store.suggest_skill(
        &claude_desktop.origin(),
        "Desempenho web",
        vec!["Web performance".into(), "Core Web Vitals".into()],
        vec![SourceRef::new(ProfileItemKind::Experience, &p.vela)],
        None,
    )?;
    store.suggest_evidence(
        &claude_code.origin(),
        &p.skills["Testes automatizados"],
        SourceRef::new(ProfileItemKind::Project, &p.lib),
        // Claude Code prepared the Lumi draft: this suggestion travels in the same package.
        Some(&ids["Lumi Saúde"]),
    )?;

    for spec in &specs {
        backdates.push((ids[spec.company].clone(), spec.created_days_ago, spec.last_days_ago));
    }
    for (id, created, last) in &backdates {
        backdate(store, now, id, *created, *last)?;
    }
    store.set_first_run_completed(true)?;

    Ok(DemoSummary {
        seeded: true,
        applications: specs.len() + 1,
        rota_application_id: Some(rota),
        pending_notifications: store.pending_notification_count()?,
    })
}
