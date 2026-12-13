//! Edit drawer of the Perfil profissional: opening an item (or a new one) into the field
//! slots of `ProfileState`, validation ("Preencha este campo."), saving through the core
//! with the revision read at opening (conflicts are reported, never overwritten), deleting
//! with confirmation, the skill/evidence multi-select with ping-pong search, and the
//! stacked "Nova competência" drawer that creates the skill at once and marks it.
//!
//! Slot mapping per kind is documented in ui/screens/profile/editor.slint.

use std::cell::RefCell;
use std::rc::Rc;

use apply_nook_core::profile::{
    experience_duration, CertificationInput, EducationInput, EducationLevel, Experience, ExperienceInput, IdentityInput, LanguageInput,
    LinkInput, Profile, ProfileItemKind, ProjectInput, SkillInput, SourceRef, VolunteerInput, IDENTITY_ID,
};
use apply_nook_core::{Code, CoreError, YearMonth};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::format;
use crate::ctx::AppCtx;
use crate::i18n::Lang;
use crate::{AppWindow, EditKind, PickItem, ProfileState};

const SLOTS: usize = 6;

/// Option of the tag multi-select.
#[derive(Debug, Clone)]
struct PickOption {
    /// Skill id, or "e:<id>" / "p:<id>" for the evidence of a skill.
    id: String,
    label: String,
    /// Lower-cased text the search matches (label and skill aliases).
    terms: String,
}

/// What is open in the drawer (kept in Rust; the typed values live in `ProfileState`).
#[derive(Debug, Default)]
pub(super) struct Editor {
    kind: Option<EditKind>,
    id: Option<String>,
    revision: Option<i64>,
    options: Vec<PickOption>,
    selected: Vec<String>,
}

pub(super) type Shared = Rc<RefCell<Editor>>;

/// Registers the drawer callbacks.
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ProfileState>();
    let ed: Shared = Rc::default();
    macro_rules! on {
        ($setter:ident, |$app:ident, $ctx:ident, $ed:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = app.as_weak();
            let $ctx = ctx.clone();
            let $ed = ed.clone();
            st.$setter(move |$($arg),*| {
                if let Some($app) = weak.upgrade() {
                    $body
                }
            });
        }};
    }
    super::setup::bind(app, ctx, &ed);
    on!(on_open_editor, |app, ctx, ed, kind, id| open(&app, &ctx, &ed, kind, &id));
    on!(on_ed_save, |app, ctx, ed| {
        save(&app, &ctx, &ed);
    });
    on!(on_ed_reload, |app, ctx, ed| {
        let (kind, id) = {
            let e = ed.borrow();
            (e.kind, e.id.clone().unwrap_or_default())
        };
        if let Some(kind) = kind {
            open(&app, &ctx, &ed, kind, &id);
        }
    });
    on!(on_ed_dates_edited, |app, ctx, _ed| update_duration(&app, ctx.lang(), ctx.today()));
    on!(on_pick_filter, |app, ctx, ed| show_picks(&app, ctx.lang(), &ed.borrow()));
    on!(on_pick_toggle, |app, ctx, ed, id| {
        toggle(&mut ed.borrow_mut(), &id);
        show_picks(&app, ctx.lang(), &ed.borrow());
    });
    on!(on_pick_enter, |app, ctx, ed| pick_enter(&app, ctx.lang(), &ed));
    on!(on_open_sub, |app, ctx, ed| open_sub(&app, ctx.lang(), &ed.borrow()));
    on!(on_sub_save, |app, ctx, ed| sub_save(&app, &ctx, &ed));
    on!(on_delete_confirmed, |app, ctx, ed| delete(&app, &ctx, &ed));
}

// ------------------------------------------------------------------ opening

fn set_slots(st: &ProfileState, values: [String; SLOTS]) {
    let [a, b, c, d, e, f] = values;
    st.set_f0(a.into());
    st.set_f1(b.into());
    st.set_f2(c.into());
    st.set_f3(d.into());
    st.set_f4(e.into());
    st.set_f5(f.into());
}

fn slot(st: &ProfileState, i: usize) -> String {
    let v = match i {
        0 => st.get_f0(),
        1 => st.get_f1(),
        2 => st.get_f2(),
        3 => st.get_f3(),
        4 => st.get_f4(),
        _ => st.get_f5(),
    };
    v.trim().to_owned()
}

/// True when no text field was filled.
pub(super) fn is_blank(st: &ProfileState) -> bool {
    (0..SLOTS).all(|i| slot(st, i).is_empty())
}

fn opt(s: String) -> Option<String> {
    (!s.trim().is_empty()).then_some(s)
}

fn s(o: &Option<String>) -> String {
    o.clone().unwrap_or_default()
}

fn year(y: Option<i32>) -> String {
    y.map(|y| y.to_string()).unwrap_or_default()
}

fn clear_errors(st: &ProfileState) {
    st.set_errors(ModelRc::new(VecModel::from(vec![SharedString::new(); SLOTS])));
}

fn skill_options(p: &Profile) -> Vec<PickOption> {
    p.skills
        .iter()
        .map(|s| PickOption {
            id: s.id.clone(),
            label: s.name.clone(),
            terms: std::iter::once(&s.name).chain(&s.aliases).map(|n| n.to_lowercase()).collect::<Vec<_>>().join("\n"),
        })
        .collect()
}

fn evidence_options(p: &Profile) -> Vec<PickOption> {
    let exps = p.experiences.iter().map(|e| {
        let label = format!("{} · {}", e.role, e.org);
        PickOption { id: format!("e:{}", e.id), terms: label.to_lowercase(), label }
    });
    let projs = p.projects.iter().map(|x| PickOption { id: format!("p:{}", x.id), terms: x.name.to_lowercase(), label: x.name.clone() });
    exps.chain(projs).collect()
}

/// Title of the drawer: "Nova experiência", "Editar projeto", ...
fn title(kind: EditKind, new: bool, lang: Lang) -> String {
    let (new_pt, edit_pt, new_en, edit_en) = match kind {
        EditKind::Identity => ("", "Editar identificação e contato", "", "Edit identification and contact"),
        EditKind::Experience => ("Nova experiência", "Editar experiência", "New experience", "Edit experience"),
        EditKind::Education => ("Nova formação", "Editar formação", "New education", "Edit education"),
        EditKind::Project => ("Novo projeto", "Editar projeto", "New project", "Edit project"),
        EditKind::Skill => ("Nova competência", "Editar competência", "New skill", "Edit skill"),
        EditKind::Link => ("Novo link", "Editar link", "New link", "Edit link"),
        EditKind::Language => ("Novo idioma", "Editar idioma", "New language", "Edit language"),
        EditKind::Certification => ("Nova certificação", "Editar certificação", "New certification", "Edit certification"),
        _ => ("Novo trabalho voluntário", "Editar trabalho voluntário", "New volunteer work", "Edit volunteer work"),
    };
    if new { lang.pick(new_pt, new_en) } else { lang.pick(edit_pt, edit_en) }.to_owned()
}

/// Kinds whose edits withdraw the approval of resume drafts that use them.
fn feeds_drafts(kind: EditKind) -> bool {
    matches!(kind, EditKind::Experience | EditKind::Education | EditKind::Project | EditKind::Skill)
}

fn item_kind(kind: EditKind) -> ProfileItemKind {
    match kind {
        EditKind::Identity => ProfileItemKind::Identity,
        EditKind::Experience => ProfileItemKind::Experience,
        EditKind::Education => ProfileItemKind::Education,
        EditKind::Project => ProfileItemKind::Project,
        EditKind::Skill => ProfileItemKind::Skill,
        EditKind::Link => ProfileItemKind::Link,
        EditKind::Language => ProfileItemKind::Language,
        EditKind::Certification => ProfileItemKind::Certification,
        _ => ProfileItemKind::Volunteer,
    }
}

/// Fills the slots from the item `id` (or blank for a new one). Returns the item's name
/// (for the delete confirmation), its revision, its linked ids and the pick options;
/// `None` when the item no longer exists.
struct Loaded {
    name: String,
    revision: Option<i64>,
    options: Vec<PickOption>,
    selected: Vec<String>,
}

fn load(st: &ProfileState, p: &Profile, kind: EditKind, id: &str) -> Option<Loaded> {
    let blank = || std::array::from_fn::<String, SLOTS, _>(|_| String::new());
    let mut loaded = Loaded { name: String::new(), revision: None, options: Vec::new(), selected: Vec::new() };
    let new = id.is_empty();
    match kind {
        EditKind::Identity => {
            let i = &p.identity;
            set_slots(st, [i.display_name.clone(), s(&i.headline), s(&i.email), s(&i.phone), s(&i.location), String::new()]);
            loaded.revision = Some(i.revision);
        }
        EditKind::Experience => {
            loaded.options = skill_options(p);
            if new {
                set_slots(st, blank());
            } else {
                let e = p.experience(id)?;
                set_slots(st, [
                    e.role.clone(),
                    e.org.clone(),
                    s(&e.location),
                    format::month_input(e.start),
                    e.end.map(format::month_input).unwrap_or_default(),
                    e.bullets.join("\n"),
                ]);
                st.set_ed_current(e.current);
                loaded.name = e.role.clone();
                loaded.revision = Some(e.revision);
                loaded.selected = e.skill_ids.clone();
            }
        }
        EditKind::Education => {
            if new {
                set_slots(st, blank());
            } else {
                let e = p.education.iter().find(|e| e.id == id)?;
                set_slots(st, [e.course.clone(), e.institution.clone(), year(e.start_year), year(e.end_year), s(&e.level_other), String::new()]);
                st.set_ed_choice(format::index_of(&format::EDUCATION_STATUSES, e.status));
                st.set_ed_level(format::index_of(&format::EDUCATION_LEVELS, e.level));
                loaded.name = e.course.clone();
                loaded.revision = Some(e.revision);
            }
        }
        EditKind::Project => {
            loaded.options = skill_options(p);
            if new {
                set_slots(st, blank());
            } else {
                let x = p.project(id)?;
                set_slots(st, [x.name.clone(), s(&x.context), s(&x.period), s(&x.description), s(&x.link), String::new()]);
                loaded.name = x.name.clone();
                loaded.revision = Some(x.revision);
                loaded.selected = x.skill_ids.clone();
            }
        }
        EditKind::Skill => {
            loaded.options = evidence_options(p);
            if new {
                set_slots(st, blank());
            } else {
                let x = p.skill(id)?;
                set_slots(st, [x.name.clone(), x.aliases.join(", "), String::new(), String::new(), String::new(), String::new()]);
                loaded.name = x.name.clone();
                loaded.revision = Some(x.revision);
                loaded.selected = x.experience_ids.iter().map(|i| format!("e:{i}")).chain(x.project_ids.iter().map(|i| format!("p:{i}"))).collect();
            }
        }
        EditKind::Link => {
            st.set_ed_choice(0);
            if new {
                set_slots(st, blank());
            } else {
                let x = p.links.iter().find(|x| x.id == id)?;
                set_slots(st, [x.title.clone(), x.url.clone(), s(&x.note), String::new(), String::new(), String::new()]);
                st.set_ed_choice(format::index_of(&format::LINK_TYPES, Some(x.link_type)));
                loaded.name = x.title.clone();
                loaded.revision = Some(x.revision);
            }
        }
        EditKind::Language => {
            if new {
                set_slots(st, blank());
            } else {
                let x = p.languages.iter().find(|x| x.id == id)?;
                set_slots(st, [x.name.clone(), String::new(), String::new(), String::new(), String::new(), String::new()]);
                st.set_ed_choice(format::index_of(&format::LANGUAGE_LEVELS, x.level));
                loaded.name = x.name.clone();
                loaded.revision = Some(x.revision);
            }
        }
        EditKind::Certification => {
            if new {
                set_slots(st, blank());
            } else {
                let x = p.certifications.iter().find(|x| x.id == id)?;
                set_slots(st, [x.name.clone(), s(&x.issuer), year(x.year), s(&x.url), String::new(), String::new()]);
                loaded.name = x.name.clone();
                loaded.revision = Some(x.revision);
            }
        }
        _ => {
            if new {
                set_slots(st, blank());
            } else {
                let x = p.volunteer.iter().find(|x| x.id == id)?;
                set_slots(st, [x.role.clone(), s(&x.org), s(&x.period), String::new(), String::new(), String::new()]);
                loaded.name = x.role.clone();
                loaded.revision = Some(x.revision);
            }
        }
    }
    Some(loaded)
}

/// Opens the drawer for `id` of `kind` (empty id = new item), discarding any previous form.
pub(super) fn open(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared, kind: EditKind, id: &str) {
    let st = app.global::<ProfileState>();
    let lang = ctx.lang();
    let profile = match ctx.store.get_profile() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("profile: could not load the profile: {e}");
            return;
        }
    };
    st.set_ed_current(false);
    st.set_ed_choice(-1);
    st.set_ed_level(-1);
    st.set_ed_notice("".into());
    st.set_ed_stale(false);
    st.set_pick_query("".into());
    st.set_sub_open(false);
    st.set_confirm_delete(false);
    clear_errors(&st);
    let Some(loaded) = load(&st, &profile, kind, id) else {
        // The item vanished (deleted elsewhere): just show the current lists.
        st.set_ed_kind(EditKind::None);
        crate::app::refresh_current(app, ctx);
        return;
    };
    let new = id.is_empty() && kind != EditKind::Identity;
    st.set_ed_new(new);
    st.set_ed_title(title(kind, new, lang).into());
    let context = if feeds_drafts(kind) && !new {
        lang.pick(
            "Rascunhos de currículo que usam este item vão pedir uma nova revisão.",
            "Resume drafts that use this item will need a new review.",
        )
    } else {
        lang.pick("Versões de currículo já aprovadas não mudam.", "Resume versions already approved do not change.")
    };
    st.set_ed_context(context.into());
    set_delete_texts(&st, kind, &loaded.name, lang);
    {
        let mut e = ed.borrow_mut();
        *e = Editor {
            kind: Some(kind),
            id: (!id.is_empty()).then(|| id.to_owned()),
            revision: loaded.revision,
            options: loaded.options,
            selected: loaded.selected,
        };
        show_picks(app, lang, &e);
    }
    update_duration(app, lang, ctx.today());
    st.set_ed_kind(kind);
}

fn set_delete_texts(st: &ProfileState, kind: EditKind, name: &str, lang: Lang) {
    let (pt, en) = match kind {
        EditKind::Experience => ("Excluir experiência?", "Delete experience?"),
        EditKind::Education => ("Excluir formação?", "Delete education?"),
        EditKind::Project => ("Excluir projeto?", "Delete project?"),
        EditKind::Skill => ("Excluir competência?", "Delete skill?"),
        EditKind::Link => ("Excluir link?", "Delete link?"),
        EditKind::Language => ("Excluir idioma?", "Delete language?"),
        EditKind::Certification => ("Excluir certificação?", "Delete certification?"),
        _ => ("Excluir trabalho voluntário?", "Delete volunteer work?"),
    };
    st.set_delete_title(lang.pick(pt, en).into());
    let mut text = match lang {
        Lang::PtBr => format!(
            "“{name}” sai do perfil. Rascunhos de currículo que usam este item vão pedir uma nova revisão; versões já aprovadas não mudam."
        ),
        Lang::EnUs => format!(
            "“{name}” leaves the profile. Resume drafts that use this item will need a new review; approved versions do not change."
        ),
    };
    if kind == EditKind::Skill {
        text.push(' ');
        text.push_str(lang.pick(
            "O vínculo com experiências e projetos também é removido.",
            "Its links to experiences and projects are removed too.",
        ));
    }
    st.set_delete_text(text.into());
}

/// Hint under the experience dates: "Duração: 3 anos e 10 meses".
fn update_duration(app: &AppWindow, lang: Lang, today: chrono::NaiveDate) {
    let st = app.global::<ProfileState>();
    let text = (|| {
        if st.get_ed_kind() != EditKind::Experience && st.get_ed_kind() != EditKind::None {
            return None;
        }
        let start = format::parse_month(&slot(&st, 3), lang)?;
        let current = st.get_ed_current();
        let end = if current { None } else { Some(format::parse_month(&slot(&st, 4), lang)?) };
        if end.is_some_and(|e| e < start) {
            return None;
        }
        let exp = scratch_experience(start, end, current);
        let d = format::duration_text(experience_duration(&exp, today), lang);
        (!d.is_empty()).then(|| format!("{} {d}", lang.pick("Duração:", "Duration:")))
    })();
    st.set_ed_duration(text.unwrap_or_default().into());
}

fn scratch_experience(start: YearMonth, end: Option<YearMonth>, current: bool) -> Experience {
    Experience {
        id: String::new(),
        role: String::new(),
        org: String::new(),
        location: None,
        start,
        end,
        current,
        bullets: Vec::new(),
        skill_ids: Vec::new(),
        revision: 0,
    }
}

// ------------------------------------------------------------------ multi-select

fn toggle(ed: &mut Editor, id: &str) {
    if let Some(i) = ed.selected.iter().position(|s| s == id) {
        ed.selected.remove(i);
    } else {
        ed.selected.push(id.to_owned());
    }
}

/// Options matching the query (all of them for an empty query).
fn matches<'a>(ed: &'a Editor, query: &str) -> Vec<&'a PickOption> {
    let q = query.trim().to_lowercase();
    ed.options.iter().filter(|o| q.is_empty() || o.terms.contains(&q)).collect()
}

/// Publishes the filtered options and the helper line under the search.
fn show_picks(app: &AppWindow, lang: Lang, ed: &Editor) {
    let st = app.global::<ProfileState>();
    let query = st.get_pick_query().to_string();
    let visible = matches(ed, &query);
    let items: Vec<PickItem> = visible
        .iter()
        .map(|o| PickItem { id: o.id.clone().into(), label: o.label.clone().into(), on: ed.selected.contains(&o.id) })
        .collect();
    let skills = ed.kind != Some(EditKind::Skill);
    let first = visible.iter().find(|o| !ed.selected.contains(&o.id));
    st.set_pick_helper(helper(lang, skills, query.trim(), visible.len(), first.map(|o| o.label.as_str())).into());
    st.set_pick_on_count(ed.selected.len() as i32);
    let (on, off): (Vec<PickItem>, Vec<PickItem>) = items.into_iter().partition(|i| i.on);
    st.set_picks_on(ModelRc::new(VecModel::from(on)));
    st.set_picks_off(ModelRc::new(VecModel::from(off)));
}

/// Helper line of the ping-pong search.
fn helper(lang: Lang, skills: bool, query: &str, results: usize, first_unmarked: Option<&str>) -> String {
    let n = results as i64;
    if query.is_empty() {
        return if skills {
            lang.pick(
                "Enter ou um clique marcam a competência e trazem você de volta para a busca, já limpa.",
                "Enter or a click marks the skill and brings you back to the search, already cleared.",
            )
        } else {
            lang.pick(
                "Enter ou um clique marcam o item e trazem você de volta para a busca, já limpa.",
                "Enter or a click marks the item and brings you back to the search, already cleared.",
            )
        }
        .to_owned();
    }
    if n == 0 {
        let mut t = match lang {
            Lang::PtBr => format!("Nenhum resultado para “{query}”."),
            Lang::EnUs => format!("No results for “{query}”."),
        };
        if skills {
            t.push(' ');
            t.push_str(lang.pick("Crie com + Nova competência.", "Create it with + New skill."));
        }
        return t;
    }
    let count = match lang {
        Lang::PtBr => format!("{n} {}", crate::i18n::plural(n, "resultado", "resultados")),
        Lang::EnUs => format!("{n} {}", crate::i18n::plural(n, "result", "results")),
    };
    match (first_unmarked, lang) {
        (Some(f), Lang::PtBr) => format!("{count}. Enter marca {f}."),
        (Some(f), Lang::EnUs) => format!("{count}. Enter marks {f}."),
        (None, _) => format!("{count}, {}", lang.pick("todos já marcados.", "all already marked.")),
    }
}

/// Enter in the search: marks the first unmarked result, clears the search.
fn pick_enter(app: &AppWindow, lang: Lang, ed: &Shared) {
    let st = app.global::<ProfileState>();
    let query = st.get_pick_query().to_string();
    if query.trim().is_empty() {
        return;
    }
    let first = {
        let e = ed.borrow();
        matches(&e, &query).into_iter().find(|o| !e.selected.contains(&o.id)).map(|o| o.id.clone())
    };
    let Some(id) = first else { return };
    ed.borrow_mut().selected.push(id);
    st.set_pick_query("".into());
    show_picks(app, lang, &ed.borrow());
}

// ------------------------------------------------------------------ Nova competência

fn open_sub(app: &AppWindow, lang: Lang, ed: &Editor) {
    let st = app.global::<ProfileState>();
    st.set_sub_name(st.get_pick_query().trim().into());
    st.set_sub_aliases("".into());
    st.set_sub_error("".into());
    st.set_sub_context(
        if ed.kind == Some(EditKind::Project) {
            lang.pick("Ela entra no seu perfil e já fica marcada neste projeto.", "It joins your profile, already marked in this project.")
        } else {
            lang.pick("Ela entra no seu perfil e já fica marcada nesta experiência.", "It joins your profile, already marked in this experience.")
        }
        .into(),
    );
    st.set_sub_open(true);
}

/// "Criar e marcar": the skill is created at once (it stays even if the form below is
/// cancelled) and marked in the item being edited.
fn sub_save(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared) {
    let st = app.global::<ProfileState>();
    let lang = ctx.lang();
    let name = st.get_sub_name().trim().to_owned();
    if name.is_empty() {
        st.set_sub_error(required_text(lang).into());
        return;
    }
    let aliases = format::split_aliases(&st.get_sub_aliases());
    let input = SkillInput { name, aliases: aliases.clone(), experience_ids: Vec::new(), project_ids: Vec::new() };
    match ctx.store.add_skill(input) {
        Ok(skill) => {
            {
                let mut e = ed.borrow_mut();
                let terms = std::iter::once(&skill.name).chain(&skill.aliases).map(|n| n.to_lowercase()).collect::<Vec<_>>().join("\n");
                e.options.push(PickOption { id: skill.id.clone(), label: skill.name.clone(), terms });
                e.selected.push(skill.id);
            }
            st.set_pick_query("".into());
            show_picks(app, lang, &ed.borrow());
            st.set_sub_open(false);
            crate::app::refresh_current(app, ctx);
        }
        Err(CoreError::NameTaken { existing_name, .. }) => st.set_sub_error(
            match lang {
                Lang::PtBr => format!("Já existe a competência {existing_name}. Marque-a na lista."),
                Lang::EnUs => format!("The skill {existing_name} already exists. Mark it in the list."),
            }
            .into(),
        ),
        Err(e) => {
            eprintln!("profile: could not create the skill: {e}");
            st.set_sub_error(
                lang.pick("Não foi possível criar a competência. Tente de novo.", "Could not create the skill. Try again.").into(),
            );
        }
    }
}

// ------------------------------------------------------------------ saving

fn required_text(lang: Lang) -> &'static str {
    lang.pick("Preencha este campo.", "Fill in this field.")
}

/// Required slots of each kind.
fn required_slots(kind: EditKind) -> &'static [usize] {
    match kind {
        EditKind::Experience => &[0, 1, 3],
        EditKind::Education => &[0, 1],
        EditKind::Link => &[0, 1],
        _ => &[0],
    }
}

/// Slot of a core validation field.
fn slot_of(kind: EditKind, field: &str) -> Option<usize> {
    Some(match (kind, field) {
        (EditKind::Experience, "org") | (EditKind::Education, "institution") | (EditKind::Link, "url") => 1,
        (EditKind::Experience, "start") => 3,
        (EditKind::Experience, "end") => 4,
        (EditKind::Skill, "aliases") => 1,
        (_, "display_name" | "role" | "name" | "course" | "title") => 0,
        _ => return None,
    })
}

/// Checks the form; returns the per-slot errors (all empty = valid).
fn education_level(st: &ProfileState) -> Option<EducationLevel> {
    format::at_index(&format::EDUCATION_LEVELS, st.get_ed_level())
}

fn validate(st: &ProfileState, kind: EditKind, lang: Lang) -> Vec<String> {
    let mut errors = vec![String::new(); SLOTS];
    for &i in required_slots(kind) {
        if slot(st, i).is_empty() {
            errors[i] = required_text(lang).to_owned();
        }
    }
    if kind == EditKind::Education && education_level(st) == Some(EducationLevel::Other) && slot(st, 4).is_empty() {
        errors[4] = required_text(lang).to_owned();
    }
    let year_error = lang.pick("Use um ano com 4 dígitos, por exemplo 2018.", "Use a 4-digit year, for example 2018.");
    let year_slots: &[usize] = match kind {
        EditKind::Education => &[2, 3],
        EditKind::Certification => &[2],
        _ => &[],
    };
    for &i in year_slots {
        if format::parse_year(&slot(st, i)).is_err() {
            errors[i] = year_error.to_owned();
        }
    }
    if kind == EditKind::Identity && !crate::mask::is_valid_phone(&slot(st, 3)) {
        errors[3] = lang
            .pick("Número incompleto. Use o DDD e 8 ou 9 dígitos.", "Incomplete number. Use the area code and 8 or 9 digits.")
            .to_owned();
    }
    if kind == EditKind::Experience {
        let bad = lang.pick("Data inválida. Use o formato mm/aaaa.", "Invalid date. Use the format mm/yyyy.");
        let start = slot(st, 3);
        let start_ym = format::parse_month(&start, lang);
        if !start.is_empty() && start_ym.is_none() {
            errors[3] = bad.to_owned();
        }
        let end = slot(st, 4);
        if !st.get_ed_current() && !end.is_empty() {
            match format::parse_month(&end, lang) {
                None => errors[4] = bad.to_owned(),
                Some(e) if start_ym.is_some_and(|s| e < s) => {
                    errors[4] = lang.pick("O fim não pode ser antes do início.", "The end cannot be before the start.").to_owned();
                }
                Some(_) => {}
            }
        }
    }
    errors
}

/// Ids selected in the multi-select, in the options order, with an optional prefix filter.
fn selected_ids(ed: &Editor, prefix: &str) -> Vec<String> {
    ed.options
        .iter()
        .filter(|o| ed.selected.contains(&o.id))
        .filter_map(|o| o.id.strip_prefix(prefix).map(str::to_owned))
        .collect()
}

/// Calls the core for the open form.
fn write(st: &ProfileState, ctx: &AppCtx, ed: &Editor, kind: EditKind) -> Result<(), CoreError> {
    let store = &ctx.store;
    let lang = ctx.lang();
    let (id, rev) = (ed.id.as_deref(), ed.revision);
    let v = |i| slot(st, i);
    let year = |i| format::parse_year(&slot(st, i)).ok().flatten();
    match kind {
        EditKind::Identity => {
            let input = IdentityInput { display_name: v(0), headline: opt(v(1)), email: opt(v(2)), phone: opt(v(3)), location: opt(v(4)) };
            store.update_identity(input, rev).map(drop)
        }
        EditKind::Experience => {
            let current = st.get_ed_current();
            let input = ExperienceInput {
                role: v(0),
                org: v(1),
                location: opt(v(2)),
                start: format::parse_month(&v(3), lang),
                end: if current { None } else { format::parse_month(&v(4), lang) },
                current,
                bullets: format::split_lines(&st.get_f5()),
                skill_ids: selected_ids(ed, ""),
            };
            match id {
                Some(id) => store.update_experience(id, input, rev).map(drop),
                None => store.add_experience(input).map(drop),
            }
        }
        EditKind::Education => {
            let input = EducationInput {
                course: v(0),
                institution: v(1),
                start_year: year(2),
                end_year: year(3),
                status: format::at_index(&format::EDUCATION_STATUSES, st.get_ed_choice()),
                level: education_level(st),
                level_other: opt(slot(st, 4)),
            };
            match id {
                Some(id) => store.update_education(id, input, rev).map(drop),
                None => store.add_education(input).map(drop),
            }
        }
        EditKind::Project => {
            let input = ProjectInput {
                name: v(0),
                context: opt(v(1)),
                period: opt(v(2)),
                description: opt(v(3)),
                link: opt(v(4)),
                skill_ids: selected_ids(ed, ""),
            };
            match id {
                Some(id) => store.update_project(id, input, rev).map(drop),
                None => store.add_project(input).map(drop),
            }
        }
        EditKind::Skill => {
            let input = SkillInput {
                name: v(0),
                aliases: format::split_aliases(&v(1)),
                experience_ids: selected_ids(ed, "e:"),
                project_ids: selected_ids(ed, "p:"),
            };
            // The saved skill stays visible: show the tab it now belongs to.
            let without = input.experience_ids.is_empty() && input.project_ids.is_empty();
            let saved = match id {
                Some(id) => store.update_skill(id, input, rev).map(drop),
                None => store.add_skill(input).map(drop),
            };
            if saved.is_ok() {
                st.set_skill_filter(i32::from(without));
            }
            saved
        }
        EditKind::Link => {
            let link_type = format::at_index(&format::LINK_TYPES, st.get_ed_choice()).unwrap_or(format::LINK_TYPES[0]);
            let input = LinkInput { link_type, title: v(0), url: v(1), note: opt(v(2)) };
            match id {
                Some(id) => store.update_link(id, input, rev).map(drop),
                None => store.add_link(input).map(drop),
            }
        }
        EditKind::Language => {
            let input = LanguageInput { name: v(0), level: format::at_index(&format::LANGUAGE_LEVELS, st.get_ed_choice()) };
            match id {
                Some(id) => store.update_language(id, input, rev).map(drop),
                None => store.add_language(input).map(drop),
            }
        }
        EditKind::Certification => {
            let input = CertificationInput { name: v(0), issuer: opt(v(1)), year: year(2), url: opt(v(3)) };
            match id {
                Some(id) => store.update_certification(id, input, rev).map(drop),
                None => store.add_certification(input).map(drop),
            }
        }
        _ => {
            let input = VolunteerInput { role: v(0), org: opt(v(1)), period: opt(v(2)) };
            match id {
                Some(id) => store.update_volunteer(id, input, rev).map(drop),
                None => store.add_volunteer(input).map(drop),
            }
        }
    }
}

/// Validates and saves the open form; true when it was saved (the form then closes).
pub(super) fn save(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared) -> bool {
    let st = app.global::<ProfileState>();
    let lang = ctx.lang();
    let Some(kind) = ed.borrow().kind else { return false };
    let errors = validate(&st, kind, lang);
    if errors.iter().any(|e| !e.is_empty()) {
        st.set_errors(ModelRc::new(VecModel::from(errors.into_iter().map(SharedString::from).collect::<Vec<_>>())));
        return false;
    }
    let result = write(&st, ctx, &ed.borrow(), kind);
    match result {
        Ok(()) => {
            close(app, ctx);
            true
        }
        Err(e) => {
            show_error(&st, kind, e, lang);
            false
        }
    }
}

fn close(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ProfileState>();
    st.set_confirm_delete(false);
    st.set_sub_open(false);
    st.set_ed_kind(EditKind::None);
    crate::app::refresh_current(app, ctx);
}

/// Shows a core error: field errors under the field, the rest in the drawer's notice.
fn show_error(st: &ProfileState, kind: EditKind, err: CoreError, lang: Lang) {
    let set_slot = |i: usize, text: String| {
        let errors = st.get_errors();
        if i < errors.row_count() {
            errors.set_row_data(i, text.into());
        }
    };
    match err {
        CoreError::Validation { code, field: Some(field) } if slot_of(kind, field).is_some() => {
            let i = slot_of(kind, field).unwrap_or(0);
            let text = match (code, field) {
                (Code::RequiredField, _) => required_text(lang),
                (_, "end") => lang.pick("O fim não pode ser antes do início.", "The end cannot be before the start."),
                _ => lang.pick("Valor inválido.", "Invalid value."),
            };
            set_slot(i, text.to_owned());
        }
        CoreError::NameTaken { name, existing_name, .. } => {
            let i = if name.trim().eq_ignore_ascii_case(slot(st, 0).trim()) { 0 } else { 1 };
            set_slot(
                i,
                match lang {
                    Lang::PtBr => format!("“{name}” já é usado pela competência {existing_name}."),
                    Lang::EnUs => format!("“{name}” is already used by the skill {existing_name}."),
                },
            );
        }
        CoreError::Conflict { .. } => {
            st.set_ed_notice(
                lang.pick(
                    "Este item mudou enquanto você editava, por exemplo por um agente. Carregue a versão atual para continuar; o que você digitou será descartado.",
                    "This item changed while you were editing, for example by an agent. Load the current version to continue; what you typed will be discarded.",
                )
                .into(),
            );
            st.set_ed_stale(true);
        }
        CoreError::NotFound { .. } => st.set_ed_notice(
            lang.pick(
                "Este item ou uma competência marcada não existe mais. Ele pode ter sido excluído em outro lugar.",
                "This item or a marked skill no longer exists. It may have been deleted elsewhere.",
            )
            .into(),
        ),
        other => {
            eprintln!("profile: could not save: {other}");
            st.set_ed_notice(lang.pick("Algo deu errado ao salvar. Tente de novo.", "Something went wrong while saving. Try again.").into());
        }
    }
}

// ------------------------------------------------------------------ deleting

fn delete(app: &AppWindow, ctx: &Rc<AppCtx>, ed: &Shared) {
    let st = app.global::<ProfileState>();
    let (kind, id) = {
        let e = ed.borrow();
        (e.kind, e.id.clone())
    };
    let (Some(kind), Some(id)) = (kind, id) else { return };
    if kind == EditKind::Identity || id == IDENTITY_ID {
        return;
    }
    match ctx.store.delete_profile_item(&SourceRef::new(item_kind(kind), id)) {
        Ok(()) | Err(CoreError::NotFound { .. }) => close(app, ctx),
        Err(e) => {
            eprintln!("profile: could not delete: {e}");
            st.set_confirm_delete(false);
            st.set_ed_notice(
                ctx.lang().pick("Não foi possível excluir. Tente de novo.", "Could not delete. Try again.").into(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_pong_helper() {
        let l = Lang::PtBr;
        assert!(helper(l, true, "", 0, None).starts_with("Enter ou um clique marcam a competência"));
        assert_eq!(helper(l, true, "rea", 2, Some("React")), "2 resultados. Enter marca React.");
        assert_eq!(helper(l, false, "x", 1, None), "1 resultado, todos já marcados.");
        assert_eq!(helper(l, true, "zz", 0, None), "Nenhum resultado para “zz”. Crie com + Nova competência.");
        assert_eq!(helper(Lang::EnUs, false, "zz", 0, None), "No results for “zz”.");
    }

    #[test]
    fn selection_and_matching() {
        let opt = |id: &str, label: &str, terms: &str| PickOption { id: id.into(), label: label.into(), terms: terms.into() };
        let mut ed = Editor {
            options: vec![opt("e:1", "Dev · Vela", "dev · vela"), opt("p:2", "Lib", "lib"), opt("s", "React", "react\nreactjs")],
            ..Default::default()
        };
        toggle(&mut ed, "p:2");
        toggle(&mut ed, "e:1");
        assert_eq!(selected_ids(&ed, "e:"), vec!["1"]);
        assert_eq!(selected_ids(&ed, "p:"), vec!["2"]);
        toggle(&mut ed, "e:1");
        assert!(selected_ids(&ed, "e:").is_empty());
        assert_eq!(matches(&ed, "JS").len(), 1);
        assert_eq!(matches(&ed, "").len(), 3);
        assert_eq!(slot_of(EditKind::Experience, "start"), Some(3));
        assert_eq!(slot_of(EditKind::Link, "url"), Some(1));
        assert_eq!(slot_of(EditKind::Volunteer, "role"), Some(0));
    }
}
