//! Montagem de currículo (docs/planning/interface/10-montagem-de-curriculo.md).
//!
//! The person chooses profile items, their order and per-version texts. The working copy
//! lives in a [`Session`] (UI thread only) and is turned into a core `DraftContent` for the
//! live views (requirements, pilot suggestions, preview) and for saving. Nav params:
//! `application-id` alone → new version; `revision-id` → edit that draft.

pub mod text;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use apply_nook_core::profile::{Profile, ProfileItemKind, SourceRef};
use apply_nook_core::resumes::assist::{ComparisonUnavailable, RequirementView, RequirementsView, SuggestionsView};
use apply_nook_core::resumes::content::profile_text;
use apply_nook_core::resumes::{ContactSelection, DraftContent, DraftInput, DraftItem, DraftSection, ResumeSection};
use apply_nook_core::{ats::SelectionStatus, Lang as DocLang, Origin};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::Lang;
use crate::{
    AppWindow, BuilderChip, BuilderContact, BuilderItem, BuilderReq, BuilderSection, BuilderState, Nav, NavParams,
    Page, PreviewEntry, PreviewLine, PreviewSection,
};
use text::{section_from_index, section_index};

/// Working copy of the montagem.
struct Session {
    application_id: String,
    /// Saved revision being edited (id, optimistic version); `None` for a new version.
    revision: Option<(String, i64)>,
    number: u32,
    lang: DocLang,
    section_order: Vec<ResumeSection>,
    /// Display order of every profile item per (non-skill) section, selected or not.
    order: HashMap<ResumeSection, Vec<String>>,
    selected: HashSet<SourceRef>,
    adjusted: HashMap<SourceRef, String>,
    contact: ContactSelection,
    ignored: Vec<SourceRef>,
    /// Sections the montagem does not show (certifications, volunteer), kept as they are.
    extra: Vec<DraftSection>,
    /// Job-cited skill ids (first mention first) from the last comparison.
    job_skills: Vec<String>,
    /// What was saved (or proposed): detects unsaved changes.
    baseline: (DraftContent, DocLang),
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static MODELS: Models = Models::new();
}

/// Models kept for the whole run so rows are updated in place (focus survives a toggle).
struct Models {
    contact: Rc<VecModel<BuilderContact>>,
    sections: Rc<VecModel<BuilderSection>>,
    items: [Rc<VecModel<BuilderItem>>; 5],
    chips: Rc<VecModel<BuilderChip>>,
    req_gaps: Rc<VecModel<BuilderReq>>,
    req_strengths: Rc<VecModel<BuilderReq>>,
}

impl Models {
    fn new() -> Self {
        Models {
            contact: Rc::new(VecModel::default()),
            sections: Rc::new(VecModel::default()),
            items: std::array::from_fn(|_| Rc::new(VecModel::default())),
            chips: Rc::new(VecModel::default()),
            req_gaps: Rc::new(VecModel::default()),
            req_strengths: Rc::new(VecModel::default()),
        }
    }
}

/// Replaces the rows of `model`, touching only the rows that changed when the length is the same.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

impl Session {
    /// Builds the working copy from saved/proposed content.
    fn new(application_id: String, revision: Option<(String, i64)>, number: u32, lang: DocLang, content: DraftContent, ignored: Vec<SourceRef>, profile: &Profile) -> Self {
        let mut s = Session {
            application_id,
            revision,
            number,
            lang,
            section_order: Vec::new(),
            order: HashMap::new(),
            selected: HashSet::new(),
            adjusted: HashMap::new(),
            contact: content.contact.clone(),
            ignored,
            extra: Vec::new(),
            job_skills: Vec::new(),
            baseline: (content.clone(), lang),
        };
        for sec in &content.sections {
            if section_index(sec.kind) < 0 {
                s.extra.push(sec.clone());
                continue;
            }
            if !s.section_order.contains(&sec.kind) {
                s.section_order.push(sec.kind);
            }
            let ids = s.order.entry(sec.kind).or_default();
            for item in &sec.items {
                ids.push(item.source.id.clone());
                s.selected.insert(item.source.clone());
                if let Some(t) = &item.adjusted_text {
                    s.adjusted.insert(item.source.clone(), t.clone());
                }
            }
        }
        for k in ResumeSection::DEFAULT_ORDER {
            if !s.section_order.contains(&k) {
                s.section_order.push(k);
            }
        }
        s.reconcile(profile);
        s
    }

    /// Follows profile changes: drops deleted items, appends new ones.
    fn reconcile(&mut self, profile: &Profile) {
        for k in ResumeSection::DEFAULT_ORDER {
            let all = text::profile_ids(profile, k);
            let ids = self.order.entry(k).or_default();
            ids.retain(|id| all.contains(id));
            for id in all {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        self.selected.retain(|s| profile.revision_of(s).is_some());
        self.adjusted.retain(|s, _| profile.revision_of(s).is_some());
        self.contact.link_ids.retain(|id| profile.links.iter().any(|l| &l.id == id));
    }

    /// Skill ids in display (and resume) order: job-cited first, then the profile order.
    fn skill_order(&self, profile: &Profile) -> Vec<String> {
        let mut out: Vec<String> = self.job_skills.iter().filter(|id| profile.skill(id).is_some()).cloned().collect();
        for s in &profile.skills {
            if !out.contains(&s.id) {
                out.push(s.id.clone());
            }
        }
        out
    }

    fn ids_in(&self, k: ResumeSection, profile: &Profile) -> Vec<String> {
        if k == ResumeSection::Skills {
            self.skill_order(profile)
        } else {
            self.order.get(&k).cloned().unwrap_or_default()
        }
    }

    fn is_selected(&self, kind: ProfileItemKind, id: &str) -> bool {
        self.selected.contains(&SourceRef::new(kind, id))
    }

    /// Core content in the current order.
    fn content(&self, profile: &Profile) -> DraftContent {
        let mut sections: Vec<DraftSection> = self
            .section_order
            .iter()
            .map(|&k| DraftSection {
                kind: k,
                items: self
                    .ids_in(k, profile)
                    .into_iter()
                    .filter(|id| self.is_selected(k.item_kind(), id))
                    .map(|id| {
                        let mut item = DraftItem::new(k.item_kind(), id);
                        item.adjusted_text = self.adjusted.get(&item.source).cloned();
                        item
                    })
                    .collect(),
            })
            .collect();
        sections.extend(self.extra.iter().cloned());
        DraftContent { contact: self.contact.clone(), sections }
    }

    fn input(&self, profile: &Profile) -> DraftInput {
        DraftInput { content: self.content(profile), lang: Some(self.lang), ignored_suggestions: self.ignored.clone() }
    }

    fn is_dirty(&self, profile: &Profile) -> bool {
        let c = self.content(profile);
        (c, self.lang) != self.baseline
    }

    fn toggle(&mut self, source: SourceRef) {
        if !self.selected.remove(&source) {
            self.selected.insert(source);
        }
    }
}

fn with_session<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSION.with(|s| s.borrow_mut().as_mut().map(f))
}

/// Registers the callbacks of `BuilderState`.
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<BuilderState>();
    MODELS.with(|m| {
        st.set_contact(ModelRc::from(m.contact.clone()));
        st.set_sections(ModelRc::from(m.sections.clone()));
        st.set_chips(ModelRc::from(m.chips.clone()));
        st.set_req_gaps(ModelRc::from(m.req_gaps.clone()));
        st.set_req_strengths(ModelRc::from(m.req_strengths.clone()));
    });

    // Callback that mutates the session, clears the save error and re-renders.
    macro_rules! on_edit {
        ($setter:ident, |$s:ident, $profile:ident $(, $arg:ident : $t:ty)*| $body:block) => {{
            let weak = app.as_weak();
            let ctx = ctx.clone();
            st.$setter(move |$($arg: $t),*| {
                let Some(app) = weak.upgrade() else { return };
                let Ok($profile) = ctx.store.get_profile() else { return };
                with_session(|$s| $body);
                app.global::<BuilderState>().set_save_error("".into());
                render(&app, &ctx);
            });
        }};
    }

    on_edit!(on_lang_changed, |s, _p, i: i32| {
        s.lang = if i == 1 { DocLang::EnUs } else { DocLang::PtBr };
    });
    on_edit!(on_toggle_contact, |s, _p, key: SharedString| {
        match key.as_str() {
            "email" => s.contact.email = !s.contact.email,
            "phone" => s.contact.phone = !s.contact.phone,
            "location" => s.contact.location = !s.contact.location,
            link => {
                let link = link.trim_start_matches("link:").to_string();
                if let Some(pos) = s.contact.link_ids.iter().position(|l| *l == link) {
                    s.contact.link_ids.remove(pos);
                } else {
                    // keep the profile order of the links
                    let order: Vec<String> = _p.links.iter().map(|l| l.id.clone()).collect();
                    s.contact.link_ids.push(link);
                    s.contact.link_ids.sort_by_key(|id| order.iter().position(|x| x == id));
                }
            }
        }
    });
    on_edit!(on_toggle_item, |s, _p, kind: i32, id: SharedString| {
        if let Some(k) = section_from_index(kind) {
            s.toggle(SourceRef::new(k.item_kind(), id.as_str()));
        }
    });
    on_edit!(on_toggle_skill, |s, _p, id: SharedString| {
        s.toggle(SourceRef::new(ProfileItemKind::Skill, id.as_str()));
    });
    on_edit!(on_move_item, |s, _p, kind: i32, id: SharedString, delta: i32| {
        if let Some(ids) = section_from_index(kind).and_then(|k| s.order.get_mut(&k)) {
            move_in(ids, |x| x == id.as_str(), delta);
        }
    });
    on_edit!(on_move_section, |s, _p, kind: i32, delta: i32| {
        if let Some(k) = section_from_index(kind) {
            move_in(&mut s.section_order, |x| *x == k, delta);
        }
    });
    on_edit!(on_ignore_suggestion, |s, _p, kind: i32, id: SharedString| {
        if let Some(k) = section_from_index(kind) {
            let source = SourceRef::new(k.item_kind(), id.as_str());
            if !s.ignored.contains(&source) {
                s.ignored.push(source);
            }
        }
    });
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_toggle_open(move |kind, id| {
            let Some(app) = weak.upgrade() else { return };
            toggle_open(&app, &ctx, kind, id.as_str());
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_text_edited(move |t| {
            let Some(app) = weak.upgrade() else { return };
            let st = app.global::<BuilderState>();
            let Some(k) = section_from_index(st.get_open_kind()) else { return };
            let source = SourceRef::new(k.item_kind(), st.get_open_id().as_str());
            let Ok(profile) = ctx.store.get_profile() else { return };
            let base = profile_text(&profile, &source).unwrap_or_default();
            with_session(|s| {
                if t.trim() == base.trim() {
                    s.adjusted.remove(&source);
                } else {
                    s.adjusted.insert(source.clone(), t.to_string());
                }
            });
            render(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_restore_text(move || {
            let Some(app) = weak.upgrade() else { return };
            let st = app.global::<BuilderState>();
            let Some(k) = section_from_index(st.get_open_kind()) else { return };
            let source = SourceRef::new(k.item_kind(), st.get_open_id().as_str());
            let Ok(profile) = ctx.store.get_profile() else { return };
            with_session(|s| s.adjusted.remove(&source));
            st.set_edit_text(profile_text(&profile, &source).unwrap_or_default().into());
            render(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_include_suggestions(move || {
            let Some(app) = weak.upgrade() else { return };
            include_suggestions(&ctx);
            render(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_skill_query_edited(move |_| {
            if let Some(app) = weak.upgrade() {
                render(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_skill_enter(move || {
            let Some(app) = weak.upgrade() else { return false };
            let marked = skill_enter(&app, &ctx);
            if marked {
                render(&app, &ctx);
            }
            marked
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_fix_requirement(move |index| {
            let Some(app) = weak.upgrade() else { return };
            fix_requirement(&ctx, index);
            render(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_confirm_job_lang(move |i| {
            let Some(app) = weak.upgrade() else { return };
            confirm_job_lang(&app, &ctx, i);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_save(move || {
            let Some(app) = weak.upgrade() else { return };
            save(&app, &ctx);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_cancel(move || {
            let Some(app) = weak.upgrade() else { return };
            let dirty = ctx
                .store
                .get_profile()
                .ok()
                .and_then(|p| SESSION.with(|s| s.borrow().as_ref().map(|s| s.is_dirty(&p))))
                .unwrap_or(false);
            if dirty {
                app.global::<BuilderState>().set_confirm_cancel(true);
            } else {
                leave(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_discard(move || {
            if let Some(app) = weak.upgrade() {
                leave(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_go_review(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some((app_id, rev)) = with_session(|s| (s.application_id.clone(), s.revision.clone())) else { return };
            if let Some((rev_id, _)) = rev {
                let params = NavParams { application_id: app_id.into(), revision_id: rev_id.into(), ..Default::default() };
                crate::nav::go(&app, &ctx, Page::Review, params, true);
            }
        });
    }
}

/// Moves the element matching `is` by `delta` positions (no-op at the ends).
fn move_in<T>(v: &mut [T], is: impl Fn(&T) -> bool, delta: i32) {
    let Some(i) = v.iter().position(is) else { return };
    let j = i as i64 + delta as i64;
    if j >= 0 && (j as usize) < v.len() {
        v.swap(i, j as usize);
    }
}

/// Back to the application detail (the page the montagem was opened from).
fn leave(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let app_id = with_session(|s| s.application_id.clone()).unwrap_or_default();
    let came_from_detail = matches!(ctx.history.borrow().last(), Some((Page::Detail, p)) if p.application_id == app_id.as_str());
    if came_from_detail {
        crate::nav::back(app, ctx);
    } else {
        let params = NavParams { application_id: app_id.into(), ..Default::default() };
        crate::nav::go(app, ctx, Page::Detail, params, true);
    }
}

/// Opens or closes the "Ajustar o texto" editor of an item (one at a time).
fn toggle_open(app: &AppWindow, ctx: &Rc<AppCtx>, kind: i32, id: &str) {
    let st = app.global::<BuilderState>();
    if st.get_open_kind() == kind && st.get_open_id() == id {
        st.set_open_id("".into());
        st.set_open_kind(-1);
        return;
    }
    let Some(k) = section_from_index(kind) else { return };
    let Ok(profile) = ctx.store.get_profile() else { return };
    let source = SourceRef::new(k.item_kind(), id);
    let current = with_session(|s| s.adjusted.get(&source).cloned())
        .flatten()
        .or_else(|| profile_text(&profile, &source))
        .unwrap_or_default();
    st.set_edit_text(current.into());
    st.set_open_kind(kind);
    st.set_open_id(id.into());
}

/// "Incluir sugestões": selects every pending suggested item and job skill.
fn include_suggestions(ctx: &Rc<AppCtx>) {
    let Ok(profile) = ctx.store.get_profile() else { return };
    let Some((app_id, content, lang, ignored)) =
        with_session(|s| (s.application_id.clone(), s.content(&profile), s.lang, s.ignored.clone()))
    else {
        return;
    };
    let Ok(SuggestionsView::Available { skill_ids, items, .. }) = ctx.store.pilot_suggestions(&app_id, &content, lang, &ignored) else {
        return;
    };
    with_session(|s| {
        for it in items.into_iter().filter(|i| !i.selected && !i.ignored) {
            s.selected.insert(it.source);
        }
        for id in skill_ids {
            let src = SourceRef::new(ProfileItemKind::Skill, id);
            if !s.ignored.contains(&src) {
                s.selected.insert(src);
            }
        }
    });
}

/// Enter in the skill search: marks the first match not yet in the resume.
fn skill_enter(app: &AppWindow, ctx: &Rc<AppCtx>) -> bool {
    let query = app.global::<BuilderState>().get_skill_query().to_string();
    if query.trim().is_empty() {
        return false;
    }
    let Ok(profile) = ctx.store.get_profile() else { return false };
    with_session(|s| {
        let first = s.skill_order(&profile).into_iter().find(|id| {
            let sk = profile.skill(id).expect("ordered from the profile");
            text::skill_matches(&sk.name, &sk.aliases, &query) && !s.is_selected(ProfileItemKind::Skill, id)
        });
        match first {
            Some(id) => {
                s.selected.insert(SourceRef::new(ProfileItemKind::Skill, id));
                true
            }
            None => false,
        }
    })
    .unwrap_or(false)
}

/// "Incluir na seleção" of a requirement.
fn fix_requirement(ctx: &Rc<AppCtx>, index: i32) {
    let Ok(profile) = ctx.store.get_profile() else { return };
    let Some((app_id, content, lang)) = with_session(|s| (s.application_id.clone(), s.content(&profile), s.lang)) else { return };
    if let Ok(RequirementsView::Available { requirements, .. }) = ctx.store.requirements_view(&app_id, &content, lang) {
        if let Some(r) = requirements.into_iter().nth(index as usize) {
            with_session(|s| s.selected.extend(r.include));
        }
    }
}

/// "A vaga está em português/inglês": confirms the description language.
fn confirm_job_lang(app: &AppWindow, ctx: &Rc<AppCtx>, i: i32) {
    let Some(app_id) = with_session(|s| s.application_id.clone()) else { return };
    let Ok(Some(desc)) = ctx.store.current_description(&app_id) else { return };
    let lang = if i == 1 { DocLang::EnUs } else { DocLang::PtBr };
    if ctx.store.confirm_description_language(&desc.id, lang, &Origin::Ui).is_ok() {
        crate::app::refresh_current(app, ctx);
    }
}

/// "Salvar rascunho": creates the new version or saves the edited draft.
fn save(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<BuilderState>();
    let lang = ctx.lang();
    let Ok(profile) = ctx.store.get_profile() else { return };
    let Some((app_id, revision, input)) = with_session(|s| (s.application_id.clone(), s.revision.clone(), s.input(&profile))) else {
        return;
    };
    if !input.content.has_experience_or_project() {
        st.set_save_error(lang.pick("Selecione pelo menos uma experiência ou um projeto.", "Select at least one experience or project.").into());
        return;
    }
    let content = input.content.clone();
    let doc_lang = input.lang.unwrap_or(DocLang::PtBr);
    let result = match &revision {
        None => ctx.store.create_resume_version(&app_id, input, &Origin::Ui).map(|r| (r, false)),
        Some((id, version)) => ctx.store.save_draft(id, Some(*version), input, &Origin::Ui).map(|o| (o.revision, o.approval_withdrawn)),
    };
    match result {
        Ok((rev, withdrawn)) => {
            with_session(|s| {
                s.revision = Some((rev.id.clone(), rev.version));
                s.number = rev.number;
                s.baseline = (content.clone(), doc_lang);
            });
            // Back from the review reopens this draft, not another new version.
            let nav = app.global::<Nav>();
            let mut params = nav.get_params();
            params.revision_id = rev.id.clone().into();
            nav.set_params(params);
            let n = content.item_count();
            st.set_saved_title(
                match lang {
                    Lang::PtBr => format!("Rascunho da versão {} salvo", rev.number),
                    Lang::EnUs => format!("Draft of version {} saved", rev.number),
                }
                .into(),
            );
            let mut msg = match lang {
                Lang::PtBr => format!(
                    "{n} {} do perfil {} com a referência de origem. O rascunho aparece no detalhe da candidatura e precisa ser revisado e aprovado antes de gerar o PDF.",
                    crate::i18n::plural(n as i64, "item", "itens"),
                    crate::i18n::plural(n as i64, "foi salvo", "foram salvos"),
                ),
                Lang::EnUs => format!(
                    "{n} profile {} saved with a reference to the source. The draft shows in the application detail and must be reviewed and approved before generating the PDF.",
                    crate::i18n::plural(n as i64, "item was", "items were"),
                ),
            };
            if withdrawn {
                msg.push(' ');
                msg.push_str(lang.pick("A edição retirou a aprovação anterior desta versão.", "The edit withdrew the previous approval of this version."));
            }
            st.set_saved_text(msg.into());
            st.set_saved_open(true);
            crate::app::refresh_current(app, ctx);
        }
        Err(e) => {
            st.set_save_error(text::error_text(&e, lang).into());
            if matches!(e, apply_nook_core::CoreError::Conflict { .. }) {
                // reload the saved draft; the person checks it and tries again
                start(app, ctx);
            }
            crate::app::refresh_current(app, ctx);
        }
    }
}

/// Navigation into the montagem: starts a fresh working copy from the params.
pub fn enter(app: &AppWindow, ctx: &Rc<AppCtx>, _params: &NavParams) {
    let st = app.global::<BuilderState>();
    st.set_skill_query("".into());
    st.set_open_id("".into());
    st.set_open_kind(-1);
    st.set_edit_text("".into());
    st.set_side_tab(0);
    st.set_save_error("".into());
    st.set_saved_open(false);
    st.set_confirm_cancel(false);
    start(app, ctx);
    render(app, ctx);
}

/// Loads the session from the Nav params (new version or existing revision).
fn start(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let params = app.global::<Nav>().get_params();
    let session = load_session(ctx, params.application_id.as_str(), params.revision_id.as_str());
    let st = app.global::<BuilderState>();
    match session {
        Ok(s) => {
            st.set_ready(true);
            SESSION.with(|cell| *cell.borrow_mut() = Some(s));
        }
        Err(_) => {
            st.set_ready(false);
            st.set_load_error(
                ctx.lang()
                    .pick("Não foi possível abrir a montagem: a candidatura ou a versão não existe mais.", "Could not open the builder: the application or the version no longer exists.")
                    .into(),
            );
            SESSION.with(|cell| *cell.borrow_mut() = None);
        }
    }
}

fn load_session(ctx: &Rc<AppCtx>, application_id: &str, revision_id: &str) -> apply_nook_core::Result<Session> {
    let profile = ctx.store.get_profile()?;
    if !revision_id.is_empty() {
        let rev = ctx.store.get_revision(revision_id)?;
        return Ok(Session::new(rev.application_id.clone(), Some((rev.id.clone(), rev.version)), rev.number, rev.lang, rev.content, rev.ignored_suggestions, &profile));
    }
    let p = ctx.store.prepare_new_version(application_id)?;
    // The language of a new resume starts equal to the job's (03-curriculos-e-ats.md).
    let lang = p.description.as_ref().and_then(|d| d.lang).unwrap_or(p.lang);
    Ok(Session::new(application_id.to_string(), None, p.number, lang, p.content, Vec::new(), &profile))
}

/// Fills `BuilderState` (data changed elsewhere, language switch). Keeps the working copy.
pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    if SESSION.with(|s| s.borrow().is_none()) {
        start(app, ctx);
    }
    render(app, ctx);
}

/// Recomputes every view from the session and pushes it to the UI.
fn render(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<BuilderState>();
    let lang = ctx.lang();
    let Ok(profile) = ctx.store.get_profile() else { return };
    let Some(app_id) = with_session(|s| {
        s.reconcile(&profile);
        s.application_id.clone()
    }) else {
        return;
    };
    let Ok(application) = ctx.store.get_application(&app_id) else { return };
    let description = ctx.store.current_description(&app_id).ok().flatten();

    // Comparison first: it gives the job-cited skills that order the skills section.
    let (content0, doc_lang) = with_session(|s| (s.content(&profile), s.lang)).expect("session");
    let reqs = ctx.store.requirements_view(&app_id, &content0, doc_lang).ok();
    let job_skills = match &reqs {
        Some(RequirementsView::Available { job_skill_ids, .. }) => job_skill_ids.clone(),
        _ => Vec::new(),
    };
    with_session(|s| s.job_skills = job_skills.clone());
    let (content, ignored, number, is_new, rev_id) =
        with_session(|s| (s.content(&profile), s.ignored.clone(), s.number, s.revision.is_none(), s.revision.clone())).expect("session");
    let suggestions = ctx.store.pilot_suggestions(&app_id, &content, doc_lang, &ignored).ok();

    st.set_application_id(app_id.clone().into());
    st.set_revision_id(rev_id.map(|r| r.0).unwrap_or_default().into());
    st.set_role(application.title.clone().into());
    st.set_company(application.company.clone().into());
    st.set_number(number as i32);
    st.set_is_new(is_new);
    st.set_lang_index(if doc_lang == DocLang::EnUs { 1 } else { 0 });

    fill_base(&st, ctx, lang, description.as_ref(), doc_lang);
    fill_suggestions(&st, lang, suggestions.as_ref());
    fill_contact(&st, lang, &profile);
    fill_sections(lang, &profile, suggestions.as_ref());
    fill_chips(&st, lang, &profile, &job_skills);
    fill_requirements(&st, lang, reqs.as_ref());
    fill_preview(&st, ctx, &content, doc_lang);
}

fn fill_base(st: &BuilderState, ctx: &Rc<AppCtx>, lang: Lang, desc: Option<&apply_nook_core::descriptions::Description>, resume: DocLang) {
    let today = ctx.today();
    match desc {
        None => {
            st.set_desc_state(1);
            st.set_desc_value(lang.pick("Sem descrição cadastrada", "No description registered").into());
            st.set_desc_sub(lang.pick("Só cargo e empresa", "Only role and company").into());
            st.set_lang_notice("".into());
        }
        Some(d) => {
            let captured = ctx.store.clock().local_date(d.captured_at);
            let day = crate::i18n::short_date(captured, today, lang);
            st.set_desc_value(
                match lang {
                    Lang::PtBr => format!("Anúncio versão {}, capturado em {day}", d.number),
                    Lang::EnUs => format!("Job ad version {}, captured on {day}", d.number),
                }
                .into(),
            );
            match d.lang {
                None => {
                    st.set_desc_state(2);
                    st.set_desc_sub(lang.pick("Idioma da vaga: não confirmado", "Job language: not confirmed").into());
                    st.set_lang_notice("".into());
                }
                Some(job) => {
                    st.set_desc_state(0);
                    st.set_desc_sub(format!("{} {}", lang.pick("Idioma da vaga:", "Job language:"), job.as_str()).into());
                    st.set_lang_notice(if job == resume { String::new() } else { mismatch_text(job, resume, lang) }.into());
                }
            }
        }
    }
}

/// "Idiomas diferentes na vaga e no currículo" notice.
fn mismatch_text(job: DocLang, resume: DocLang, lang: Lang) -> String {
    let (j, r) = (text::lang_in_sentence(job, lang), text::lang_in_sentence(resume, lang));
    match lang {
        Lang::PtBr => format!("A vaga está em {j} e o currículo em {r}. Você pode salvar o rascunho, mas a comparação com a vaga fica indisponível até os idiomas coincidirem. A legibilidade do PDF continua sendo verificada. Lembre de ajustar o texto dos itens para o {r}; a montagem não traduz nada."),
        Lang::EnUs => format!("The job is in {j} and the resume in {r}. You can save the draft, but the comparison with the job is unavailable until the languages match. The PDF legibility is still checked. Remember to adjust the item texts to {r}; the builder does not translate anything."),
    }
}

fn fill_suggestions(st: &BuilderState, lang: Lang, view: Option<&SuggestionsView>) {
    let Some(SuggestionsView::Available { skill_ids, items, pending }) = view else {
        st.set_sugg_visible(false);
        return;
    };
    st.set_sugg_visible(!skill_ids.is_empty());
    let n_skills = skill_ids.len();
    st.set_sugg_title(
        match lang {
            Lang::PtBr => format!("A vaga cita {n_skills} {} do seu perfil", crate::i18n::plural(n_skills as i64, "competência", "competências")),
            Lang::EnUs => format!("The job cites {n_skills} {} from your profile", crate::i18n::plural(n_skills as i64, "skill", "skills")),
        }
        .into(),
    );
    let pending_items = items.iter().filter(|i| !i.selected && !i.ignored).count();
    let pending_skills = pending.saturating_sub(pending_items);
    let mut parts = Vec::new();
    if pending_items > 0 {
        parts.push(match lang {
            Lang::PtBr => format!("{pending_items} {}", crate::i18n::plural(pending_items as i64, "item", "itens")),
            Lang::EnUs => format!("{pending_items} {}", crate::i18n::plural(pending_items as i64, "item", "items")),
        });
    }
    if pending_skills > 0 {
        parts.push(match lang {
            Lang::PtBr => format!("{pending_skills} {}", crate::i18n::plural(pending_skills as i64, "competência", "competências")),
            Lang::EnUs => format!("{pending_skills} {}", crate::i18n::plural(pending_skills as i64, "skill", "skills")),
        });
    }
    st.set_sugg_pending(*pending > 0);
    st.set_sugg_text(
        if *pending > 0 {
            match lang {
                Lang::PtBr => format!("Sugerimos os itens ligados a pelo menos duas delas e as próprias competências. Ainda não estão no currículo: {}. Você decide o que entra.", text::join_names(&parts, lang)),
                Lang::EnUs => format!("We suggest the items linked to at least two of them and the skills themselves. Not in the resume yet: {}. You decide what goes in.", text::join_names(&parts, lang)),
            }
        } else {
            lang.pick(
                "Todas as sugestões foram incluídas ou ignoradas. Você pode selecionar qualquer outro item do perfil.",
                "Every suggestion was included or ignored. You can select any other profile item.",
            )
            .to_string()
        }
        .into(),
    );
}

fn fill_contact(st: &BuilderState, lang: Lang, profile: &Profile) {
    let id = &profile.identity;
    st.set_contact_name(id.display_name.clone().into());
    st.set_contact_headline(id.headline.clone().unwrap_or_default().into());
    let missing = lang.pick("Não informado no perfil", "Not in the profile");
    let contact = with_session(|s| s.contact.clone()).unwrap_or_default();
    let row = |key: &str, label: &str, value: &Option<String>, checked: bool| {
        let has = value.as_deref().is_some_and(|v| !v.trim().is_empty());
        BuilderContact {
            key: key.into(),
            label: label.into(),
            value: if has { value.clone().unwrap_or_default() } else { missing.to_string() }.into(),
            checked: has && checked,
            enabled: has,
        }
    };
    let mut rows = vec![
        row("email", lang.pick("E-mail", "Email"), &id.email, contact.email),
        row("phone", lang.pick("Telefone", "Phone"), &id.phone, contact.phone),
        row("location", lang.pick("Localização", "Location"), &id.location, contact.location),
    ];
    rows.extend(profile.links.iter().map(|l| BuilderContact {
        key: format!("link:{}", l.id).into(),
        label: l.title.clone().into(),
        value: l.url.clone().into(),
        checked: contact.link_ids.contains(&l.id),
        enabled: true,
    }));
    MODELS.with(|m| sync(&m.contact, rows));
}

/// Pilot reason of each suggested item that was not ignored.
fn suggestion_reasons(view: Option<&SuggestionsView>, lang: Lang) -> HashMap<SourceRef, String> {
    let Some(SuggestionsView::Available { items, .. }) = view else { return HashMap::new() };
    items
        .iter()
        .filter(|i| !i.ignored)
        .map(|i| {
            let names = text::join_names(&i.matched, lang);
            let reason = match (lang, i.matched.len() > 1) {
                (Lang::PtBr, true) => format!("a vaga cita {names}, e este item está ligado a elas."),
                (Lang::PtBr, false) => format!("a vaga cita {names}, e este item está ligado a ela."),
                (Lang::EnUs, _) => format!("the job cites {names}, and this item is linked to them."),
            };
            (i.source.clone(), reason)
        })
        .collect()
}

fn fill_sections(lang: Lang, profile: &Profile, view: Option<&SuggestionsView>) {
    let reasons = suggestion_reasons(view, lang);
    let Some(rows) = with_session(|s| {
        let rows: Vec<(ResumeSection, Vec<BuilderItem>, usize, usize)> = s
            .section_order
            .clone()
            .into_iter()
            .map(|k| {
                let ids = s.ids_in(k, profile);
                let n_sel = ids.iter().filter(|id| s.is_selected(k.item_kind(), id)).count();
                let total = ids.len();
                let items = if k == ResumeSection::Skills {
                    Vec::new()
                } else {
                    ids.iter()
                        .enumerate()
                        .filter_map(|(j, id)| {
                            let source = SourceRef::new(k.item_kind(), id.as_str());
                            let (title, meta) = text::item_title_meta(profile, &source, lang)?;
                            let selected = s.selected.contains(&source);
                            let why = reasons.get(&source).cloned().unwrap_or_default();
                            Some(BuilderItem {
                                kind: section_index(k),
                                id: id.as_str().into(),
                                title: title.into(),
                                meta: meta.into(),
                                selected,
                                can_ignore: !why.is_empty() && !selected,
                                why: why.into(),
                                can_edit: matches!(k, ResumeSection::Experience | ResumeSection::Projects),
                                adjusted: s.adjusted.contains_key(&source),
                                first: j == 0,
                                last: j + 1 == ids.len(),
                            })
                        })
                        .collect()
                };
                (k, items, n_sel, total)
            })
            .collect();
        rows
    }) else {
        return;
    };
    let n = rows.len();
    MODELS.with(|m| {
        let sections: Vec<BuilderSection> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (k, items, n_sel, total))| {
                let idx = section_index(k);
                let model = m.items[idx as usize].clone();
                sync(&model, items);
                BuilderSection {
                    kind: idx,
                    title: text::section_title(k, lang).into(),
                    count_text: text::count_text(k, n_sel, total, lang).into(),
                    first: i == 0,
                    last: i + 1 == n,
                    items: ModelRc::from(model),
                }
            })
            .collect();
        sync(&m.sections, sections);
    });
}

fn fill_chips(st: &BuilderState, lang: Lang, profile: &Profile, job_skills: &[String]) {
    let query = st.get_skill_query().to_string();
    let Some((chips, first_off)) = with_session(|s| {
        let chips: Vec<BuilderChip> = s
            .skill_order(profile)
            .into_iter()
            .filter_map(|id| profile.skill(&id))
            .filter(|sk| text::skill_matches(&sk.name, &sk.aliases, &query))
            .map(|sk| BuilderChip {
                id: sk.id.clone().into(),
                name: sk.name.clone().into(),
                selected: s.is_selected(ProfileItemKind::Skill, &sk.id),
                job: job_skills.contains(&sk.id),
            })
            .collect();
        let first_off = chips.iter().find(|c| !c.selected).map(|c| c.name.to_string());
        (chips, first_off)
    }) else {
        return;
    };
    st.set_job_highlight(!job_skills.is_empty());
    let q = query.trim();
    let helper = if q.is_empty() {
        lang.pick(
            "Busca pelo nome e pelos outros nomes. Enter ou um clique marcam a competência e trazem você de volta para a busca, já limpa.",
            "Searches the name and the other names. Enter or a click marks the skill and brings you back to the search, already cleared.",
        )
        .to_string()
    } else {
        let n = chips.len();
        let mut h = match lang {
            Lang::PtBr => format!("{n} {}.", crate::i18n::plural(n as i64, "competência encontrada", "competências encontradas")),
            Lang::EnUs => format!("{n} {} found.", crate::i18n::plural(n as i64, "skill", "skills")),
        };
        match (&first_off, n) {
            (_, 0) => {}
            (Some(name), _) => h.push_str(&match lang {
                Lang::PtBr => format!(" Enter marca {name}."),
                Lang::EnUs => format!(" Enter marks {name}."),
            }),
            (None, _) => h.push_str(lang.pick(" Todas já estão no currículo.", " All of them are already in the resume.")),
        }
        h
    };
    st.set_skill_helper(helper.into());
    st.set_skill_no_match(
        if !q.is_empty() && chips.is_empty() {
            match lang {
                Lang::PtBr => format!("Nenhuma competência do perfil corresponde a \"{q}\"."),
                Lang::EnUs => format!("No profile skill matches \"{q}\"."),
            }
        } else {
            String::new()
        }
        .into(),
    );
    MODELS.with(|m| sync(&m.chips, chips));
}

/// Texts of the requirements tab when the comparison is unavailable.
fn unavailable_texts(reason: &ComparisonUnavailable, lang: Lang) -> (String, String) {
    match reason {
        ComparisonUnavailable::NoDescription => (
            lang.pick("Sem descrição, não há requisitos para comparar", "No description, no requirements to compare").into(),
            lang.pick(
                "Cadastre a descrição da vaga no detalhe da candidatura. Enquanto isso, a prévia e a seleção funcionam normalmente.",
                "Add the job description in the application detail. Meanwhile, the preview and the selection work normally.",
            )
            .into(),
        ),
        ComparisonUnavailable::LanguageUndetermined => (
            lang.pick("Confirme o idioma da vaga", "Confirm the job language").into(),
            lang.pick(
                "A comparação com a vaga aparece aqui depois que você confirmar o idioma no aviso acima.",
                "The comparison with the job shows here after you confirm the language in the notice above.",
            )
            .into(),
        ),
        ComparisonUnavailable::LanguageMismatch { job, resume } => (
            lang.pick("Comparação indisponível", "Comparison unavailable").into(),
            match lang {
                Lang::PtBr => format!(
                    "A vaga está em {} e o currículo em {}. A comparação volta quando os idiomas coincidirem.",
                    text::lang_in_sentence(*job, lang),
                    text::lang_in_sentence(*resume, lang)
                ),
                Lang::EnUs => format!(
                    "The job is in {} and the resume in {}. The comparison returns when the languages match.",
                    text::lang_in_sentence(*job, lang),
                    text::lang_in_sentence(*resume, lang)
                ),
            },
        ),
    }
}

/// Detail line and "Incluir na seleção" label of a requirement.
fn requirement_detail(r: &RequirementView, lang: Lang) -> (String, String) {
    let j = |v: &[String]| text::join_names(v, lang);
    match r.status {
        SelectionStatus::ReviewYourself => (
            lang.pick(
                "Fora das regras de sugestão. Veja se alguma experiência selecionada atende e destaque isso no texto.",
                "Outside the suggestion rules. Check whether a selected experience meets it and make that clear in the text.",
            )
            .into(),
            String::new(),
        ),
            SelectionStatus::InSelection => {
                let places: Vec<String> = r
                    .evidence_in
                    .iter()
                    .map(|l| if l.source.is_some() { l.label.clone() } else { text::section_title(ResumeSection::Skills, lang).to_string() })
                    .collect();
                (format!("{} {}", lang.pick("Evidência em:", "Evidence in:"), j(&places)), String::new())
            }
            SelectionStatus::Partial if !r.listed_only.is_empty() && r.out_of_selection.is_empty() && r.no_evidence.is_empty() => (
                match lang {
                    Lang::PtBr => format!("{} só aparece na lista de competências. Descreva como você usou numa experiência ou projeto.", j(&r.listed_only)),
                    Lang::EnUs => format!("{} only appears in the skills list. Describe how you used it in an experience or project.", j(&r.listed_only)),
                },
                String::new(),
            ),
            SelectionStatus::Partial => {
                let mut d = vec![format!("{} {}.", lang.pick("Na seleção:", "In the selection:"), j(&r.in_selection))];
                if !r.out_of_selection.is_empty() {
                    d.push(format!("{} {}.", lang.pick("Fora da seleção:", "Not selected:"), j(&r.out_of_selection)));
                }
                if !r.no_evidence.is_empty() {
                    d.push(format!("{} {}.", lang.pick("Sem evidência no perfil:", "No evidence in the profile:"), j(&r.no_evidence)));
                }
                (d.join(" "), include_label(&r.out_of_selection, lang))
            }
            SelectionStatus::OutOfSelection => (
                format!("{} {}.", lang.pick("Seu perfil tem:", "Your profile has:"), j(&r.out_of_selection)),
                include_label(&r.out_of_selection, lang),
            ),
            _ => (
                lang.pick("O currículo não deve afirmar o que o perfil não confirma.", "The resume must not claim what the profile does not confirm.").into(),
                String::new(),
            ),
    }
}

fn include_label(names: &[String], lang: Lang) -> String {
    if names.is_empty() {
        return String::new();
    }
    match lang {
        Lang::PtBr => format!("Incluir {} na seleção", text::join_names(names, lang)),
        Lang::EnUs => format!("Include {} in the selection", text::join_names(names, lang)),
    }
}

fn fill_requirements(st: &BuilderState, lang: Lang, view: Option<&RequirementsView>) {
    let rows: Vec<BuilderReq> = match view {
        Some(RequirementsView::Available { requirements, in_selection, .. }) => {
            let partial = requirements.iter().filter(|r| r.status == SelectionStatus::Partial).count();
            let total = requirements.len();
            st.set_req_available(true);
            st.set_req_title(
                if total == 0 {
                    lang.pick("A descrição não lista requisitos reconhecidos", "The description lists no recognised requirements").to_string()
                } else {
                    let mut t = match lang {
                        Lang::PtBr => format!("{in_selection} de {total} pontos da vaga com evidência na seleção"),
                        Lang::EnUs => format!("{in_selection} of {total} job points with evidence in the selection"),
                    };
                    if partial > 0 {
                        t.push_str(&match lang {
                            Lang::PtBr => format!(", {partial} em parte"),
                            Lang::EnUs => format!(", {partial} partly"),
                        });
                    }
                    t
                }
                .into(),
            );
            st.set_req_note(
                lang.pick(
                    "Prévia pela seleção. Uma competência que só aparece na lista conta como em parte. A análise definitiva é feita no texto do PDF gerado.",
                    "Preview from the selection. A skill that only appears in the list counts as partly met. The definitive analysis is made on the text of the generated PDF.",
                )
                .into(),
            );
            requirements
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let (status, status_text) = text::selection_status(r.status, lang);
                    let (detail, fix_label) = requirement_detail(r, lang);
                    BuilderReq {
                        index: i as i32,
                        kind: text::req_kind(r.requirement.kind, lang).into(),
                        quote: r.requirement.excerpt.clone().into(),
                        status,
                        status_text: status_text.into(),
                        detail: detail.into(),
                        can_fix: !r.include.is_empty() && matches!(r.status, SelectionStatus::Partial | SelectionStatus::OutOfSelection),
                        fix_label: fix_label.into(),
                        notif: r.agent_suggestion_pending,
                    }
                })
                .collect()
        }
        Some(RequirementsView::Unavailable(reason)) => {
            let (t, n) = unavailable_texts(reason, lang);
            st.set_req_available(false);
            st.set_req_title(t.into());
            st.set_req_note(n.into());
            Vec::new()
        }
        None => {
            st.set_req_available(false);
            st.set_req_title("".into());
            st.set_req_note("".into());
            Vec::new()
        }
    };
    // Status 0 = fully covered in the selection: a strength. Everything else is a gap.
    let (strengths, gaps): (Vec<BuilderReq>, Vec<BuilderReq>) = rows.into_iter().partition(|r| r.status == 0);
    MODELS.with(|m| {
        sync(&m.req_gaps, gaps);
        sync(&m.req_strengths, strengths);
    });
}

/// "Prévia": the document built by the core from the live profile, in the resume language.
fn fill_preview(st: &BuilderState, ctx: &Rc<AppCtx>, content: &DraftContent, lang: DocLang) {
    let Ok(doc) = ctx.store.preview_doc(content, lang) else { return };
    st.set_preview_name(doc.name.clone().into());
    st.set_preview_headline(doc.headline.clone().unwrap_or_default().into());
    st.set_preview_contact(doc.contact.join(" · ").into());
    let sections: Vec<PreviewSection> = doc
        .sections
        .iter()
        .filter(|s| !s.entries.is_empty())
        .map(|s| PreviewSection {
            title: s.title.to_uppercase().into(),
            entries: ModelRc::new(VecModel::from(
                s.entries
                    .iter()
                    .map(|e| {
                        let sub = [e.subtitle.clone(), e.period.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                        let text = match (&e.text, e.tags.is_empty()) {
                            (Some(t), _) => t.clone(),
                            (None, false) => e.tags.join(", "),
                            (None, true) => String::new(),
                        };
                        PreviewEntry { title: e.title.clone().into(), sub: sub.into(), text: text.into(), bullets: ModelRc::new(VecModel::from(
                            e.bullets
                                .iter()
                                .enumerate()
                                .map(|(i, b)| PreviewLine { item: !e.unmarked.contains(&i), text: b.clone().into() })
                                .collect::<Vec<_>>(),
                        )) }
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect();
    st.set_preview(ModelRc::new(VecModel::from(sections)));
}

#[cfg(test)]
mod tests {
    use super::move_in;

    #[test]
    fn move_in_swaps_and_stops_at_the_ends() {
        let mut v = vec!["a", "b", "c"];
        move_in(&mut v, |x| *x == "b", -1);
        assert_eq!(v, ["b", "a", "c"]);
        move_in(&mut v, |x| *x == "b", -1);
        assert_eq!(v, ["b", "a", "c"]);
        move_in(&mut v, |x| *x == "c", 1);
        assert_eq!(v, ["b", "a", "c"]);
    }
}
