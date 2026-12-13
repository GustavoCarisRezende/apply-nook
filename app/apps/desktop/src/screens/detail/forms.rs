//! Header actions and the dialogs/drawers of the detail screen: status, archive/restore,
//! delete, open the ad, next action, feedback, description, generation, submissions and
//! job details.

use std::rc::Rc;

use apply_nook_core::actions::{ActionInput, CompletedNext, NextActionSource};
use apply_nook_core::applications::{ApplicationPatch, NewFeedback};
use apply_nook_core::steps::StepEdit;
use apply_nook_core::submissions::{DocumentRef, SubmissionDetails};
use apply_nook_core::{ApplicationStatus, Lang as CoreLang, Origin};
use chrono::NaiveDate;
use slint::ComponentHandle;

use super::fill::{is_web_url, strings};
use super::format::{self as fmt, CLOSE_REASONS, MODES, STATUS_ORDER};
use super::{app_id, confirm, done, local, report};
use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{nav, AppWindow, DetailState, NavParams, Page};

pub(super) fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    on!(app, ctx, on_open_url, |a, c| open_url(a, c));
    on!(app, ctx, on_open_status, |a, c| open_status(a, c));
    on!(app, ctx, on_save_status, |a, c| save_status(a, c));
    on!(app, ctx, on_archive, |a, c| archive(a, c, true));
    on!(app, ctx, on_restore, |a, c| archive(a, c, false));
    on!(app, ctx, on_delete_app, |a, c| delete(a, c));
    on!(app, ctx, on_open_next_editor, |a, c, adding| open_next(a, c, adding));
    on!(app, ctx, on_save_next, |a, c| save_next(a, c));
    on!(app, ctx, on_complete_next, |a, c| complete_next(a, c));
    on!(app, ctx, on_open_feedback, |a, c| open_feedback(a, c));
    on!(app, ctx, on_save_feedback, |a, c| save_feedback(a, c));
    on!(app, ctx, on_confirm_lang, |a, c, pt| confirm_lang(a, c, pt));
    on!(app, ctx, on_open_desc_editor, |a, c| open_desc(a, c));
    on!(app, ctx, on_save_description, |a, c| save_desc(a, c));
    on!(app, ctx, on_cancel_generation, |a, c| cancel_generation(a, c));
    on!(app, ctx, on_restart_generation, |a, c| restart_generation(a, c));
    on!(app, ctx, on_open_submission, |a, c, mode, id| open_submission(a, c, mode, &id));
    on!(app, ctx, on_save_submission, |a, c| save_submission(a, c));
    on!(app, ctx, on_discard_submission, |a, c, id| discard_submission(a, c, &id));
    on!(app, ctx, on_open_details, |a, c| open_details(a, c));
    on!(app, ctx, on_save_details, |a, c| save_details(a, c));
}

fn st(app: &AppWindow) -> DetailState<'_> {
    app.global::<DetailState>()
}

/// Version of the application last read (optimistic concurrency).
fn version() -> Option<i64> {
    local(|l| l.detail.as_ref().map(|d| d.application.version))
}

fn with_detail<R>(f: impl FnOnce(&apply_nook_core::dashboard::ApplicationDetail) -> R) -> Option<R> {
    local(|l| l.detail.as_ref().map(f))
}

/// Optional date typed in a DateField: Ok(None) when empty, Err when invalid.
fn typed_date(text: &str, lang: Lang) -> Result<Option<NaiveDate>, ()> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        i18n::parse_date(text, lang, false).map(Some).ok_or(())
    }
}

fn opt(text: slint::SharedString) -> Option<String> {
    Some(text.trim().to_string()).filter(|s| !s.is_empty())
}

// ------------------------------------------------------------------ header

/// Opens the job ad in the system browser (http/https only).
fn open_url(_app: &AppWindow, _ctx: &Rc<AppCtx>) {
    let Some(url) = with_detail(|d| d.application.url.clone()).flatten().filter(|u| is_web_url(u)) else { return };
    #[cfg(target_os = "windows")]
    let r = apply_nook_core::util::quiet_command("cmd").args(["/C", "start", "", &url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    if let Err(e) = r {
        eprintln!("could not open the browser: {e}");
    }
}

fn open_status(app: &AppWindow, _ctx: &Rc<AppCtx>) {
    let Some((status, reason)) = with_detail(|d| (d.application.status, d.application.close_reason)) else { return };
    let s = st(app);
    s.set_status_index(STATUS_ORDER.iter().position(|x| *x == status).unwrap_or(0) as i32);
    s.set_close_reason_index(reason.and_then(|r| CLOSE_REASONS.iter().position(|x| *x == r)).map(|i| i as i32).unwrap_or(-1));
    s.set_status_note("".into());
    s.set_close_reason_error("".into());
    s.set_status_open(true);
}

fn save_status(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let s = st(app);
    let lang = ctx.lang();
    let to = STATUS_ORDER[s.get_status_index().clamp(0, 5) as usize];
    let reason = (to == ApplicationStatus::Closed)
        .then(|| CLOSE_REASONS.get(s.get_close_reason_index().max(-1) as usize).copied())
        .flatten();
    if to == ApplicationStatus::Closed && reason.is_none() {
        s.set_close_reason_error(lang.pick("Escolha o motivo do encerramento.", "Choose why it was closed.").into());
        return;
    }
    let same = with_detail(|d| d.application.status == to && d.application.close_reason == reason).unwrap_or(false);
    let note = opt(s.get_status_note());
    s.set_status_open(false);
    if same && note.is_none() {
        return;
    }
    match ctx.store.change_status(&app_id(), version(), to, reason, note, &Origin::Ui) {
        Ok(_) => {
            let t = format!("{} {}.", lang.pick("Situação alterada para", "Status changed to"), fmt::status_name(to, lang));
            confirm(app, &t, "");
            done(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}

fn archive(app: &AppWindow, ctx: &Rc<AppCtx>, archive: bool) {
    let lang = ctx.lang();
    let id = app_id();
    let r = if archive { ctx.store.archive_application(&id, &Origin::Ui) } else { ctx.store.unarchive_application(&id, &Origin::Ui) };
    match r {
        Ok(a) if archive => {
            let _ = a;
            confirm(app, lang.pick("Candidatura arquivada.", "Application archived."), lang.pick("Use Recuperar para devolvê-la à lista.", "Use Restore to bring it back to the list."));
            done(app, ctx);
        }
        Ok(a) => {
            let t = match lang {
                Lang::PtBr => format!("Ela voltou para a lista na situação {}.", fmt::status_name(a.status, lang)),
                Lang::EnUs => format!("It is back on the list as {}.", fmt::status_name(a.status, lang)),
            };
            confirm(app, lang.pick("Candidatura recuperada.", "Application restored."), &t);
            done(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}

/// "Excluir definitivamente": removes the application and returns to the list it came from.
fn delete(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let id = app_id();
    let archived = with_detail(|d| d.application.archived_at.is_some()).unwrap_or(false);
    st(app).set_delete_open(false);
    match ctx.store.delete_application(&id) {
        Ok(_) => {
            // The deleted detail must not come back through "back".
            ctx.history.borrow_mut().retain(|(p, params)| !(*p == Page::Detail && params.application_id == id.as_str()));
            let page = if archived { Page::Archived } else { Page::Applications };
            nav::go(app, ctx, page, NavParams::default(), false);
            crate::app::update_shell(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}

// ------------------------------------------------------------------ next action

fn open_next(app: &AppWindow, ctx: &Rc<AppCtx>, adding: bool) {
    let lang = ctx.lang();
    let s = st(app);
    let next = if adding { None } else { with_detail(|d| d.next_action.clone()).flatten() };
    s.set_next_adding(next.is_none());
    s.set_next_desc(next.as_ref().map(|n| n.description.clone()).unwrap_or_default().into());
    s.set_next_date(next.as_ref().and_then(|n| n.due_date).map(|d| fmt::date_input(d, lang)).unwrap_or_default().into());
    s.set_next_time(next.as_ref().and_then(|n| n.due_time).map(fmt::time_input).unwrap_or_default().into());
    s.set_next_desc_error("".into());
    s.set_next_time_error("".into());
    s.set_next_open(true);
}

fn save_next(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    let s = st(app);
    let desc = s.get_next_desc().trim().to_string();
    let date = typed_date(&s.get_next_date(), lang);
    let time = fmt::parse_time(&s.get_next_time());
    s.set_next_desc_error(if desc.is_empty() { lang.pick("Descreva a ação.", "Describe the action.") } else { "" }.into());
    let time_err = match (&date, &time) {
        (_, Err(_)) => lang.pick("Use o formato 15:00.", "Use the 15:00 format."),
        (Ok(None), Ok(Some(_))) => lang.pick("Informe a data para usar um horário.", "Enter a date to use a time."),
        _ => "",
    };
    s.set_next_time_error(time_err.into());
    let (Ok(date), Ok(time)) = (date, time) else { return };
    if desc.is_empty() || !time_err.is_empty() {
        return;
    }
    let id = app_id();
    let next = if s.get_next_adding() { None } else { with_detail(|d| d.next_action.clone()).flatten() };
    let result = match next.map(|n| n.source) {
        None => ctx
            .store
            .add_action(&id, ActionInput { description: desc, due_date: date, due_time: time, step_id: None }, &Origin::Ui)
            .map(|_| ()),
        Some(NextActionSource::Action { action_id }) => {
            let step_id = with_detail(|d| d.actions.iter().find(|a| a.id == action_id).and_then(|a| a.step_id.clone())).flatten();
            ctx.store
                .update_action(&action_id, ActionInput { description: desc, due_date: date, due_time: time, step_id })
                .map(|_| ())
        }
        Some(NextActionSource::Step { step_id }) => {
            let edits: Vec<StepEdit> = with_detail(|d| {
                d.steps
                    .iter()
                    .map(|s| {
                        let mut e = StepEdit::from(s);
                        if s.id == step_id {
                            e.title = desc.clone();
                            e.planned_date = date;
                            e.planned_time = time;
                        }
                        e
                    })
                    .collect()
            })
            .unwrap_or_default();
            ctx.store.save_steps(&id, edits, &Origin::Ui).map(|_| ())
        }
    };
    match result {
        Ok(()) => {
            s.set_next_open(false);
            done(app, ctx);
        }
        Err(e) => {
            s.set_next_open(false);
            report(app, ctx, &e);
        }
    }
}

/// "Marcar como concluída": completes the current step (→ comment dialog) or the action.
fn complete_next(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    match ctx.store.complete_next_action(&app_id(), &Origin::Ui) {
        Ok(CompletedNext::Step { step }) => {
            done(app, ctx);
            super::steps::open_comment(app, ctx, &step);
        }
        Ok(CompletedNext::Action { action }) => {
            let t = format!("{} {}.", lang.pick("Ação concluída:", "Action completed:"), action.description);
            confirm(app, &t, "");
            done(app, ctx);
        }
        Ok(CompletedNext::Nothing) => done(app, ctx),
        Err(e) => report(app, ctx, &e),
    }
}

// ------------------------------------------------------------------ feedback

fn open_feedback(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let s = st(app);
    s.set_fb_date(fmt::date_input(ctx.today(), ctx.lang()).into());
    s.set_fb_channel("".into());
    s.set_fb_content("".into());
    s.set_fb_error("".into());
    s.set_fb_open(true);
}

fn save_feedback(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    let s = st(app);
    let content = s.get_fb_content().trim().to_string();
    let date = typed_date(&s.get_fb_date(), lang);
    s.set_fb_error(if content.is_empty() { lang.pick("Escreva o que a empresa informou.", "Write what the company said.") } else { "" }.into());
    let Ok(Some(received_on)) = date else { return };
    if content.is_empty() {
        return;
    }
    let input = NewFeedback { received_on, channel: opt(s.get_fb_channel()), content };
    match ctx.store.add_feedback(&app_id(), input, &Origin::Ui) {
        Ok(_) => {
            s.set_fb_open(false);
            confirm(app, lang.pick("Retorno registrado.", "Reply recorded."), "");
            done(app, ctx);
        }
        Err(e) => {
            s.set_fb_open(false);
            report(app, ctx, &e);
        }
    }
}

// ------------------------------------------------------------------ description

fn confirm_lang(app: &AppWindow, ctx: &Rc<AppCtx>, pt: bool) {
    let Some(id) = with_detail(|d| d.description.as_ref().map(|x| x.id.clone())).flatten() else { return };
    let lang = if pt { CoreLang::PtBr } else { CoreLang::EnUs };
    match ctx.store.confirm_description_language(&id, lang, &Origin::Ui) {
        Ok(_) => done(app, ctx),
        Err(e) => report(app, ctx, &e),
    }
}

fn open_desc(app: &AppWindow, _ctx: &Rc<AppCtx>) {
    let s = st(app);
    let text = with_detail(|d| d.description.as_ref().map(|x| x.text.clone())).flatten().unwrap_or_default();
    s.set_desc_edit_text(text.into());
    s.set_desc_edit_error("".into());
    s.set_desc_edit_open(true);
}

fn save_desc(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    let s = st(app);
    let text = s.get_desc_edit_text().trim().to_string();
    if text.is_empty() {
        s.set_desc_edit_error(lang.pick("Cole o texto do anúncio.", "Paste the ad text.").into());
        return;
    }
    let unchanged = with_detail(|d| d.description.as_ref().is_some_and(|x| x.text.trim() == text)).unwrap_or(false);
    s.set_desc_edit_open(false);
    if unchanged {
        return;
    }
    let previous = with_detail(|d| d.description.as_ref().map(|x| x.number)).flatten();
    match ctx.store.set_description(&app_id(), &text, &Origin::Ui) {
        Ok(desc) => {
            let t = match lang {
                _ if previous == Some(desc.number) => {
                    lang.pick("Formatação salva. As aprovações continuam valendo.", "Formatting saved. The approvals are still valid.").to_string()
                }
                Lang::PtBr => format!("Descrição salva como versão {} do anúncio.", desc.number),
                Lang::EnUs => format!("Description saved as ad version {}.", desc.number),
            };
            confirm(app, &t, "");
            done(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}

// ------------------------------------------------------------------ generation

fn cancel_generation(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let jobs: Vec<String> = with_detail(|d| d.open_jobs.iter().map(|j| j.id.clone()).collect()).unwrap_or_default();
    for job in jobs {
        if let Err(e) = ctx.store.cancel_job(&job) {
            report(app, ctx, &e);
            return;
        }
    }
    done(app, ctx);
}

/// "Gerar o PDF de novo": a new request for the current approved version.
fn restart_generation(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let Some((rev, version)) = with_detail(|d| d.revisions.first().map(|r| (r.id.clone(), r.version))).flatten() else { return };
    match ctx.store.request_generation(&rev, Some(version)) {
        Ok(_) => done(app, ctx),
        Err(e) => report(app, ctx, &e),
    }
}

// ------------------------------------------------------------------ submissions

/// mode 0 register, 1 document a presumed submission, 2 complete the reference.
fn open_submission(app: &AppWindow, ctx: &Rc<AppCtx>, mode: i32, id: &str) {
    let lang = ctx.lang();
    let s = st(app);
    // Documents offered: versions with a generated PDF (latest generation), then approved
    // versions without one, then "Outro arquivo".
    let (labels, docs, sub) = with_detail(|d| {
        let mut labels = Vec::new();
        let mut docs = Vec::new();
        for rev in &d.revisions {
            let gen = d.generations.iter().filter(|g| g.revision_id == rev.id).max_by_key(|g| g.created_at);
            let file = gen.and_then(|g| d.downloads.iter().find(|dl| dl.generation_id == g.id && dl.completed_at.is_some()));
            let base = format!("{} {}", lang.pick("Versão", "Version"), rev.number);
            match (gen, file) {
                (Some(g), Some(f)) => {
                    labels.push(format!("{base} · {}", f.file_name));
                    docs.push(DocumentRef::Generation { generation_id: g.id.clone() });
                }
                (Some(g), None) => {
                    labels.push(format!("{base} · {}", lang.pick("PDF gerado", "PDF generated")));
                    docs.push(DocumentRef::Generation { generation_id: g.id.clone() });
                }
                (None, _) if rev.last_approval.is_some() => {
                    labels.push(base);
                    docs.push(DocumentRef::Revision { revision_id: rev.id.clone() });
                }
                _ => {}
            }
        }
        labels.push(lang.pick("Outro arquivo, fora do Apply Nook", "Another file, outside Apply Nook").to_string());
        docs.push(DocumentRef::ExternalFile { name: String::new() });
        (labels, docs, d.submissions.iter().find(|x| x.id == id).cloned())
    })
    .unwrap_or_default();
    let doc_index = sub.as_ref().and_then(|x| {
        docs.iter().position(|doc| match doc {
            DocumentRef::Generation { generation_id } => x.generation_id.as_deref() == Some(generation_id.as_str()),
            DocumentRef::Revision { revision_id } => x.revision_id.as_deref() == Some(revision_id.as_str()) && x.generation_id.is_none(),
            DocumentRef::ExternalFile { .. } => x.external_file_name.is_some(),
        })
    });
    s.set_sub_doc_options(strings(labels));
    s.set_sub_doc_index(doc_index.map(|i| i as i32).unwrap_or(-1));
    s.set_sub_ext_name(sub.as_ref().and_then(|x| x.external_file_name.clone()).unwrap_or_default().into());
    let date = sub.as_ref().and_then(|x| x.sent_on).or((mode == 0).then(|| ctx.today()));
    s.set_sub_date(date.map(|d| fmt::date_input(d, lang)).unwrap_or_default().into());
    s.set_sub_channel(sub.as_ref().and_then(|x| x.channel.clone()).unwrap_or_default().into());
    s.set_sub_note(sub.as_ref().and_then(|x| x.note.clone()).unwrap_or_default().into());
    s.set_sub_error("".into());
    s.set_sub_ext_error("".into());
    local(|l| {
        l.sub_target = (!id.is_empty()).then(|| id.to_string());
        l.sub_docs = docs;
    });
    s.set_sub_mode(mode);
    s.set_sub_open(true);
}

fn save_submission(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    let s = st(app);
    let mode = s.get_sub_mode();
    let docs = local(|l| l.sub_docs.clone());
    let index = s.get_sub_doc_index();
    let mut document = (index >= 0).then(|| docs.get(index as usize).cloned()).flatten();
    if let Some(DocumentRef::ExternalFile { name }) = &mut document {
        *name = s.get_sub_ext_name().trim().to_string();
        if name.is_empty() {
            s.set_sub_ext_error(lang.pick("Informe o nome do arquivo.", "Enter the file name.").into());
            return;
        }
    }
    s.set_sub_ext_error("".into());
    if mode == 2 && document.is_none() {
        s.set_sub_error(lang.pick("Escolha o documento enviado.", "Choose the document that was sent.").into());
        return;
    }
    s.set_sub_error("".into());
    let Ok(sent_on) = typed_date(&s.get_sub_date(), lang) else { return };
    let details = SubmissionDetails { sent_on, channel: opt(s.get_sub_channel()), note: opt(s.get_sub_note()), document: document.clone() };
    let target = local(|l| l.sub_target.clone());
    let result = match (mode, target) {
        (2, Some(id)) => ctx.store.complete_submission_reference(&id, document.expect("checked"), &Origin::Ui),
        (1, Some(id)) => ctx.store.document_submission(&id, details, &Origin::Ui),
        _ => ctx.store.register_submission(&app_id(), details, &Origin::Ui),
    };
    s.set_sub_open(false);
    match result {
        Ok(_) => {
            let t = match mode {
                0 => lang.pick("Envio registrado.", "Submission recorded."),
                1 => lang.pick("Envio documentado.", "Submission documented."),
                _ => lang.pick("Referência do documento salva.", "Document reference saved."),
            };
            confirm(app, t, "");
            done(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}

/// "Não enviei esta versão": discards the presumption (kept in the history).
fn discard_submission(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str) {
    let lang = ctx.lang();
    match ctx.store.discard_presumed_submission(id, &Origin::Ui) {
        Ok(_) => {
            confirm(
                app,
                lang.pick("Envio presumido descartado.", "Presumed submission discarded."),
                lang.pick("A indicação continua no histórico.", "It stays in the history."),
            );
            done(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}

// ------------------------------------------------------------------ job details

fn open_details(app: &AppWindow, _ctx: &Rc<AppCtx>) {
    let Some(a) = with_detail(|d| d.application.clone()) else { return };
    let s = st(app);
    s.set_det_title(a.title.into());
    s.set_det_company(a.company.into());
    s.set_det_url(a.url.unwrap_or_default().into());
    s.set_det_source(a.source.unwrap_or_default().into());
    s.set_det_location(a.location.unwrap_or_default().into());
    s.set_det_mode_index(a.work_mode.and_then(|m| MODES.iter().position(|x| *x == m)).map(|i| i as i32 + 1).unwrap_or(0));
    s.set_det_contract(a.contract_type.unwrap_or_default().into());
    s.set_det_salary(a.salary.unwrap_or_default().into());
    s.set_det_benefits(a.benefits.join("\n").into());
    s.set_det_title_error("".into());
    s.set_det_company_error("".into());
    s.set_det_open(true);
}

fn save_details(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    let s = st(app);
    let required = lang.pick("Campo obrigatório.", "Required field.");
    let title = s.get_det_title().trim().to_string();
    let company = s.get_det_company().trim().to_string();
    s.set_det_title_error(if title.is_empty() { required } else { "" }.into());
    s.set_det_company_error(if company.is_empty() { required } else { "" }.into());
    if title.is_empty() || company.is_empty() {
        return;
    }
    let url = opt(s.get_det_url()).map(|u| if is_web_url(&u) { u } else { format!("https://{u}") });
    let mode = s.get_det_mode_index();
    let patch = ApplicationPatch {
        title: Some(title),
        company: Some(company),
        url: Some(url),
        source: Some(opt(s.get_det_source())),
        location: Some(opt(s.get_det_location())),
        work_mode: Some((mode > 0).then(|| MODES[(mode as usize - 1).min(2)])),
        contract_type: Some(opt(s.get_det_contract())),
        salary: Some(opt(s.get_det_salary())),
        benefits: Some(s.get_det_benefits().lines().map(str::to_owned).collect()),
    };
    s.set_det_open(false);
    match ctx.store.update_application(&app_id(), version(), patch, &Origin::Ui) {
        Ok(_) => {
            confirm(app, lang.pick("Detalhes da vaga salvos.", "Job details saved."), "");
            done(app, ctx);
        }
        Err(e) => report(app, ctx, &e),
    }
}
