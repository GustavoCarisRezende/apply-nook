//! Revisão de currículo (docs/planning/interface/11-revisao-de-curriculo.md): the draft
//! with its profile sources and the changes since the previous version, inline text
//! adjustments, approval (with the copyable revision reference) and the gaps.
//! Nav param: `revision-id` (or `application-id` alone → its latest version).

use std::cell::RefCell;
use std::rc::Rc;

use apply_nook_core::ats::SelectionStatus;
use apply_nook_core::events::InvalidationReason;
use apply_nook_core::profile::{Profile, ProfileItemKind, SourceRef};
use apply_nook_core::resumes::assist::{ComparisonUnavailable, Gap, RequirementsView};
use apply_nook_core::resumes::content::profile_text;
use apply_nook_core::resumes::{DraftInput, ResumeSection, RevisionDiff, RevisionState, Revision};
use apply_nook_core::submissions::SubmissionState;
use apply_nook_core::{Origin, Store};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use super::builder::text::{self, section_from_index, section_index};
use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{
    AppWindow, Nav, NavParams, Page, ReviewChip, ReviewFact, ReviewGap, ReviewItem, ReviewSection, ReviewState, ReviewStep,
    ReviewStrength,
};

thread_local! {
    /// Revision shown (id, optimistic version), for the callbacks.
    static CURRENT: RefCell<Option<(String, i64)>> = const { RefCell::new(None) };
    /// What the draft items on screen were built from.
    static DRAFT_SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
}

fn current() -> Option<(String, i64)> {
    CURRENT.with(|c| c.borrow().clone())
}

/// Registers the callbacks of `ReviewState`.
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ReviewState>();
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_toggle_edit(move |kind, id| {
            if let Some(app) = weak.upgrade() {
                toggle_edit(&app, &ctx, kind, id.as_str());
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_save_edit(move || {
            if let Some(app) = weak.upgrade() {
                save_edit(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_approve(move || {
            if let Some(app) = weak.upgrade() {
                approve(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_go_builder(move || {
            let Some(app) = weak.upgrade() else { return };
            let st = app.global::<ReviewState>();
            let params = NavParams { application_id: st.get_application_id(), revision_id: st.get_revision_id(), ..Default::default() };
            crate::nav::go(&app, &ctx, Page::Builder, params, true);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_generate(move || {
            let Some(app) = weak.upgrade() else { return };
            let st = app.global::<ReviewState>();
            // The analysis screen generates when `generation-id` is empty.
            let params = NavParams { application_id: st.get_application_id(), revision_id: st.get_revision_id(), ..Default::default() };
            crate::nav::go(&app, &ctx, Page::Analysis, params, true);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_open_version(move || {
            let Some(app) = weak.upgrade() else { return };
            let st = app.global::<ReviewState>();
            let application = st.get_application_id();
            let Some(latest) = latest_revision(&ctx.store, &application) else { return };
            let params = NavParams { application_id: application, revision_id: latest.id.into(), ..Default::default() };
            crate::nav::go(&app, &ctx, Page::Review, params, true);
        });
    }
}

fn latest_revision(store: &Store, application_id: &str) -> Option<Revision> {
    store.list_revisions(application_id).ok()?.into_iter().next()
}

/// Navigation into the review: resets the transient UI state, then fills it.
pub fn enter(app: &AppWindow, ctx: &Rc<AppCtx>, _params: &NavParams) {
    let st = app.global::<ReviewState>();
    st.set_show_marks(true);
    st.set_editing_id("".into());
    st.set_editing_kind(-1);
    st.set_edit_text("".into());
    st.set_confirm_open(false);
    st.set_action_error("".into());
    st.set_tab(0);
    // The version on screen stays on screen: a newer one only shows the banner.
    CURRENT.with(|c| *c.borrow_mut() = None);
    refresh(app, ctx);
}

/// Opens/closes the inline editor of an item with its current text.
fn toggle_edit(app: &AppWindow, ctx: &Rc<AppCtx>, kind: i32, id: &str) {
    let st = app.global::<ReviewState>();
    st.set_action_error("".into());
    if st.get_editing_kind() == kind && st.get_editing_id() == id {
        st.set_editing_id("".into());
        st.set_editing_kind(-1);
        return;
    }
    let (Some((rev_id, _)), Some(k)) = (current(), section_from_index(kind)) else { return };
    let (Ok(rev), Ok(profile)) = (ctx.store.get_revision(&rev_id), ctx.store.get_profile()) else { return };
    let source = SourceRef::new(k.item_kind(), id);
    let text = rev
        .content
        .items()
        .find(|i| i.source == source)
        .and_then(|i| i.adjusted_text.clone())
        .or_else(|| profile_text(&profile, &source))
        .unwrap_or_default();
    st.set_edit_text(text.into());
    st.set_editing_kind(kind);
    st.set_editing_id(id.into());
}

/// "Salvar ajuste": saves the draft with the new text (withdraws a valid approval only when
/// the text changed).
fn save_edit(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ReviewState>();
    let lang = ctx.lang();
    let (Some((rev_id, version)), Some(k)) = (current(), section_from_index(st.get_editing_kind())) else { return };
    let Ok(rev) = ctx.store.get_revision(&rev_id) else { return };
    let source = SourceRef::new(k.item_kind(), st.get_editing_id().as_str());
    let mut content = rev.content.clone();
    for s in &mut content.sections {
        for item in &mut s.items {
            if item.source == source {
                item.adjusted_text = Some(st.get_edit_text().to_string());
            }
        }
    }
    let input = DraftInput { content, lang: Some(rev.lang), ignored_suggestions: rev.ignored_suggestions.clone() };
    match ctx.store.save_draft(&rev_id, Some(version), input, &Origin::Ui) {
        Ok(_) => {
            st.set_editing_id("".into());
            st.set_editing_kind(-1);
            st.set_action_error("".into());
        }
        Err(e) => st.set_action_error(text::error_text(&e, lang).into()),
    }
    crate::app::refresh_current(app, ctx);
}

fn approve(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ReviewState>();
    let Some((rev_id, version)) = current() else { return };
    match ctx.store.approve_revision(&rev_id, Some(version), &Origin::Ui) {
        Ok(_) => st.set_action_error("".into()),
        Err(e) => st.set_action_error(text::error_text(&e, ctx.lang()).into()),
    }
    crate::app::refresh_current(app, ctx);
}

/// Revision to show: the `revision-id` param, else the latest version of the application.
fn load_revision(store: &Store, params: &NavParams) -> apply_nook_core::Result<Revision> {
    if !params.revision_id.is_empty() {
        return store.get_revision(params.revision_id.as_str());
    }
    if let Some((id, _)) = current() {
        if let Ok(rev) = store.get_revision(&id) {
            if rev.application_id == params.application_id.as_str() {
                return Ok(rev);
            }
        }
    }
    store
        .list_revisions(params.application_id.as_str())?
        .into_iter()
        .next()
        .ok_or_else(|| apply_nook_core::CoreError::NotFound { entity: "revision", id: params.application_id.to_string() })
}

/// Fills `ReviewState` from the data (keeps the editor and the highlight toggle).
pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ReviewState>();
    let lang = ctx.lang();
    let params = app.global::<Nav>().get_params();
    let loaded = load_revision(&ctx.store, &params).and_then(|rev| {
        let application = ctx.store.get_application(&rev.application_id)?;
        let profile = ctx.store.get_profile()?;
        Ok((rev, application, profile))
    });
    let (rev, application, profile) = match loaded {
        Ok(v) => v,
        Err(_) => {
            st.set_ready(false);
            st.set_load_error(
                lang.pick("Esta versão do currículo não existe mais. Volte para a candidatura.", "This resume version no longer exists. Go back to the application.").into(),
            );
            CURRENT.with(|c| *c.borrow_mut() = None);
            return;
        }
    };
    CURRENT.with(|c| *c.borrow_mut() = Some((rev.id.clone(), rev.version)));
    let diff = ctx.store.revision_diff(&rev.id).unwrap_or_default();
    let gaps = ctx.store.revision_gaps(&rev.id).unwrap_or_default();
    let comparison = ctx.store.requirements_view(&rev.application_id, &rev.content, rev.lang).ok();
    let stale = ctx.store.stale_sources(&rev.id).unwrap_or_default();
    let today = ctx.today();
    let offset = ctx.store.clock().local_offset();

    st.set_ready(true);
    st.set_application_id(rev.application_id.clone().into());
    st.set_revision_id(rev.id.clone().into());
    st.set_role(application.title.clone().into());
    st.set_company(application.company.clone().into());
    st.set_number(rev.number as i32);
    st.set_is_latest(rev.is_latest);
    st.set_state(match rev.state() {
        RevisionState::Draft => 0,
        RevisionState::ApprovalWithdrawn => 1,
        RevisionState::Approved => 2,
    });
    let who = match &rev.origin {
        Origin::Mcp { client_name, .. } => match lang {
            Lang::PtBr => format!("pelo agente {client_name}"),
            Lang::EnUs => format!("by the agent {client_name}"),
        },
        _ => lang.pick("por você", "by you").to_string(),
    };
    let when = text::when_text(rev.created_at, offset, today, lang);
    st.set_origin_text(
        match lang {
            Lang::PtBr => format!("Para {} · {}. Rascunho montado {who} {when}, a partir do perfil.", application.company, application.title),
            Lang::EnUs => format!("For {} · {}. Draft assembled {who} {when}, from the profile.", application.company, application.title),
        }
        .into(),
    );
    let (nt, nx) = notice_texts(&rev, offset, today, lang);
    st.set_notice_title(nt.into());
    st.set_notice_text(nx.into());

    fill_changes(&st, ctx, &rev, &diff, &profile, lang);
    // Rebuilding the draft items takes the cursor out of an open text editor, and every
    // write from another process refreshes (the MCP service beats every 20 s): rebuild only
    // when what they show changed.
    let shown = format!("{:?}", (&rev.id, rev.version, &diff, &stale, &profile, lang));
    if DRAFT_SHOWN.with(|d| d.replace(shown.clone())) != shown {
        fill_draft(&st, &rev, &diff, &profile, &stale, lang);
    }
    fill_approval(&st, ctx, &rev, gaps.len(), offset, today, lang);
    fill_gaps(&st, &gaps, comparison.as_ref(), lang);
    fill_strengths(&st, comparison.as_ref(), lang);
    fill_newer(&st, ctx, &rev, offset, today, lang);
    fill_job(&st, ctx, &rev.application_id, lang);
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Banner when a later version exists (usually saved by the agent while this one is open).
fn fill_newer(st: &ReviewState, ctx: &Rc<AppCtx>, rev: &Revision, offset: chrono::FixedOffset, today: chrono::NaiveDate, lang: Lang) {
    let Some(newer) = latest_revision(&ctx.store, &rev.application_id).filter(|n| !rev.is_latest && n.number > rev.number) else {
        st.set_newer_number(0);
        return;
    };
    let when = text::when_text(newer.created_at, offset, today, lang);
    let by_agent = matches!(newer.origin, Origin::Mcp { .. });
    let n = newer.number;
    st.set_newer_number(n as i32);
    st.set_newer_title(
        match (by_agent, lang) {
            (true, Lang::PtBr) => format!("O agente salvou a versão {n} {when}."),
            (true, Lang::EnUs) => format!("The agent saved version {n} {when}."),
            (false, Lang::PtBr) => format!("A versão {n} foi criada {when}."),
            (false, Lang::EnUs) => format!("Version {n} was created {when}."),
        }
        .into(),
    );
    st.set_newer_text(
        match lang {
            Lang::PtBr => format!("Você está vendo a versão {}, que fica no histórico: só a mais recente pode ser aprovada. Ajustes no mesmo rascunho aparecem sozinhos.", rev.number),
            Lang::EnUs => format!("You are viewing version {}, which stays in the history: only the latest one can be approved. Changes to the same draft show up by themselves.", rev.number),
        }
        .into(),
    );
}

fn fill_strengths(st: &ReviewState, comparison: Option<&RequirementsView>, lang: Lang) {
    let rows: Vec<ReviewStrength> = match comparison {
        Some(RequirementsView::Available { requirements, .. }) => requirements
            .iter()
            .filter(|r| r.status == SelectionStatus::InSelection)
            .map(|r| {
                let mut places: Vec<String> = Vec::new();
                for e in r.evidence_in.iter().filter(|e| e.source.is_some()) {
                    if !places.contains(&e.label) {
                        places.push(e.label.clone());
                    }
                }
                let evidence = if places.is_empty() {
                    lang.pick("Evidência no texto do currículo.", "Evidence in the resume text.").to_string()
                } else {
                    format!("{}: {}", lang.pick("Evidência em", "Evidence in"), text::join_names(&places, lang))
                };
                ReviewStrength { kind: text::gap_kind(r.requirement.kind, lang).into(), quote: r.requirement.excerpt.clone().into(), evidence: evidence.into() }
            })
            .collect(),
        _ => Vec::new(),
    };
    st.set_strengths(model(rows));
}

/// The "Vaga" tab: description, stages and details of the application.
fn fill_job(st: &ReviewState, ctx: &Rc<AppCtx>, application_id: &str, lang: Lang) {
    let Ok(d) = ctx.store.application_detail(application_id) else { return };
    match &d.description {
        Some(desc) => {
            st.set_job_meta(
                match lang {
                    Lang::PtBr => format!("Versão {} do anúncio · a mesma usada na comparação", desc.number),
                    Lang::EnUs => format!("Job ad version {} · the one used in the comparison", desc.number),
                }
                .into(),
            );
            st.set_job_text(desc.text.clone().into());
        }
        None => {
            st.set_job_meta("".into());
            st.set_job_text("".into());
        }
    }
    let current_step = d.steps.iter().find(|s| !s.done).map(|s| s.id.clone());
    let steps = d
        .steps
        .iter()
        .map(|s| {
            let state = if s.done {
                lang.pick("Concluída", "Done")
            } else if current_step.as_deref() == Some(s.id.as_str()) {
                lang.pick("Atual", "Current")
            } else {
                lang.pick("Pendente", "Pending")
            };
            ReviewStep { name: s.display_title().into(), state: state.into() }
        })
        .collect();
    st.set_job_steps(model(steps));
    let a = &d.application;
    let fact = |label: &str, value: Option<String>| {
        let value = value.filter(|v| !v.trim().is_empty());
        ReviewFact { label: label.into(), empty: value.is_none(), value: value.unwrap_or_else(|| lang.pick("Não informado", "Not informed").into()).into() }
    };
    let benefits = (!a.benefits.is_empty()).then(|| a.benefits.join(", "));
    st.set_job_facts(model(vec![
        fact(lang.pick("Local", "Location"), a.location.clone()),
        fact(lang.pick("Vínculo", "Contract"), a.contract_type.clone()),
        fact(lang.pick("Faixa salarial", "Salary range"), a.salary.clone()),
        fact(lang.pick("Benefícios", "Benefits"), benefits),
    ]));
}

/// Title and text of the status notice.
fn notice_texts(rev: &Revision, offset: chrono::FixedOffset, today: chrono::NaiveDate, lang: Lang) -> (String, String) {
    match (&rev.approval, &rev.last_approval) {
        (Some(a), _) => (
            match lang {
                Lang::PtBr => format!("Versão {} aprovada {}.", rev.number, text::when_text(a.approved_at, offset, today, lang)),
                Lang::EnUs => format!("Version {} approved {}.", rev.number, text::when_text(a.approved_at, offset, today, lang)),
            },
            lang.pick(
                "Gere o PDF aqui ou peça ao agente. Se você editar o rascunho, a aprovação deixa de valer e a versão volta para revisão.",
                "Generate the PDF here or ask the agent. If you edit the draft, the approval stops being valid and the version goes back to review.",
            )
            .into(),
        ),
        (None, Some(last)) => {
            let title = match last.invalidation_reason {
                Some(InvalidationReason::DescriptionEdited) => lang.pick("A nova descrição da vaga retirou a aprovação.", "The new job description withdrew the approval."),
                Some(InvalidationReason::ProfileItemChanged) | Some(InvalidationReason::ProfileItemDeleted) => {
                    lang.pick("Uma mudança no perfil retirou a aprovação.", "A profile change withdrew the approval.")
                }
                Some(InvalidationReason::Restored) => lang.pick("A restauração do backup retirou a aprovação.", "The backup restore withdrew the approval."),
                _ => lang.pick("A edição retirou a aprovação.", "The edit withdrew the approval."),
            };
            (
                title.into(),
                lang.pick(
                    "A aprovação anterior valia só para o conteúdo antigo. Confira as mudanças e aprove de novo para gerar o PDF.",
                    "The previous approval was only valid for the old content. Check the changes and approve again to generate the PDF.",
                )
                .into(),
            )
        }
        (None, None) => (
            lang.pick("Rascunho pendente de revisão.", "Draft pending review.").into(),
            lang.pick(
                "Confira o conteúdo, as fontes e as lacunas. O PDF só pode ser gerado depois que você aprovar esta versão.",
                "Check the content, the sources and the gaps. The PDF can only be generated after you approve this version.",
            )
            .into(),
        ),
    }
}

/// "1 projeto incluído", "2 competências removidas", "1 texto ajustado"…
fn change_label(kind: ProfileItemKind, n: usize, added: bool, lang: Lang) -> String {
    let many = n != 1;
    let (one_pt, many_pt, fem, one_en, many_en) = match kind {
        ProfileItemKind::Experience => ("experiência", "experiências", true, "experience", "experiences"),
        ProfileItemKind::Project => ("projeto", "projetos", false, "project", "projects"),
        ProfileItemKind::Education => ("formação", "formações", true, "education entry", "education entries"),
        ProfileItemKind::Language => ("idioma", "idiomas", false, "language", "languages"),
        ProfileItemKind::Skill => ("competência", "competências", true, "skill", "skills"),
        _ => ("item", "itens", false, "item", "items"),
    };
    match lang {
        Lang::PtBr => {
            let verb = match (added, fem, many) {
                (true, false, false) => "incluído",
                (true, false, true) => "incluídos",
                (true, true, false) => "incluída",
                (true, true, true) => "incluídas",
                (false, false, false) => "removido",
                (false, false, true) => "removidos",
                (false, true, false) => "removida",
                (false, true, true) => "removidas",
            };
            format!("{n} {} {verb}", if many { many_pt } else { one_pt })
        }
        Lang::EnUs => format!("{n} {} {}", if many { many_en } else { one_en }, if added { "added" } else { "removed" }),
    }
}

/// Summary chips of the diff, in a stable order.
fn change_summary(diff: &RevisionDiff, lang: Lang) -> Vec<String> {
    let kinds = [ProfileItemKind::Experience, ProfileItemKind::Project, ProfileItemKind::Education, ProfileItemKind::Language];
    let count = |list: &[SourceRef], k: ProfileItemKind| list.iter().filter(|s| s.kind == k).count();
    let mut out = Vec::new();
    for k in kinds {
        let n = count(&diff.added, k);
        if n > 0 {
            out.push(change_label(k, n, true, lang));
        }
    }
    if !diff.skills_added.is_empty() {
        out.push(change_label(ProfileItemKind::Skill, diff.skills_added.len(), true, lang));
    }
    for k in kinds {
        let n = count(&diff.removed, k);
        if n > 0 {
            out.push(change_label(k, n, false, lang));
        }
    }
    if !diff.skills_removed.is_empty() {
        out.push(change_label(ProfileItemKind::Skill, diff.skills_removed.len(), false, lang));
    }
    let n = diff.adjusted.len();
    if n > 0 {
        out.push(match lang {
            Lang::PtBr => format!("{n} {}", i18n::plural(n as i64, "texto ajustado", "textos ajustados")),
            Lang::EnUs => format!("{n} {}", i18n::plural(n as i64, "text adjusted", "texts adjusted")),
        });
    }
    out
}

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

fn fill_changes(st: &ReviewState, ctx: &Rc<AppCtx>, rev: &Revision, diff: &RevisionDiff, _profile: &Profile, lang: Lang) {
    let Some(prev) = diff.previous_number else {
        st.set_has_previous(false);
        return;
    };
    st.set_has_previous(true);
    st.set_changes_title(
        match lang {
            Lang::PtBr => format!("Mudanças em relação à versão {prev}"),
            Lang::EnUs => format!("Changes since version {prev}"),
        }
        .into(),
    );
    st.set_changes(strings(change_summary(diff, lang)));
    let sent = ctx.store.list_submissions(&rev.application_id).ok().and_then(|subs| {
        subs.into_iter()
            .filter(|s| matches!(s.state, SubmissionState::Documented | SubmissionState::Presumed))
            .find(|s| s.revision_id == diff.previous_revision_id)
            .and_then(|s| s.sent_on.or_else(|| Some(ctx.store.clock().local_date(s.created_at))))
    });
    let note = match (sent, lang) {
        (Some(d), Lang::PtBr) => format!(
            "A versão {prev} foi a enviada em {}. Ela continua no histórico, sem alteração.",
            i18n::short_date(d, ctx.today(), lang)
        ),
        (Some(d), Lang::EnUs) => format!("Version {prev} was the one sent on {}. It stays in the history, unchanged.", i18n::short_date(d, ctx.today(), lang)),
        (None, Lang::PtBr) => format!("A versão {prev} continua no histórico, sem alteração."),
        (None, Lang::EnUs) => format!("Version {prev} stays in the history, unchanged."),
    };
    st.set_changes_note(note.into());
}

/// Text of an item: the adjusted one or the profile's.
fn item_text(profile: &Profile, source: &SourceRef, adjusted: Option<&String>) -> String {
    adjusted.cloned().or_else(|| profile_text(profile, source)).unwrap_or_default()
}

/// Title, supporting line and "Fonte" path of a draft item (review wording).
fn review_title(profile: &Profile, source: &SourceRef, lang: Lang) -> Option<(String, String, String)> {
    let (title, meta) = text::item_title_meta(profile, source, lang)?;
    let name = text::item_source_name(profile, source)?;
    let section = match source.kind {
        ProfileItemKind::Experience => ResumeSection::Experience,
        ProfileItemKind::Project => ResumeSection::Projects,
        ProfileItemKind::Education => ResumeSection::Education,
        _ => ResumeSection::Languages,
    };
    let path = format!("{} › {} › {name}", lang.pick("Perfil", "Profile"), text::section_title(section, lang));
    Some(match source.kind {
        ProfileItemKind::Experience => {
            // "Cargo · Empresa" and "período · local" as in the canvas
            let e = profile.experience(&source.id)?;
            let period = apply_nook_core::resumes::format_experience_period(e.start, e.end, e.current, text::core_lang(lang));
            let meta = [Some(period), e.location.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            (format!("{} · {}", e.role, e.org), meta, path)
        }
        _ => (title, meta, path),
    })
}

fn fill_draft(st: &ReviewState, rev: &Revision, diff: &RevisionDiff, profile: &Profile, stale: &[SourceRef], lang: Lang) {
    let n = rev.content.item_count();
    st.set_draft_meta(
        format!(
            "{n} {} · {}",
            match lang {
                Lang::PtBr => i18n::plural(n as i64, "item do perfil", "itens do perfil"),
                Lang::EnUs => i18n::plural(n as i64, "profile item", "profile items"),
            },
            text::resume_lang_name(rev.lang, lang)
        )
        .into(),
    );
    let id = &profile.identity;
    st.set_contact_name(id.display_name.clone().into());
    st.set_contact_headline(id.headline.clone().unwrap_or_default().into());
    let c = &rev.content.contact;
    let mut line: Vec<String> = Vec::new();
    for (on, v) in [(c.email, &id.email), (c.phone, &id.phone), (c.location, &id.location)] {
        if let (true, Some(v)) = (on, v) {
            line.push(v.clone());
        }
    }
    line.extend(c.link_ids.iter().filter_map(|l| profile.links.iter().find(|x| &x.id == l)).map(|l| l.url.clone()));
    st.set_contact_line(line.join(" · ").into());

    let changed_suffix = lang.pick(" (mudou no perfil depois deste rascunho)", " (changed in the profile after this draft)");
    let sections: Vec<ReviewSection> = rev
        .content
        .sections
        .iter()
        .filter(|s| section_index(s.kind) >= 0)
        .filter_map(|s| {
            let title = text::section_title(s.kind, lang).to_uppercase();
            if s.kind == ResumeSection::Skills {
                let mut chips: Vec<ReviewChip> = s
                    .items
                    .iter()
                    .filter_map(|i| profile.skill(&i.source.id))
                    .map(|sk| ReviewChip { name: sk.name.clone().into(), change: if diff.skills_added.contains(&sk.id) { 1 } else { 0 } })
                    .collect();
                chips.extend(diff.skills_removed.iter().filter_map(|id| profile.skill(id)).map(|sk| ReviewChip { name: sk.name.clone().into(), change: 2 }));
                if chips.is_empty() {
                    return None;
                }
                return Some(ReviewSection { title: title.into(), skills: true, items: ModelRc::default(), chips: ModelRc::new(VecModel::from(chips)) });
            }
            let items: Vec<ReviewItem> = s
                .items
                .iter()
                .filter_map(|i| {
                    let (title, meta, mut source) = review_title(profile, &i.source, lang)?;
                    if stale.contains(&i.source) {
                        source.push_str(changed_suffix);
                    }
                    let change = if diff.added.contains(&i.source) {
                        1
                    } else if diff.adjusted.contains(&i.source) {
                        2
                    } else {
                        0
                    };
                    Some(ReviewItem {
                        kind: section_index(s.kind),
                        id: i.source.id.clone().into(),
                        title: title.into(),
                        meta: meta.into(),
                        text: item_text(profile, &i.source, i.adjusted_text.as_ref()).into(),
                        change,
                        can_edit: matches!(s.kind, ResumeSection::Experience | ResumeSection::Projects),
                        source: source.into(),
                    })
                })
                .collect();
            (!items.is_empty()).then(|| ReviewSection { title: title.into(), skills: false, items: ModelRc::new(VecModel::from(items)), chips: ModelRc::default() })
        })
        .collect();
    st.set_sections(ModelRc::new(VecModel::from(sections)));
}

fn fill_approval(st: &ReviewState, ctx: &Rc<AppCtx>, rev: &Revision, gap_count: usize, offset: chrono::FixedOffset, today: chrono::NaiveDate, lang: Lang) {
    let n = rev.content.item_count();
    let content = match lang {
        Lang::PtBr => format!("{n} {}", i18n::plural(n as i64, "item do perfil", "itens do perfil")),
        Lang::EnUs => format!("{n} {}", i18n::plural(n as i64, "profile item", "profile items")),
    };
    st.set_fact_content(content.clone().into());
    let lang_name = text::resume_lang_name(rev.lang, lang);
    st.set_fact_lang(lang_name.into());
    st.set_fact_layout(lang.pick("Uma coluna, modelo Clássico", "One column, Classic template").into());
    let desc_id = rev.approval.as_ref().map(|a| a.description_id.clone()).unwrap_or_else(|| {
        ctx.store.current_description(&rev.application_id).ok().flatten().map(|d| d.id)
    });
    let desc_number = desc_id.and_then(|id| ctx.store.get_description(&id).ok()).map(|d| d.number);
    st.set_fact_desc(
        match (desc_number, lang) {
            (Some(v), Lang::PtBr) => format!("Versão {v} do anúncio"),
            (Some(v), Lang::EnUs) => format!("Job ad version {v}"),
            (None, _) => lang.pick("Sem descrição cadastrada", "No description registered").to_string(),
        }
        .into(),
    );
    match &rev.approval {
        Some(a) => {
            st.set_approved_text(
                format!("{} {}", lang.pick("Aprovada por você", "Approved by you"), text::when_text(a.approved_at, offset, today, lang)).into(),
            );
            st.set_reference(ctx.store.revision_reference(&rev.id).unwrap_or_default().into());
        }
        None => {
            st.set_approved_text("".into());
            st.set_reference("".into());
        }
    }
    st.set_confirm_title(
        match lang {
            Lang::PtBr => format!("Aprovar a versão {}?", rev.number),
            Lang::EnUs => format!("Approve version {}?", rev.number),
        }
        .into(),
    );
    let desc = match (desc_number, lang) {
        (Some(v), Lang::PtBr) => format!("a versão {v} do anúncio"),
        (Some(v), Lang::EnUs) => format!("version {v} of the job ad"),
        (None, Lang::PtBr) => "a ausência de descrição da vaga".into(),
        (None, Lang::EnUs) => "the missing job description".into(),
    };
    let gaps = match (gap_count, lang) {
        (0, Lang::PtBr) => "Não há lacunas pela seleção.".to_string(),
        (0, Lang::EnUs) => "There are no gaps in the selection.".to_string(),
        (g, Lang::PtBr) => format!(
            "Ainda há {g} {}, que também {} no relatório depois da geração.",
            i18n::plural(g as i64, "lacuna", "lacunas"),
            i18n::plural(g as i64, "aparece", "aparecem")
        ),
        (g, Lang::EnUs) => format!("There {} still {g} {}, also shown in the report after the generation.", i18n::plural(g as i64, "is", "are"), i18n::plural(g as i64, "gap", "gaps")),
    };
    st.set_confirm_text(
        match lang {
            Lang::PtBr => format!(
                "A aprovação fixa o conteúdo ({content}), o idioma {lang_name}, o layout Clássico em uma coluna e {desc}. {gaps} Você pode aprovar assim mesmo ou voltar para a montagem."
            ),
            Lang::EnUs => format!(
                "The approval fixes the content ({content}), the language {lang_name}, the one-column Classic layout and {desc}. {gaps} You can approve anyway or go back to the builder."
            ),
        }
        .into(),
    );
}

/// Guidance of one gap and which link it offers (1 notifications, 2 profile).
fn gap_text(g: &Gap, lang: Lang) -> (String, i32) {
    let missing = text::join_names(&g.missing, lang);
    if g.status == SelectionStatus::Partial && g.missing.is_empty() && !g.listed_only.is_empty() {
        let listed = text::join_names(&g.listed_only, lang);
        return (
            match lang {
                Lang::PtBr => format!("{listed} só aparece na lista de competências. Descreva como você usou numa experiência ou projeto."),
                Lang::EnUs => format!("{listed} only appears in the skills list. Describe how you used it in an experience or project."),
            },
            2,
        );
    }
    if g.agent_suggestion_pending {
        return (
            match lang {
                Lang::PtBr => format!("{missing} não tem evidência no perfil. O agente sugeriu essa competência e a sugestão espera sua decisão nas notificações."),
                Lang::EnUs => format!("{missing} has no evidence in the profile. The agent suggested this skill and the suggestion awaits your decision in the notifications."),
            },
            1,
        );
    }
    match g.status {
        SelectionStatus::NoEvidence => (
            match lang {
                Lang::PtBr => format!("{missing} não tem evidência no perfil. Se você tem essa experiência, registre no perfil antes de aprovar."),
                Lang::EnUs => format!("{missing} has no evidence in the profile. If you have this experience, add it to the profile before approving."),
            },
            2,
        ),
        SelectionStatus::Partial => (
            match lang {
                Lang::PtBr => format!("Parte do ponto está no rascunho. Falta: {missing}. Inclua na montagem o que já está no perfil, ou registre no perfil o que você tem."),
                Lang::EnUs => format!("Part of this point is in the draft. Missing: {missing}. Include in the builder what is already in the profile, or add to the profile what you have."),
            },
            2,
        ),
        SelectionStatus::OutOfSelection => (
            match lang {
                Lang::PtBr => format!("O perfil confirma {missing}, mas este rascunho não inclui. Volte para a montagem para incluir."),
                Lang::EnUs => format!("The profile confirms {missing}, but this draft does not include it. Go back to the builder to include it."),
            },
            0,
        ),
        _ => (
            lang.pick(
                "Está fora das regras de sugestão. Confira se alguma experiência do rascunho atende e se o texto deixa isso claro.",
                "Outside the suggestion rules. Check whether an experience in the draft meets it and whether the text makes that clear.",
            )
            .into(),
            0,
        ),
    }
}

fn fill_gaps(st: &ReviewState, gaps: &[Gap], comparison: Option<&RequirementsView>, lang: Lang) {
    let note = match comparison {
        Some(RequirementsView::Unavailable(ComparisonUnavailable::NoDescription)) => lang.pick(
            "Sem a descrição da vaga, não há requisitos para comparar. Cadastre a descrição no detalhe da candidatura.",
            "Without the job description there are no requirements to compare. Add the description in the application detail.",
        ),
        Some(RequirementsView::Unavailable(ComparisonUnavailable::LanguageUndetermined)) => lang.pick(
            "O idioma da vaga não foi confirmado. Confirme na montagem para ver as lacunas.",
            "The job language was not confirmed. Confirm it in the builder to see the gaps.",
        ),
        Some(RequirementsView::Unavailable(ComparisonUnavailable::LanguageMismatch { .. })) => lang.pick(
            "A vaga e o currículo estão em idiomas diferentes, então a comparação fica indisponível.",
            "The job and the resume are in different languages, so the comparison is unavailable.",
        ),
        _ if gaps.is_empty() => lang.pick(
            "Nenhuma lacuna: todos os pontos da vaga têm evidência neste rascunho.",
            "No gaps: every point of the job has evidence in this draft.",
        ),
        _ => lang.pick(
            "Pontos da vaga que este rascunho não sustenta. O currículo só usa fatos confirmados no perfil.",
            "Points of the job this draft does not support. The resume only uses facts confirmed in the profile.",
        ),
    };
    st.set_gaps_note(note.into());
    let rows: Vec<ReviewGap> = gaps
        .iter()
        .map(|g| {
            let (t, link) = gap_text(g, lang);
            ReviewGap {
                kind: text::gap_kind(g.requirement.kind, lang).into(),
                quote: g.requirement.excerpt.clone().into(),
                text: t.into(),
                link,
                status: text::selection_status(g.status, lang).1.into(),
            }
        })
        .collect();
    st.set_gaps(ModelRc::new(VecModel::from(rows)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_labels_agree_in_gender_and_number() {
        assert_eq!(change_label(ProfileItemKind::Project, 1, true, Lang::PtBr), "1 projeto incluído");
        assert_eq!(change_label(ProfileItemKind::Skill, 3, true, Lang::PtBr), "3 competências incluídas");
        assert_eq!(change_label(ProfileItemKind::Skill, 1, false, Lang::PtBr), "1 competência removida");
        assert_eq!(change_label(ProfileItemKind::Language, 2, false, Lang::EnUs), "2 languages removed");
    }

    #[test]
    fn summary_lists_added_removed_and_adjusted() {
        let diff = RevisionDiff {
            previous_revision_id: Some("r".into()),
            previous_number: Some(2),
            added: vec![SourceRef::new(ProfileItemKind::Project, "p")],
            removed: vec![],
            adjusted: vec![SourceRef::new(ProfileItemKind::Experience, "e")],
            skills_added: vec!["a".into(), "b".into()],
            skills_removed: vec!["c".into()],
        };
        assert_eq!(
            change_summary(&diff, Lang::PtBr),
            ["1 projeto incluído", "2 competências incluídas", "1 competência removida", "1 texto ajustado"]
        );
    }
}
