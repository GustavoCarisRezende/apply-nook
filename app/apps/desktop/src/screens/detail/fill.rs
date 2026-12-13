//! Fills `DetailState` from `Store::application_detail`.

use std::rc::Rc;

use apply_nook_core::actions::NextActionSource;
use apply_nook_core::dashboard::ApplicationDetail;
use apply_nook_core::events::EventData;
use apply_nook_core::generation::{JobState, Generation};
use apply_nook_core::resumes::{Revision, RevisionState};
use apply_nook_core::submissions::{Submission, SubmissionState};
use apply_nook_core::{CoreError, Lang as CoreLang};
use chrono::{DateTime, NaiveDateTime, Utc};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use super::format::{self as fmt, by};
use super::local;
use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{AppWindow, BadgeTone, DetailEvent, DetailFact, DetailState, DetailSubmission, DetailVersion};

pub(super) fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Local wall-clock time of an instant (store clock offset).
pub(super) fn local_time(ctx: &AppCtx, t: DateTime<Utc>) -> NaiveDateTime {
    t.with_timezone(&ctx.store.clock().local_offset()).naive_local()
}

pub(super) fn fill(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str) {
    let st = app.global::<DetailState>();
    let detail = match ctx.store.application_detail(id) {
        Ok(d) => d,
        Err(CoreError::NotFound { .. }) | Err(_) => {
            st.set_found(false);
            local(|l| l.detail = None);
            return;
        }
    };
    st.set_found(true);
    st.set_app_id(id.into());
    header(app, ctx, &detail);
    next_action(app, ctx, &detail);
    super::steps::fill_steps(app, ctx, &detail);
    history(app, ctx, &detail);
    description(app, ctx, &detail);
    versions(app, ctx, &detail);
    submissions(app, ctx, &detail);
    facts(app, ctx, &detail);
    if !super::notes_dirty() {
        st.set_notes(detail.application.notes.clone().into());
        let status = if detail.application.notes_updated_at.is_some() {
            ctx.lang().pick("Salvas automaticamente", "Saved automatically")
        } else {
            ""
        };
        st.set_notes_status(status.into());
    }
    local(|l| l.detail = Some(detail));
}

fn header(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let st = app.global::<DetailState>();
    let (lang, today) = (ctx.lang(), d.today);
    let a = &d.application;
    st.set_title(a.title.clone().into());
    st.set_company(a.company.clone().into());
    let mode = [a.work_mode.map(|m| fmt::mode_label(m, lang).to_string()), a.location.clone()]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    st.set_mode(mode.into());
    let created = ctx.store.clock().local_date(a.created_at);
    st.set_origin_line(fmt::registered_line(created, &a.origin, today, lang).into());
    st.set_has_url(a.url.as_deref().is_some_and(is_web_url));
    st.set_status(fmt::ui_status(a.status));
    st.set_done(d.progress.done as i32);
    st.set_total(d.progress.total as i32);
    st.set_archived(a.archived_at.is_some());
    if let Some(at) = a.archived_at {
        let day = i18n::short_date(ctx.store.clock().local_date(at), today, lang);
        let t = match lang {
            Lang::PtBr => format!("Candidatura arquivada em {day}."),
            Lang::EnUs => format!("Application archived on {day}."),
        };
        st.set_archived_title(t.into());
    }
}

/// True for http(s) links (the only ones opened in the browser).
pub(super) fn is_web_url(u: &str) -> bool {
    let u = u.trim().to_lowercase();
    u.starts_with("https://") || u.starts_with("http://")
}

/// The submission that counts as "sent" (documented or presumed, newest first).
fn active_submission(d: &ApplicationDetail) -> Option<&Submission> {
    d.submissions
        .iter()
        .find(|s| matches!(s.state, SubmissionState::Documented | SubmissionState::Presumed) && s.revision_id.is_some())
}

fn next_action(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let st = app.global::<DetailState>();
    let lang = ctx.lang();
    st.set_has_next(d.next_action.is_some());
    st.set_can_add_next(d.application.archived_at.is_none());
    if let Some(n) = &d.next_action {
        let (overline, tone) = fmt::next_overline(n, d.today, lang);
        st.set_next_overline(overline.into());
        st.set_next_tone(tone);
        st.set_next_title(n.description.clone().into());
        st.set_next_is_step(matches!(n.source, NextActionSource::Step { .. }) || n.step_id.is_some());
    }
    st.set_has_description(d.description.is_some());
    match active_submission(d) {
        Some(s) => {
            st.set_sent_revision_id(s.revision_id.clone().unwrap_or_default().into());
            let n = s.revision_number.unwrap_or(0);
            let t = match lang {
                Lang::PtBr => format!("a versão {n} do currículo, que foi a enviada"),
                Lang::EnUs => format!("resume version {n}, the one you sent"),
            };
            st.set_sent_version_text(t.into());
        }
        None => st.set_sent_revision_id("".into()),
    }
}

/// Events that tell the story of the process; the rest is routine bookkeeping (drafts, edits).
fn is_key_event(e: &EventData) -> bool {
    !matches!(
        e,
        EventData::DetailsEdited { .. }
            | EventData::StepsEdited { .. }
            | EventData::ResumeDraftSaved { .. }
            | EventData::ResumeGenerated { .. }
            | EventData::GenerationCancelled { .. }
            | EventData::SubmissionSuperseded { .. }
    )
}

/// Events shown while the history is collapsed.
const HISTORY_SHOWN: usize = 5;

pub(super) fn history(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let (lang, today) = (ctx.lang(), d.today);
    let st = app.global::<DetailState>();
    let all_events = st.get_hist_filter() == 1;
    let feedback = |id: &str| {
        d.feedback.iter().find(|f| f.id == id).map(|f| (f.content.clone(), f.channel.clone()))
    };
    let mut events: Vec<(chrono::NaiveDate, DetailEvent)> = d
        .events
        .iter()
        .filter(|e| all_events || is_key_event(&e.data))
        .map(|e| {
            let (title, meta) = fmt::event_texts(&e.data, &e.origin, lang, feedback);
            let day = match &e.data {
                EventData::Feedback { received_on, .. } => *received_on,
                _ => ctx.store.clock().local_date(e.occurred_at),
            };
            let event = DetailEvent {
                date: i18n::short_date(day, today, lang).into(),
                title: title.into(),
                meta: meta.into(),
                minor: !is_key_event(&e.data),
            };
            (day, event)
        })
        .collect();
    // A reply can be registered days after it arrived: order by the date the person sees.
    events.sort_by_key(|(day, _)| std::cmp::Reverse(*day));
    let total = events.len();
    let shown = if st.get_hist_open() { total } else { total.min(HISTORY_SHOWN) };
    let events = events.into_iter().take(shown).map(|(_, e)| e).collect::<Vec<_>>();
    st.set_hist_has_more(total > HISTORY_SHOWN);
    st.set_hist_more((total - shown) as i32);
    st.set_events(model(events));
}

fn lang_code(l: Option<CoreLang>) -> Option<&'static str> {
    l.map(|l| match l {
        CoreLang::PtBr => "pt-BR",
        CoreLang::EnUs => "en-US",
    })
}

fn description(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let st = app.global::<DetailState>();
    let (lang, today) = (ctx.lang(), d.today);
    st.set_desc_has_approvals(d.revisions.iter().any(|r| r.approval.is_some()));
    let Some(desc) = &d.description else {
        st.set_desc_meta("".into());
        st.set_desc_text("".into());
        st.set_desc_lang_unknown(false);
        return;
    };
    let day = i18n::short_date(ctx.store.clock().local_date(desc.captured_at), today, lang);
    let code = lang_code(desc.lang);
    let meta = match (lang, code) {
        (Lang::PtBr, Some(c)) => format!("Capturada em {day} · idioma {c} · versão {} do anúncio", desc.number),
        (Lang::PtBr, None) => format!("Capturada em {day} · idioma não identificado · versão {} do anúncio", desc.number),
        (Lang::EnUs, Some(c)) => format!("Captured on {day} · language {c} · ad version {}", desc.number),
        (Lang::EnUs, None) => format!("Captured on {day} · language not identified · ad version {}", desc.number),
    };
    st.set_desc_meta(meta.into());
    st.set_desc_text(desc.text.clone().into());
    st.set_desc_lang_unknown(desc.lang.is_none());
}

/// Latest generation of a revision.
fn latest_generation<'a>(d: &'a ApplicationDetail, rev: &Revision) -> Option<&'a Generation> {
    d.generations.iter().filter(|g| g.revision_id == rev.id).max_by_key(|g| g.created_at)
}

fn versions(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let st = app.global::<DetailState>();
    let (lang, today) = (ctx.lang(), d.today);
    let rows: Vec<DetailVersion> = d
        .revisions
        .iter()
        .enumerate()
        .map(|(i, rev)| {
            let main = i == 0;
            let sub = d.submissions.iter().find(|s| {
                s.revision_id.as_deref() == Some(rev.id.as_str()) && matches!(s.state, SubmissionState::Documented | SubmissionState::Presumed)
            });
            let gen = latest_generation(d, rev);
            let (badge, tone) = match (sub.map(|s| s.state), rev.state()) {
                (Some(SubmissionState::Documented), _) => (lang.pick("Enviada", "Sent"), BadgeTone::Info),
                (Some(_), _) => (lang.pick("Envio presumido", "Presumed sent"), BadgeTone::Info),
                (None, RevisionState::Draft) if rev.is_latest => (lang.pick("Pendente de revisão", "Pending review"), BadgeTone::Info),
                (None, RevisionState::Approved) if rev.is_latest => (lang.pick("Aprovada", "Approved"), BadgeTone::Info),
                (None, RevisionState::ApprovalWithdrawn) if rev.is_latest => (lang.pick("Aprovação retirada", "Approval withdrawn"), BadgeTone::Danger),
                _ => (lang.pick("Substituída", "Superseded"), BadgeTone::Neutral),
            };
            let file_name = gen
                .and_then(|g| {
                    d.downloads.iter().filter(|dl| dl.generation_id == g.id && dl.completed_at.is_some()).max_by_key(|dl| dl.created_at)
                })
                .or_else(|| d.downloads.iter().filter(|dl| dl.revision_number == rev.number && dl.completed_at.is_some()).max_by_key(|dl| dl.created_at))
                .map(|dl| dl.file_name.clone())
                .unwrap_or_default();
            DetailVersion {
                revision_id: rev.id.clone().into(),
                generation_id: gen.map(|g| g.id.clone()).unwrap_or_default().into(),
                title: format!("{} {}", lang.pick("Versão", "Version"), rev.number).into(),
                badge: badge.into(),
                badge_tone: tone,
                main,
                keep: main || sub.is_some(),
                meta: version_meta(ctx, rev, gen, sub.is_some(), main, today, lang).into(),
                file_name: file_name.into(),
                analysis: gen.map(|g| fmt::analysis_summary(g, lang)).unwrap_or_default().into(),
                review_text: if main { lang.pick("Ver revisão", "View review") } else { lang.pick("Ver conteúdo", "View content") }.into(),
            }
        })
        .collect();
    // The latest version and the one that was sent stay visible; superseded ones are collapsed.
    let (kept, old): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r.keep);
    st.set_versions(model(kept));
    st.set_versions_old(model(old));
    generation_state(app, ctx, d);
}

/// "Montada por você e aprovada hoje às 11:42" / "Aprovada em 14 nov · PDF gerado em 18 nov".
fn version_meta(ctx: &AppCtx, rev: &Revision, gen: Option<&Generation>, sent: bool, main: bool, today: chrono::NaiveDate, lang: Lang) -> String {
    let assembled = |t: DateTime<Utc>| fmt::at_text(local_time(ctx, t), today, lang);
    let who = by(&rev.origin, lang);
    let mut parts: Vec<String> = Vec::new();
    match (main, rev.state(), &rev.approval, &rev.last_approval) {
        (true, RevisionState::Approved, Some(a), _) => parts.push(match lang {
            Lang::PtBr => format!("Montada {who} e aprovada {}", assembled(a.approved_at)),
            Lang::EnUs => format!("Assembled {who} and approved {}", assembled(a.approved_at)),
        }),
        (true, RevisionState::Draft, _, _) => parts.push(match lang {
            Lang::PtBr => format!("Montada {who} {} · aguardando sua revisão", assembled(rev.updated_at)),
            Lang::EnUs => format!("Assembled {who} {} · waiting for your review", assembled(rev.updated_at)),
        }),
        (_, _, _, Some(a)) => {
            let when = fmt::at_text(local_time(ctx, a.approved_at), today, lang);
            parts.push(format!("{} {}", lang.pick("Aprovada", "Approved"), when));
            if rev.approval.is_none() {
                parts.push(lang.pick("aprovação retirada, revise para aprovar de novo", "approval withdrawn, review it to approve again").into());
            }
        }
        _ => parts.push(lang.pick("Não aprovada", "Not approved").into()),
    }
    if let Some(g) = gen {
        parts.push(format!("{} {}", lang.pick("PDF gerado", "PDF generated"), fmt::at_text(local_time(ctx, g.created_at), today, lang)));
    } else if !main && !sent {
        parts.push(lang.pick("não foi enviada", "not sent").into());
    }
    let s = parts.join(" · ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

/// Running/pending generation of the application, or the cancellation of the latest version.
fn generation_state(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let st = app.global::<DetailState>();
    let (lang, today) = (ctx.lang(), d.today);
    if let Some(job) = d.open_jobs.first() {
        let who = by(&job.origin, lang);
        let title = match (lang, job.state) {
            (Lang::PtBr, JobState::Running) => format!("Gerando o PDF da versão {} · pedido {who}", job.revision_number),
            (Lang::PtBr, _) => format!("PDF da versão {} na fila · pedido {who}", job.revision_number),
            (Lang::EnUs, JobState::Running) => format!("Generating the PDF of version {} · requested {who}", job.revision_number),
            (Lang::EnUs, _) => format!("PDF of version {} queued · requested {who}", job.revision_number),
        };
        let at = i18n::time(local_time(ctx, job.created_at), lang);
        let detail = format!("{} · {} {at}", fmt::stage_text(job.stage, lang), lang.pick("pedido às", "requested at"));
        st.set_gen_state(1);
        st.set_gen_title(title.into());
        st.set_gen_detail(detail.into());
        return;
    }
    st.set_gen_state(0);
    let Some(latest) = d.revisions.first().filter(|r| r.is_current()) else { return };
    // The newest generation-related event of the latest version decides.
    let last = d.events.iter().find_map(|e| match &e.data {
        EventData::ResumeGenerated { revision_number, .. } | EventData::GenerationFailed { revision_number, .. }
            if *revision_number == latest.number => Some((e, None)),
        EventData::GenerationCancelled { revision_number, reason, .. } if *revision_number == latest.number => Some((e, Some(*reason))),
        _ => None,
    });
    if let Some((e, Some(reason))) = last {
        let at = local_time(ctx, e.recorded_at);
        let now = local_time(ctx, ctx.store.clock().now());
        let when = if (now - at).num_minutes().abs() < 10 {
            lang.pick("agora", "just now").to_string()
        } else {
            fmt::at_text(at, today, lang)
        };
        let title = format!("{} {} {when}", lang.pick("Geração", "Generation"), fmt::cancel_reason_text(reason, lang));
        st.set_gen_state(2);
        st.set_gen_title(title.into());
        st.set_gen_detail(
            lang.pick("A versão continua aprovada. Nenhum envio foi registrado.", "The version is still approved. No submission was recorded.").into(),
        );
    }
}

fn submissions(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let (lang, today) = (ctx.lang(), d.today);
    let rows: Vec<DetailSubmission> = d
        .submissions
        .iter()
        .map(|s| {
            let date = s.sent_on.map(|x| i18n::short_date(x, today, lang)).unwrap_or_else(|| lang.pick("Data não informada", "Date not informed").into());
            let title = match s.channel.as_deref().filter(|c| !c.trim().is_empty()) {
                Some(c) => format!("{date} · {c}"),
                None => date,
            };
            let doc = document_text(d, s, lang);
            let (kind, badge, tone, text) = match s.state {
                SubmissionState::Presumed => (
                    1,
                    lang.pick("Presumido", "Presumed"),
                    BadgeTone::Info,
                    format!(
                        "{doc} · {}",
                        lang.pick("presumido pela primeira geração apta do PDF. Confirme se você enviou esta versão.", "presumed from the first eligible PDF. Confirm whether you sent this version.")
                    ),
                ),
                SubmissionState::Documented if s.document_pending => (
                    2,
                    lang.pick("Documento pendente", "Document pending"),
                    BadgeTone::Neutral,
                    match lang {
                        Lang::PtBr => format!("Registrado {} sem informar qual documento foi enviado.", by(&s.origin, lang)),
                        Lang::EnUs => format!("Recorded {} without saying which document was sent.", by(&s.origin, lang)),
                    },
                ),
                SubmissionState::Documented => (0, "", BadgeTone::Info, format!("{doc} · {} {}", lang.pick("documentado", "documented"), by(&s.origin, lang))),
                SubmissionState::Superseded => (3, lang.pick("Substituído", "Superseded"), BadgeTone::Neutral, doc),
                SubmissionState::Discarded => (3, lang.pick("Descartado", "Discarded"), BadgeTone::Neutral, format!("{doc} · {}", lang.pick("você indicou que não enviou esta versão", "you said this version was not sent"))),
            };
            let text = match s.note.as_deref().filter(|n| !n.trim().is_empty()) {
                Some(n) => format!("{text}. {}: {n}", lang.pick("Nota", "Note")),
                None => text,
            };
            DetailSubmission { id: s.id.clone().into(), title: title.into(), text: text.into(), badge: badge.into(), badge_tone: tone, kind }
        })
        .collect();
    let pending = rows.iter().filter(|r| r.kind == 2).count();
    app.global::<DetailState>().set_docs_pending(pending as i32);
    app.global::<DetailState>().set_submissions(model(rows));
}

/// "Versão 2 (curriculo-rota-fintech-v2.pdf)" / "Arquivo externo: cv.pdf".
fn document_text(d: &ApplicationDetail, s: &Submission, lang: Lang) -> String {
    if let Some(name) = &s.external_file_name {
        return format!("{}: {name}", lang.pick("Arquivo externo", "External file"));
    }
    let Some(n) = s.revision_number else { return lang.pick("Documento não informado", "Document not informed").into() };
    let file = s
        .generation_id
        .as_ref()
        .and_then(|g| d.downloads.iter().find(|dl| &dl.generation_id == g && dl.completed_at.is_some()))
        .map(|dl| format!(" ({})", dl.file_name))
        .unwrap_or_default();
    format!("{} {n}{file}", lang.pick("Versão", "Version"))
}

fn facts(app: &AppWindow, ctx: &AppCtx, d: &ApplicationDetail) {
    let lang = ctx.lang();
    let a = &d.application;
    let not_informed = lang.pick("Não informado", "Not informed");
    let fact = |label: &str, value: Option<String>, empty: &str| {
        let v = value.filter(|v| !v.trim().is_empty());
        DetailFact { label: label.into(), empty: v.is_none(), value: v.unwrap_or_else(|| empty.into()).into() }
    };
    let job_lang = d.description.as_ref().map(|desc| match desc.lang {
        Some(CoreLang::PtBr) => lang.pick("Português (pt-BR)", "Portuguese (pt-BR)").to_string(),
        Some(CoreLang::EnUs) => lang.pick("Inglês (en-US)", "English (en-US)").to_string(),
        None => String::new(),
    });
    let rows = vec![
        fact(lang.pick("Local", "Location"), a.location.clone(), not_informed),
        fact(lang.pick("Vínculo", "Contract"), a.contract_type.clone(), not_informed),
        fact(lang.pick("Faixa salarial", "Salary range"), a.salary.clone(), lang.pick("Não informada", "Not informed")),
        fact(lang.pick("Fonte", "Source"), a.source.clone(), lang.pick("Não informada", "Not informed")),
        fact(lang.pick("Idioma da vaga", "Job language"), job_lang, lang.pick("Não identificado", "Not identified")),
    ];
    let st = app.global::<DetailState>();
    st.set_facts(model(rows));
    st.set_benefits(strings(a.benefits.clone()));
}

pub(super) fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    model(v.into_iter().map(SharedString::from).collect())
}
