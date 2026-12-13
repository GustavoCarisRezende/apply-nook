//! Perfil profissional (09-perfil-profissional.md): fixed identity block, section tabs with
//! item cards, and edit drawers for every item kind (see `editor`).

mod bulk;
mod editor;
mod format;
pub mod setup;

use std::rc::Rc;

use apply_nook_core::profile::{education_level_text, experience_duration, Profile};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::Lang;
use crate::{AppWindow, EduRow, EditKind, ExpRow, LinkRow, MiniRow, ProfileState, ProjRow, SkillRow};

/// Register the callbacks of `ProfileState` (once, at startup).
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    editor::bind(app, ctx);
    bulk::bind(app, ctx);
    let weak = app.as_weak();
    let ctx2 = ctx.clone();
    app.global::<ProfileState>().on_skill_search(move || {
        if let (Some(app), Ok(profile)) = (weak.upgrade(), ctx2.store.get_profile()) {
            search_skills(&app, &profile, ctx2.lang());
        }
    });
    app.global::<ProfileState>().on_open_url(|url| open_in_browser(&url));
}

/// Fill the lists of `ProfileState` from the profile. Never touches the edit drawer.
pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let profile = match ctx.store.get_profile() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("profile: could not load the profile: {e}");
            return;
        }
    };
    let st = app.global::<ProfileState>();
    let lang = ctx.lang();
    let id = &profile.identity;
    st.set_name(id.display_name.clone().into());
    st.set_headline(id.headline.clone().unwrap_or_default().into());
    st.set_email(id.email.clone().unwrap_or_default().into());
    st.set_phone(id.phone.clone().unwrap_or_default().into());
    st.set_location(id.location.clone().unwrap_or_default().into());
    st.set_initials(format::initials(&id.display_name).into());

    let complementary = profile.languages.len() + profile.certifications.len() + profile.volunteer.len();
    let counts = [
        profile.experiences.len(),
        profile.education.len(),
        profile.projects.len(),
        profile.skills.len(),
        profile.links.len(),
        complementary,
    ];
    st.set_counts(model(counts.iter().map(|&n| n as i32).collect()));
    st.set_experiences(model(experience_rows(&profile, ctx.today(), lang)));
    st.set_education(model(education_rows(&profile, lang)));
    st.set_projects(model(project_rows(&profile, lang)));
    let mut all = skill_rows(&profile, lang, "", false);
    all.extend(skill_rows(&profile, lang, "", true));
    st.set_skills(model(all));
    let without = profile.skills.iter().filter(|s| s.experience_ids.is_empty() && s.project_ids.is_empty()).count();
    st.set_skills_none(without as i32);
    st.set_skills_shown((profile.skills.len() - without) as i32);
    set_summaries(&st, &profile, lang);
    search_skills(app, &profile, lang);
    st.set_links(model(link_rows(&profile, lang)));
    st.set_languages(model(
        profile
            .languages
            .iter()
            .map(|l| mini(&l.id, &l.name, l.level.map(|v| format::language_level(v, lang).to_owned()).unwrap_or_default()))
            .collect(),
    ));
    st.set_certifications(model(
        profile
            .certifications
            .iter()
            .map(|c| mini(&c.id, &c.name, format::join_dot([c.issuer.clone().unwrap_or_default(), year(c.year)])))
            .collect(),
    ));
    st.set_volunteer(model(
        profile
            .volunteer
            .iter()
            .map(|v| mini(&v.id, &v.role, format::join_dot([v.org.clone().unwrap_or_default(), v.period.clone().unwrap_or_default()])))
            .collect(),
    ));
    setup::refresh(app);
}

/// One-line summaries shown at the left of each tab's toolbar.
fn set_summaries(st: &ProfileState<'_>, profile: &Profile, lang: Lang) {
    let n = |len: usize| len as i64;
    let exp = format!(
        "{} {}",
        profile.experiences.len(),
        lang.pick(crate::i18n::plural(n(profile.experiences.len()), "experiência", "experiências"), crate::i18n::plural(n(profile.experiences.len()), "experience", "experiences"))
    );
    st.set_exp_summary(format!("{exp}{}", lang.pick(", da mais recente para a mais antiga.", ", newest first.")).into());
    let edu = format!(
        "{} {}.",
        profile.education.len(),
        lang.pick(crate::i18n::plural(n(profile.education.len()), "formação", "formações"), crate::i18n::plural(n(profile.education.len()), "education entry", "education entries"))
    );
    st.set_edu_summary(edu.into());
    let proj = format!(
        "{} {}.",
        profile.projects.len(),
        lang.pick(crate::i18n::plural(n(profile.projects.len()), "projeto", "projetos"), crate::i18n::plural(n(profile.projects.len()), "project", "projects"))
    );
    st.set_proj_summary(proj.into());
    let without = profile.skills.iter().filter(|s| s.experience_ids.is_empty() && s.project_ids.is_empty()).count();
    let total = format!(
        "{} {}",
        profile.skills.len(),
        lang.pick(crate::i18n::plural(n(profile.skills.len()), "competência", "competências"), crate::i18n::plural(n(profile.skills.len()), "skill", "skills"))
    );
    let status = if without > 0 {
        format!(" · {without} {}", lang.pick("sem evidência.", "without evidence."))
    } else if profile.skills.is_empty() {
        ".".to_owned()
    } else {
        lang.pick(". Todas com evidência.", ". All with evidence.").to_owned()
    };
    st.set_skill_summary(
        format!("{total}{status} {}", lang.pick("Os currículos usam as evidências de cada uma.", "Resumes use the evidence of each one.")).into(),
    );
}

/// Screenshot helper (`--screenshot profile-<variant>`): opens a tab or a drawer on demo data.
/// Variants: education, projects, skills, links, extra, drawer (first experience),
/// drawer2 (+ "Nova competência"), new (new experience), skill (first skill), identity, delete.
pub fn debug_variant(app: &AppWindow, ctx: &Rc<AppCtx>, variant: &str) {
    let st = app.global::<ProfileState>();
    let Ok(p) = ctx.store.get_profile() else { return };
    let first_exp = p.experiences.first().map(|e| e.id.clone()).unwrap_or_default();
    match variant {
        "education" => st.set_tab(1),
        "projects" => st.set_tab(2),
        "skills" => st.set_tab(3),
        "links" => st.set_tab(4),
        "extra" => st.set_tab(5),
        "drawer" => st.invoke_open_editor(EditKind::Experience, first_exp.into()),
        "new" => st.invoke_open_editor(EditKind::Experience, "".into()),
        "drawer2" => {
            st.invoke_open_editor(EditKind::Experience, first_exp.into());
            st.invoke_open_sub();
        }
        "skill" => {
            st.set_tab(3);
            let id = p.skills.first().map(|s| s.id.clone()).unwrap_or_default();
            st.invoke_open_editor(EditKind::Skill, id.into());
        }
        "identity" => st.invoke_open_editor(EditKind::Identity, "".into()),
        "delete" => {
            st.invoke_open_editor(EditKind::Experience, first_exp.into());
            st.set_confirm_delete(true);
        }
        _ => {}
    }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn year(y: Option<i32>) -> String {
    y.map(|y| y.to_string()).unwrap_or_default()
}

fn mini(id: &str, title: &str, meta: String) -> MiniRow {
    MiniRow { id: id.into(), title: title.into(), meta: meta.into() }
}

/// "3 competências demonstradas" ("" when the item shows none).
fn skills_text(profile: &Profile, ids: &[String], lang: Lang) -> String {
    let n = ids.iter().filter(|id| profile.skill(id).is_some()).count() as i64;
    match (n, lang) {
        (0, _) => String::new(),
        (_, Lang::PtBr) => format!("{n} {}", crate::i18n::plural(n, "competência demonstrada", "competências demonstradas")),
        (_, Lang::EnUs) => format!("{n} {}", crate::i18n::plural(n, "skill shown", "skills shown")),
    }
}

fn experience_rows(profile: &Profile, today: chrono::NaiveDate, lang: Lang) -> Vec<ExpRow> {
    profile
        .experiences
        .iter()
        .map(|e| ExpRow {
            id: e.id.clone().into(),
            role: e.role.clone().into(),
            org_line: format::join_dot([e.org.clone(), e.location.clone().unwrap_or_default()]).into(),
            period: format::experience_period(e.start, e.end, e.current, experience_duration(e, today), lang).into(),
            range: format::experience_range(e.start, e.end, e.current, lang).into(),
            duration: format::duration_text(experience_duration(e, today), lang).into(),
            activities: e.bullets.join("\n").into(),
            activities_short: e.bullets.iter().take(3).cloned().collect::<Vec<_>>().join("\n").into(),
            lines: e.bullets.len() as i32,
            skills_text: skills_text(profile, &e.skill_ids, lang).into(),
        })
        .collect()
}

fn education_rows(profile: &Profile, lang: Lang) -> Vec<EduRow> {
    profile
        .education
        .iter()
        .map(|e| EduRow {
            id: e.id.clone().into(),
            course: e.course.clone().into(),
            institution: e.institution.clone().into(),
            period: format::join_dot([
                education_level_text(e.level, e.level_other.as_deref(), lang.code().parse().unwrap_or(apply_nook_core::Lang::PtBr))
                    .unwrap_or_default(),
                format::education_period(e.start_year, e.end_year, e.status, lang),
            ])
            .into(),
            range: format::education_years(e.start_year, e.end_year).into(),
            status: format::join_dot([
                education_level_text(e.level, e.level_other.as_deref(), lang.code().parse().unwrap_or(apply_nook_core::Lang::PtBr))
                    .unwrap_or_default(),
                e.status.map(|s| format::education_status(s, lang).to_owned()).unwrap_or_default(),
            ])
            .into(),
        })
        .collect()
}

fn project_rows(profile: &Profile, lang: Lang) -> Vec<ProjRow> {
    profile
        .projects
        .iter()
        .map(|p| {
            let url = p.link.clone().unwrap_or_default();
            ProjRow {
                id: p.id.clone().into(),
                name: p.name.clone().into(),
                meta: format::join_dot([p.context.clone().unwrap_or_default(), p.period.clone().unwrap_or_default()]).into(),
                context: p.context.clone().unwrap_or_default().into(),
                year: p.period.clone().unwrap_or_default().into(),
                description: p.description.clone().unwrap_or_default().into(),
                url_label: format::display_url(&url).into(),
                url: url.into(),
                skills_text: skills_text(profile, &p.skill_ids, lang).into(),
            }
        })
        .collect()
}

/// Fills the Competências tab with the skills that match its search.
fn search_skills(app: &AppWindow, profile: &Profile, lang: Lang) {
    let st = app.global::<ProfileState>();
    let query = st.get_skill_query().trim().to_owned();
    let found = skill_rows(profile, lang, &query, st.get_skill_filter() == 1);
    let in_tab = skill_rows(profile, lang, "", st.get_skill_filter() == 1).len();
    st.set_skill_helper(search_text(found.len(), in_tab, &query, lang).into());
    st.set_skills_found(model(found));
}

/// Line under the search: how many skills were found (empty without a search).
fn search_text(found: usize, total: usize, query: &str, lang: Lang) -> String {
    match (query.is_empty(), found, lang) {
        (true, ..) => String::new(),
        (_, 0, Lang::PtBr) => format!("Nenhuma competência corresponde a “{query}”."),
        (_, 0, Lang::EnUs) => format!("No skill matches “{query}”."),
        (_, n, Lang::PtBr) => format!("{n} de {total} competências"),
        (_, n, Lang::EnUs) => format!("{n} of {total} skills"),
    }
}

/// Skills of one tab (with or without evidence) whose name or other names match `query`
/// (ignoring case and accents; "" = all), the most shown first, then by name.
fn skill_rows(profile: &Profile, lang: Lang, query: &str, without: bool) -> Vec<SkillRow> {
    let places = |s: &apply_nook_core::profile::Skill| s.experience_ids.len() + s.project_ids.len();
    let mut skills: Vec<_> = profile
        .skills
        .iter()
        .filter(|s| crate::screens::builder::text::skill_matches(&s.name, &s.aliases, query))
        .filter(|s| (places(s) == 0) == without)
        .collect();
    skills.sort_by_key(|s| (std::cmp::Reverse(places(s)), crate::screens::builder::text::fold(&s.name)));
    skills
        .into_iter()
        .map(|s| {
            let n = places(s) as i64;
            let text = match (n, lang) {
                (0, _) => String::new(),
                (_, Lang::PtBr) => format!("{n} {}", crate::i18n::plural(n, "lugar", "lugares")),
                (_, Lang::EnUs) => format!("{n} {}", crate::i18n::plural(n, "place", "places")),
            };
            SkillRow { id: s.id.clone().into(), name: s.name.clone().into(), aliases: format::aliases_text(&s.aliases, lang).into(), places: text.into() }
        })
        .collect()
}

fn link_rows(profile: &Profile, lang: Lang) -> Vec<LinkRow> {
    profile
        .links
        .iter()
        .map(|l| LinkRow {
            id: l.id.clone().into(),
            title: l.title.clone().into(),
            type_label: format::link_type(l.link_type, lang).into(),
            url_label: format::display_url(&l.url).into(),
            url: l.url.clone().into(),
            note: l.note.clone().unwrap_or_default().into(),
        })
        .collect()
}

/// Opens an http(s) address with the system opener. Other schemes are refused.
fn open_in_browser(url: &str) {
    let Some(url) = format::browser_url(url) else {
        eprintln!("profile: refusing to open {url:?}");
        return;
    };
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(&url).spawn();
    if let Err(e) = result {
        eprintln!("profile: could not open the browser: {e}");
    }
}
