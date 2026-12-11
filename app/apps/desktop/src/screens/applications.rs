//! Candidaturas list (06-lista-de-candidaturas.md): status tabs, next-action filters,
//! search, sortable table and "Nova candidatura".
//!
//! Also hosts the helpers shared with Início and Arquivadas: status mapping, the
//! "Currículo" column texts, the place line and the creation flow with duplicate check.

use std::rc::Rc;

use apply_nook_core::actions::{Focus, NextAction};
use apply_nook_core::applications::{AlreadySent, CreateOutcome, DuplicateMatch, DuplicateMatchKind, NewApplication};
use apply_nook_core::dashboard::{ApplicationRow, ListQuery, ResumeSummary, ResumeSummaryState, StatusTab};
use apply_nook_core::{ApplicationStatus, CoreError, Origin, WorkMode};
use chrono::NaiveDate;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{AppRow, AppStatus, AppWindow, ApplicationsState, DupItem, NavParams, WhenTone};

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ApplicationsState>();
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_filters_changed(move || {
            if let Some(app) = weak.upgrade() {
                refresh(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        st.on_open_new(move || {
            let Some(app) = weak.upgrade() else { return };
            let st = app.global::<ApplicationsState>();
            st.set_na_role("".into());
            st.set_na_company("".into());
            st.set_na_url("".into());
            st.set_na_description("".into());
            st.set_na_sent(false);
            st.set_na_role_error("".into());
            st.set_na_company_error("".into());
            st.set_na_error("".into());
            st.set_new_open(true);
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_create(move |force| {
            if let Some(app) = weak.upgrade() {
                create_from_drawer(&app, &ctx, force);
            }
        });
    }
}

/// Opening the list: the next-action filter (Início cards) and the status tab (e.g.
/// "Ver em Candidaturas" from Arquivadas) come from the route; the rest returns to defaults.
pub fn enter(app: &AppWindow, ctx: &Rc<AppCtx>, params: &NavParams) {
    let st = app.global::<ApplicationsState>();
    st.set_tab(params.tab.clamp(0, 6));
    st.set_focus(params.focus.clamp(0, 4));
    st.set_query("".into());
    st.set_sort_col(2);
    st.set_sort_desc(false);
    st.set_done_text("".into());
    refresh(app, ctx);
}

// ------------------------------------------------------------------ shared helpers

/// Core status → Slint status.
pub fn app_status(s: ApplicationStatus) -> AppStatus {
    match s {
        ApplicationStatus::Saved => AppStatus::Saved,
        ApplicationStatus::Preparing => AppStatus::Preparing,
        ApplicationStatus::Sent => AppStatus::Sent,
        ApplicationStatus::InProcess => AppStatus::InProcess,
        ApplicationStatus::Offer => AppStatus::Offer,
        ApplicationStatus::Closed => AppStatus::Closed,
    }
}

fn work_mode_label(m: WorkMode, lang: Lang) -> &'static str {
    match m {
        WorkMode::Remote => lang.pick("Remoto", "Remote"),
        WorkMode::Hybrid => lang.pick("Híbrido", "Hybrid"),
        WorkMode::OnSite => lang.pick("Presencial", "On-site"),
    }
}

/// "Híbrido, São Paulo". The location is skipped when it only repeats the work mode
/// ("Remoto" + "Remote").
pub fn place_text(mode: Option<WorkMode>, location: Option<&str>, lang: Lang) -> String {
    let loc = location.map(str::trim).filter(|l| !l.is_empty());
    let Some(m) = mode else { return loc.unwrap_or_default().to_string() };
    let label = work_mode_label(m, lang);
    let repeats = loc.is_some_and(|l| {
        [work_mode_label(m, Lang::PtBr), work_mode_label(m, Lang::EnUs)].iter().any(|x| x.eq_ignore_ascii_case(l))
    });
    match loc {
        Some(l) if !repeats => format!("{label}, {l}"),
        _ => label.to_string(),
    }
}

/// "Quintal Tech · Híbrido, Belo Horizonte" (company alone when there is no place).
pub fn company_line(company: &str, place: &str) -> String {
    if place.is_empty() { company.to_string() } else { format!("{company} · {place}") }
}

/// "Currículo" column: (main line, second line). `generating_note` replaces the second
/// line while a generation is open (Arquivadas words it differently).
pub fn resume_texts(r: &ResumeSummary, today: NaiveDate, lang: Lang) -> (String, String) {
    let version = |n: Option<u32>, pt: &str, en: &str| match n {
        Some(n) => match lang {
            Lang::PtBr => format!("Versão {n} · {pt}"),
            Lang::EnUs => format!("Version {n} · {en}"),
        },
        None => lang.pick("Envio informado", "Submission reported").to_string(),
    };
    let (main, note) = match r.state {
        ResumeSummaryState::None => (lang.pick("Sem currículo", "No resume").to_string(), String::new()),
        ResumeSummaryState::DraftPendingReview => (
            lang.pick("Rascunho pendente de revisão", "Draft pending review").to_string(),
            r.version_number
                .map(|n| match lang {
                    Lang::PtBr => format!("Versão {n}"),
                    Lang::EnUs => format!("Version {n}"),
                })
                .unwrap_or_default(),
        ),
        ResumeSummaryState::ApprovalWithdrawn => (
            version(r.version_number, "aprovação retirada", "approval withdrawn"),
            lang.pick("Revise e aprove de novo", "Review and approve again").to_string(),
        ),
        ResumeSummaryState::Approved => (
            version(r.version_number, "aprovada", "approved"),
            lang.pick("Pronta para gerar o PDF", "Ready to generate the PDF").to_string(),
        ),
        ResumeSummaryState::Presumed => (
            version(r.version_number, "presumida", "presumed"),
            lang.pick("Detalhes do envio pendentes", "Submission details pending").to_string(),
        ),
        ResumeSummaryState::Sent => (version(r.version_number, "enviada", "submitted"), sent_note(r, today, lang)),
    };
    if r.generating {
        return (main, lang.pick("Gerando PDF no serviço MCP", "Generating PDF in the MCP service").to_string());
    }
    (main, note)
}

/// "Via LinkedIn em 18 nov" / "Enviada em 18 nov" / "Falta indicar o arquivo enviado".
fn sent_note(r: &ResumeSummary, today: NaiveDate, lang: Lang) -> String {
    let Some(s) = &r.submission else { return String::new() };
    if s.document_pending {
        return lang.pick("Falta indicar o arquivo enviado", "Sent file still to identify").to_string();
    }
    let date = s.sent_on.map(|d| i18n::short_date(d, today, lang));
    let channel = s.channel.as_deref().map(str::trim).filter(|c| !c.is_empty());
    match (channel, date, lang) {
        (Some(c), Some(d), Lang::PtBr) => format!("Via {c} em {d}"),
        (Some(c), Some(d), Lang::EnUs) => format!("Via {c} on {d}"),
        (Some(c), None, _) => format!("{} {c}", lang.pick("Via", "Via")),
        (None, Some(d), Lang::PtBr) => format!("Enviada em {d}"),
        (None, Some(d), Lang::EnUs) => format!("Sent on {d}"),
        (None, None, _) => lang.pick("Data e canal não informados", "Date and channel not informed").to_string(),
    }
}

/// Description of a next action (untitled steps get the localized placeholder).
fn next_text(n: &NextAction, lang: Lang) -> String {
    if n.description.trim().is_empty() {
        lang.pick("Etapa sem título", "Untitled step").to_string()
    } else {
        n.description.clone()
    }
}

/// Friendly message for an unexpected core error (never shows raw errors).
pub fn error_text(e: &CoreError, lang: Lang) -> String {
    match e {
        CoreError::NotFound { .. } => {
            lang.pick("Este registro não existe mais. A tela foi atualizada.", "This record no longer exists. The screen was updated.")
        }
        CoreError::Conflict { .. } => lang.pick(
            "Os dados mudaram enquanto você editava. A tela foi atualizada; confira e tente de novo.",
            "The data changed while you were editing. The screen was updated; check and try again.",
        ),
        _ => lang.pick(
            "Não foi possível salvar agora. Tente de novo em alguns segundos.",
            "Could not save right now. Try again in a few seconds.",
        ),
    }
    .to_string()
}

// ------------------------------------------------------------------ creation

/// Fields of the quick add / "Nova candidatura".
pub struct CreateInput {
    pub title: String,
    pub company: String,
    pub url: String,
    pub description: String,
    pub already_sent: bool,
}

pub enum CreateResult {
    /// Created: (id, "Candidatura adicionada: role · company").
    Created(String, String),
    /// Required fields missing: (title error, company error).
    Invalid(String, String),
    Duplicates(Vec<DupItem>),
    Failed(String),
}

/// Validates and creates an application (`force` skips the duplicate check, after the
/// person chose "Criar mesmo assim").
pub fn create_application(ctx: &AppCtx, input: CreateInput, force: bool) -> CreateResult {
    let lang = ctx.lang();
    let (title, company) = (input.title.trim().to_string(), input.company.trim().to_string());
    if title.is_empty() || company.is_empty() {
        let req = lang.pick("Campo obrigatório.", "Required field.");
        let err = |empty: bool| if empty { req.to_string() } else { String::new() };
        return CreateResult::Invalid(err(title.is_empty()), err(company.is_empty()));
    }
    let opt = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    let new = NewApplication {
        title: title.clone(),
        company: company.clone(),
        url: opt(input.url),
        description: opt(input.description),
        already_sent: input.already_sent.then(AlreadySent::default),
        ..Default::default()
    };
    let created = if force {
        ctx.store.create_application(new, &Origin::Ui).map(|a| Ok(a.id))
    } else {
        ctx.store.create_application_checked(new, &Origin::Ui).map(|o| match o {
            CreateOutcome::Created { application } => Ok(application.id),
            CreateOutcome::PossibleDuplicates { matches } => Err(matches),
        })
    };
    match created {
        Ok(Ok(id)) => CreateResult::Created(
            id,
            format!("{} {title} · {company}", lang.pick("Candidatura adicionada:", "Application added:")),
        ),
        Ok(Err(matches)) => {
            CreateResult::Duplicates(matches.iter().map(|m| dup_item(m, ctx.today(), ctx, lang)).collect())
        }
        Err(e) => CreateResult::Failed(error_text(&e, lang)),
    }
}

fn dup_item(m: &DuplicateMatch, today: NaiveDate, ctx: &AppCtx, lang: Lang) -> DupItem {
    let created = i18n::short_date(ctx.store.clock().local_date(m.created_at), today, lang);
    let mut meta = format!(
        "{} · {} {created}",
        i18n::status_label(app_status(m.status), lang),
        lang.pick("cadastrada em", "added on")
    );
    if m.archived {
        meta.push_str(lang.pick(" · arquivada", " · archived"));
    }
    if m.matched_by == DuplicateMatchKind::Url {
        meta.push_str(lang.pick(" · mesmo link", " · same link"));
    }
    DupItem { id: m.application_id.clone().into(), title: format!("{} · {}", m.title, m.company).into(), meta: meta.into() }
}

fn create_from_drawer(app: &AppWindow, ctx: &Rc<AppCtx>, force: bool) {
    let st = app.global::<ApplicationsState>();
    let input = CreateInput {
        title: st.get_na_role().into(),
        company: st.get_na_company().into(),
        url: st.get_na_url().into(),
        description: st.get_na_description().into(),
        already_sent: st.get_na_sent(),
    };
    st.set_na_role_error("".into());
    st.set_na_company_error("".into());
    st.set_na_error("".into());
    st.set_dup_open(false);
    match create_application(ctx, input, force) {
        CreateResult::Created(id, text) => {
            st.set_new_open(false);
            st.set_done_text(text.into());
            st.set_done_id(id.into());
            crate::app::refresh_current(app, ctx);
        }
        CreateResult::Invalid(t, c) => {
            st.set_na_role_error(t.into());
            st.set_na_company_error(c.into());
        }
        CreateResult::Duplicates(items) => {
            st.set_dup_items(ModelRc::new(VecModel::from(items)));
            st.set_dup_open(true);
        }
        CreateResult::Failed(msg) => st.set_na_error(msg.into()),
    }
}

// ------------------------------------------------------------------ list

const TABS: [StatusTab; 7] = [
    StatusTab::Active,
    StatusTab::Saved,
    StatusTab::Preparing,
    StatusTab::Sent,
    StatusTab::InProcess,
    StatusTab::Offer,
    StatusTab::Closed,
];
const FOCUS: [Focus; 5] = [Focus::Any, Focus::Overdue, Focus::Today, Focus::Next7, Focus::ToDocument];

fn status_rank(s: ApplicationStatus) -> usize {
    ApplicationStatus::ACTIVE.iter().position(|x| *x == s).unwrap_or(5)
}

/// Re-sorts the core rows (already ordered by next action) for the other columns.
fn sort_rows(rows: &mut [ApplicationRow], col: i32, desc: bool) {
    match col {
        0 => rows.sort_by_key(|r| r.title.to_lowercase()),
        1 => rows.sort_by(|a, b| status_rank(a.status).cmp(&status_rank(b.status)).then(a.title.cmp(&b.title))),
        4 => rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
        _ => {}
    }
    if desc {
        rows.reverse();
    }
}

fn to_row(r: &ApplicationRow, ctx: &AppCtx, today: NaiveDate, lang: Lang) -> AppRow {
    let (next, when, when_tone) = match &r.next_action {
        Some(n) => {
            let (when, tone) = match n.due_date {
                Some(d) => i18n::due_text(d, n.due_time.map(|t| d.and_time(t)), today, lang),
                None => (lang.pick("Sem data", "No date").to_string(), WhenTone::Neutral),
            };
            (next_text(n, lang), when, tone)
        }
        None if r.status == ApplicationStatus::Closed => (String::new(), String::new(), WhenTone::Neutral),
        None => (lang.pick("Nenhuma ação pendente", "No pending action").to_string(), String::new(), WhenTone::Neutral),
    };
    let (cv, cv_note) = resume_texts(&r.resume, today, lang);
    let place = place_text(r.work_mode, r.location.as_deref(), lang);
    AppRow {
        id: r.id.clone().into(),
        role: r.title.clone().into(),
        company: r.company.clone().into(),
        meta: place.into(),
        status: app_status(r.status),
        done: r.progress.done as i32,
        total: r.progress.total as i32,
        next: next.into(),
        when: when.into(),
        when_tone,
        cv: cv.into(),
        cv_note: cv_note.into(),
        cv_none: matches!(r.resume.state, ResumeSummaryState::None),
        updated: i18n::relative_day(ctx.store.clock().local_date(r.updated_at), today, lang).into(),
    }
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ApplicationsState>();
    let lang = ctx.lang();
    let today = ctx.today();
    let query = ListQuery {
        status: TABS[st.get_tab().clamp(0, 6) as usize],
        focus: FOCUS[st.get_focus().clamp(0, 4) as usize],
        search: st.get_query().to_string(),
    };
    let Ok(mut list) = ctx.store.list_applications(&query) else { return };
    sort_rows(&mut list.rows, st.get_sort_col(), st.get_sort_desc());

    let rows: Vec<AppRow> = list.rows.iter().map(|r| to_row(r, ctx, today, lang)).collect();
    let tab_counts: Vec<i32> =
        TABS.iter().map(|t| list.status_counts.get(t).copied().unwrap_or(0) as i32).collect();
    let fc = list.focus_counts;
    let any = list.status_counts.get(&StatusTab::Active).copied().unwrap_or(0);
    let focus_counts = vec![any, fc.overdue, fc.today, fc.next7, fc.to_document];

    st.set_rows(ModelRc::new(VecModel::from(rows)));
    st.set_tab_counts(ModelRc::new(VecModel::from(tab_counts)));
    st.set_focus_counts(ModelRc::new(VecModel::from(focus_counts.into_iter().map(|n| n as i32).collect::<Vec<_>>())));
    st.set_active_count(list.active_count as i32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use apply_nook_core::dashboard::SubmissionBrief;
    use apply_nook_core::submissions::SubmissionState;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn summary(state: ResumeSummaryState, n: Option<u32>) -> ResumeSummary {
        ResumeSummary { version_number: n, state, submission: None, generating: false }
    }

    #[test]
    fn places() {
        assert_eq!(place_text(Some(WorkMode::Hybrid), Some("São Paulo"), Lang::PtBr), "Híbrido, São Paulo");
        assert_eq!(place_text(Some(WorkMode::Remote), Some("Remote"), Lang::PtBr), "Remoto");
        assert_eq!(place_text(Some(WorkMode::OnSite), None, Lang::EnUs), "On-site");
        assert_eq!(place_text(None, Some("Recife"), Lang::PtBr), "Recife");
        assert_eq!(company_line("Ipê Bank", ""), "Ipê Bank");
    }

    #[test]
    fn resume_column() {
        let today = d(2025, 12, 3);
        assert_eq!(resume_texts(&summary(ResumeSummaryState::None, None), today, Lang::PtBr), ("Sem currículo".into(), "".into()));
        assert_eq!(
            resume_texts(&summary(ResumeSummaryState::Approved, Some(2)), today, Lang::EnUs).0,
            "Version 2 · approved"
        );
        let mut sent = summary(ResumeSummaryState::Sent, Some(2));
        sent.submission = Some(SubmissionBrief {
            submission_id: "s".into(),
            state: SubmissionState::Documented,
            sent_on: Some(d(2025, 11, 18)),
            channel: Some("E-mail".into()),
            details_pending: false,
            document_pending: false,
            external_file_name: None,
        });
        assert_eq!(resume_texts(&sent, today, Lang::PtBr), ("Versão 2 · enviada".into(), "Via E-mail em 18 nov".into()));
        sent.generating = true;
        assert_eq!(resume_texts(&sent, today, Lang::PtBr).1, "Gerando PDF no serviço MCP");
    }
}
