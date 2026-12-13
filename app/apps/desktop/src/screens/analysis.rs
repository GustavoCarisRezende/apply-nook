//! Análise e download (12-analise-e-download.md, 03-curriculos-e-ats.md "Estado da
//! verificação e download", "Ciclo de vida do arquivo", "Concluir ou recuperar um download").
//!
//! The screen shows one generation (legibility report, job coverage, download decision).
//! Bytes are never stored by the core: the PDF generated in this window is kept in memory
//! ([`Session::bytes`]) until it is saved. A generation made in the background (or before
//! the bytes were released) is recreated and analysed again before the save; when the new
//! result differs, the person sees it ("Resultado mudou") before choosing to save.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use apply_nook_core::ats::{ActionCode, Classification, Finding, ReasonCode, ReqKind};
use apply_nook_core::downloads::{BlockReason, DownloadDecision, DownloadOutcome};
use apply_nook_core::generation::{Coverage, CoverageUnavailable, Generation, ManualGeneration, Verdict};
use apply_nook_core::notifications::{NotificationGroup, NotificationPayload, NotificationState};
use apply_nook_core::pdf_engine::{HelperEngine, PdfEngine};
use apply_nook_core::submissions::{SubmissionSource, SubmissionState};
use apply_nook_core::{ApplicationStatus, Code, CoreError, Origin, Store};
use apply_nook_core::pdf_model::{CheckCode, CheckStatus, FailureStage, LegibilityCheck};
use chrono::{DateTime, Utc};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{
    AnBanner, AnCheck, AnFact, AnFilter, AnFinding, AnalysisState, AppWindow, Nav, NavParams, Page, ProgressStep,
    StepState,
};

/// What happened to the last save attempt.
#[derive(Clone, Debug, Default, PartialEq)]
enum Dl {
    #[default]
    Idle,
    Saved { path: PathBuf, recovered: bool },
    Cancelled,
    WriteFailed { path: PathBuf },
    RefPending { intent_id: String, path: PathBuf, error: Option<String> },
}

/// State of the screen that is not in the database.
#[derive(Default)]
struct Session {
    /// Revision the session belongs to (also used to retry a failed generation).
    revision_id: String,
    /// Generation shown (None while generating the first one, or after a render failure).
    generation_id: Option<String>,
    /// Bytes of a generation made in this window, kept for the save.
    bytes: Option<(String, Vec<u8>)>,
    /// Generation shown before the PDF was recreated (to tell whether the result changed).
    previous: Option<Generation>,
    /// The recreated result differs from `previous`.
    changed: bool,
    /// A worker thread is generating; `ticket` identifies the current one.
    generating: bool,
    ticket: u64,
    /// Open the save dialog as soon as the recreated PDF is ready (result unchanged).
    save_after: bool,
    render_failure: Option<(Option<FailureStage>, String)>,
    dl: Dl,
    /// A failure was published while the save dialog was open.
    blocked_during_save: bool,
    /// Generation whose default file name is in the field.
    file_name_for: String,
    error: Option<String>,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::default());
    /// The window context, for results coming back from the worker thread.
    static CTX: RefCell<Option<Rc<AppCtx>>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with(|s| f(&mut s.borrow_mut()))
}

// ------------------------------------------------------------------ binding

/// Register the callbacks of `AnalysisState` (once, at startup).
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    let st = app.global::<AnalysisState>();
    let cb = |f: fn(&AppWindow, &Rc<AppCtx>)| {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                f(&app, &ctx);
            }
        }
    };
    st.on_download(cb(download));
    st.on_retry_analysis(cb(regenerate_shown));
    st.on_retry_generate(cb(regenerate_shown));
    st.on_recover_reference(cb(recover_reference));
    st.on_save_another(cb(|app, ctx| {
        with(|s| s.dl = Dl::Idle);
        refresh(app, ctx);
    }));
    st.on_discard_presumed(cb(discard_presumed));
    st.on_open_builder(cb(open_builder));
}

/// Fill `AnalysisState` from the data (on navigation, language change and every data change).
/// Starts the generation when the screen was opened with a revision only ("generate now").
pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let params = app.global::<Nav>().get_params();
    let gen_param = params.generation_id.to_string();
    let rev_param = params.revision_id.to_string();
    let start = with(|s| {
        if !gen_param.is_empty() {
            if s.generation_id.as_deref() != Some(gen_param.as_str()) {
                *s = Session { generation_id: Some(gen_param.clone()), ticket: s.ticket + 1, ..Default::default() };
            }
            false
        } else if s.revision_id != rev_param || (s.generation_id.is_some() && !s.generating) {
            *s = Session { revision_id: rev_param.clone(), ticket: s.ticket + 1, ..Default::default() };
            !rev_param.is_empty()
        } else {
            false
        }
    });
    if start {
        start_generation(app, ctx, rev_param, false);
    }
    fill(app, ctx);
}

// ------------------------------------------------------------------ generation

/// Runs `generate_for_download` for `revision_id` on a worker thread. With `for_save`
/// the save dialog opens when the recreated result equals the one shown.
fn start_generation(app: &AppWindow, ctx: &Rc<AppCtx>, revision_id: String, for_save: bool) {
    let ticket = with(|s| {
        s.ticket += 1;
        s.generating = true;
        s.save_after = for_save;
        s.revision_id = revision_id.clone();
        s.error = None;
        s.ticket
    });
    let store = ctx.store.clone();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = HelperEngine::locate().and_then(|engine| store.generate_for_download(&revision_id, &engine));
        let _ = slint::invoke_from_event_loop(move || {
            let (Some(app), Some(ctx)) = (weak.upgrade(), CTX.with(|c| c.borrow().clone())) else { return };
            if with(|s| s.ticket) == ticket {
                apply_generation(&app, &ctx, result);
            }
        });
    });
}

/// Same as the worker but synchronous, with a given engine (screenshots and tests).
pub fn generate_now(app: &AppWindow, ctx: &Rc<AppCtx>, engine: &dyn PdfEngine, for_save: bool) {
    let Some(rev) = shown_revision(ctx) else { return };
    with(|s| {
        s.ticket += 1;
        s.generating = true;
        s.save_after = for_save;
        s.revision_id = rev.clone();
    });
    let result = ctx.store.generate_for_download(&rev, engine);
    apply_generation(app, ctx, result);
}

fn shown_revision(ctx: &AppCtx) -> Option<String> {
    let (gen, rev) = with(|s| (s.generation_id.clone(), s.revision_id.clone()));
    match gen {
        Some(g) => ctx.store.get_generation(&g).ok().map(|g| g.revision_id),
        None if !rev.is_empty() => Some(rev),
        None => None,
    }
}

/// Recreate the PDF of the generation shown ("Tentar a análise de novo",
/// "Tentar gerar de novo").
fn regenerate_shown(app: &AppWindow, ctx: &Rc<AppCtx>) {
    if let Some(rev) = shown_revision(ctx) {
        start_generation(app, ctx, rev, false);
        fill(app, ctx);
    }
}

/// Result of a generation (worker or synchronous).
fn apply_generation(app: &AppWindow, ctx: &Rc<AppCtx>, result: Result<ManualGeneration, CoreError>) {
    let previous = with(|s| s.generation_id.clone()).and_then(|id| ctx.store.get_generation(&id).ok());
    let mut open_save = false;
    with(|s| {
        s.generating = false;
        s.blocked_during_save = false;
        match result {
            Ok(ManualGeneration::Ready { generation, bytes, .. }) => {
                s.changed = previous.as_ref().is_some_and(|p| result_differs(p, &generation));
                open_save = s.save_after && !s.changed;
                s.previous = previous;
                s.generation_id = Some(generation.id.clone());
                s.bytes = Some((generation.id, bytes));
                s.render_failure = None;
                s.dl = Dl::Idle;
            }
            Ok(ManualGeneration::RenderFailed { stage, message }) => {
                s.render_failure = Some((stage, message));
            }
            Err(e) => s.render_failure = Some((None, e.to_string())),
        }
        s.save_after = false;
    });
    // Keep the shown generation in the navigation params: back/forward and the refresh
    // timer show it again instead of generating another one.
    if let Some(id) = with(|s| s.generation_id.clone()) {
        let nav = app.global::<Nav>();
        let mut p = nav.get_params();
        if p.generation_id != id.as_str() {
            p.generation_id = id.into();
            nav.set_params(p);
        }
    }
    crate::app::refresh_current(app, ctx);
    if open_save && app.global::<Nav>().get_page() == Page::Analysis {
        save(app, ctx);
    }
}

/// Comparable summary of a result: verdict and classification per requirement.
fn signature(g: &Generation) -> (Verdict, Option<Vec<(u32, Classification)>>) {
    let cov = match &g.coverage {
        Coverage::Available { findings, .. } => Some(findings.iter().map(|f| (f.requirement.id, f.classification)).collect()),
        Coverage::Unavailable(_) => None,
    };
    (g.verdict, cov)
}

/// True when legibility, coverage or the availability of the analysis changed.
fn result_differs(a: &Generation, b: &Generation) -> bool {
    signature(a) != signature(b)
}

// ------------------------------------------------------------------ download

/// "Baixar PDF": with bytes in memory, open the save dialog; otherwise recreate the PDF first.
fn download(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let (gen, has_bytes) = with(|s| {
        let g = s.generation_id.clone();
        let has = matches!((&s.bytes, &g), (Some((id, _)), Some(g)) if id == g);
        (g, has)
    });
    if gen.is_none() {
        return;
    }
    if has_bytes {
        save(app, ctx);
    } else if let Some(rev) = shown_revision(ctx) {
        start_generation(app, ctx, rev, true);
        fill(app, ctx);
    }
}

/// File name typed by the person, with the `.pdf` extension.
pub(crate) fn normalized_file_name(typed: &str, fallback: &str) -> String {
    let t: String = typed.trim().chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let t = if t.is_empty() { fallback.to_string() } else { t };
    if t.to_lowercase().ends_with(".pdf") { t } else { format!("{t}.pdf") }
}

/// Native save dialog, then intent → temporary file → re-check → rename.
fn save(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let Some((gen_id, bytes)) = with(|s| s.bytes.clone()) else { return };
    let st = app.global::<AnalysisState>();
    let name = normalized_file_name(&st.get_file_name(), "curriculo.pdf");
    st.set_file_name(name.clone().into());
    let picked = rfd::FileDialog::new().set_file_name(&name).add_filter("PDF", &["pdf"]).save_file();
    let Some(path) = picked else {
        // Cancelling releases the bytes; version, report and presumed submission stay.
        with(|s| {
            s.dl = Dl::Cancelled;
            s.bytes = None;
        });
        return refresh(app, ctx);
    };
    let store = &ctx.store;
    let dl = match store.begin_download(&gen_id, &path) {
        Err(e) if e.code() == Some(Code::DownloadBlocked) => {
            with(|s| s.blocked_during_save = true);
            Dl::Idle
        }
        Err(_) => Dl::WriteFailed { path },
        Ok(intent) => match store.finalize_download(&intent.id, &bytes) {
            Ok(DownloadOutcome::Saved { record }) => Dl::Saved { path: record.path, recovered: false },
            Ok(DownloadOutcome::Blocked { .. }) => {
                with(|s| s.blocked_during_save = true);
                Dl::Idle
            }
            Ok(DownloadOutcome::SavedReferencePending { intent_id, path }) => Dl::RefPending { intent_id, path, error: None },
            Err(_) => {
                let _ = store.cancel_download(&intent.id);
                Dl::WriteFailed { path }
            }
        },
    };
    with(|s| s.dl = dl);
    crate::app::refresh_current(app, ctx);
}

/// "Selecionar o arquivo salvo": hash check and completion of the pending reference.
fn recover_reference(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let Dl::RefPending { intent_id, path, .. } = with(|s| s.dl.clone()) else { return };
    let mut dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]);
    if let Some(dir) = path.parent() {
        dialog = dialog.set_directory(dir);
    }
    let Some(file) = dialog.pick_file() else { return };
    let lang = ctx.lang();
    let dl = match ctx.store.recover_download_reference(&intent_id, &file) {
        Ok(record) => Dl::Saved { path: record.path, recovered: true },
        Err(e) => {
            let msg = if e.code() == Some(Code::HashMismatch) {
                lang.pick(
                    "O arquivo selecionado não é o PDF desta geração: o hash é diferente. Selecione o arquivo salvo agora.",
                    "The selected file is not the PDF of this generation: the hash differs. Select the file saved just now.",
                )
            } else {
                lang.pick("Não foi possível ler o arquivo selecionado.", "The selected file could not be read.")
            };
            Dl::RefPending { intent_id, path, error: Some(msg.into()) }
        }
    };
    with(|s| s.dl = dl);
    crate::app::refresh_current(app, ctx);
}

/// "Não enviei esta versão".
fn discard_presumed(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let Some(g) = with(|s| s.generation_id.clone()).and_then(|id| ctx.store.get_generation(&id).ok()) else { return };
    if let Some(sub) = presumed_submission(&ctx.store, &g).filter(|s| s.state == SubmissionState::Presumed) {
        if ctx.store.discard_presumed_submission(&sub.id, &Origin::Ui).is_err() {
            with(|s| {
                s.error = Some(
                    ctx.lang()
                        .pick(
                            "Não foi possível descartar a indicação. Atualize a candidatura e tente de novo.",
                            "The submission could not be discarded. Refresh the application and try again.",
                        )
                        .into(),
                )
            });
        }
    }
    crate::app::refresh_current(app, ctx);
}

/// Montagem for a new version ("Corrigir numa nova revisão", "Melhorar o currículo").
fn open_builder(app: &AppWindow, _ctx: &Rc<AppCtx>) {
    let st = app.global::<AnalysisState>();
    let params = NavParams { application_id: st.get_application_id(), ..Default::default() };
    app.global::<Nav>().invoke_navigate(Page::Builder, params);
}

fn presumed_submission(store: &Store, g: &Generation) -> Option<apply_nook_core::submissions::Submission> {
    store
        .list_submissions(&g.application_id)
        .ok()?
        .into_iter()
        .filter(|s| s.source == SubmissionSource::Generation && s.revision_id.as_deref() == Some(g.revision_id.as_str()))
        .find(|s| matches!(s.state, SubmissionState::Presumed | SubmissionState::Discarded))
}

// ------------------------------------------------------------------ texts

fn lang_name(l: apply_nook_core::Lang, lang: Lang) -> &'static str {
    match l {
        apply_nook_core::Lang::PtBr => lang.pick("Português (Brasil)", "Portuguese (Brazil)"),
        apply_nook_core::Lang::EnUs => lang.pick("Inglês (EUA)", "English (US)"),
    }
}

fn status_text(s: ApplicationStatus, lang: Lang) -> &'static str {
    match s {
        ApplicationStatus::Saved => lang.pick("Salva", "Saved"),
        ApplicationStatus::Preparing => lang.pick("Em preparação", "Preparing"),
        ApplicationStatus::Sent => lang.pick("Enviada", "Submitted"),
        ApplicationStatus::InProcess => lang.pick("Em processo", "In process"),
        ApplicationStatus::Offer => lang.pick("Oferta", "Offer"),
        ApplicationStatus::Closed => lang.pick("Encerrada", "Closed"),
    }
}

pub(crate) fn class_label(c: Classification, lang: Lang) -> &'static str {
    match c {
        Classification::Covered => lang.pick("Coberto", "Covered"),
        Classification::Partial => lang.pick("Parcial", "Partial"),
        Classification::Missing => lang.pick("Ausente no PDF", "Missing from the PDF"),
        Classification::NeedsReview => lang.pick("Depende de revisão", "Needs review"),
    }
}

fn class_index(c: Classification) -> i32 {
    match c {
        Classification::Covered => 1,
        Classification::Partial => 2,
        Classification::Missing => 3,
        Classification::NeedsReview => 4,
    }
}

fn kind_label(k: ReqKind, lang: Lang) -> String {
    match k {
        ReqKind::Required => lang.pick("Requisito", "Requirement"),
        ReqKind::Preferred => lang.pick("Diferencial", "Nice to have"),
        ReqKind::SuggestedDependency => lang.pick("Dependência sugerida", "Suggested dependency"),
    }
    .to_uppercase()
}

fn reason_text(r: ReasonCode, lang: Lang) -> &'static str {
    match r {
        ReasonCode::ExtractionIncomplete => lang.pick(
            "Extração incompleta: parte do texto do PDF não foi extraída e podia ter a evidência.",
            "Incomplete extraction: part of the PDF text was not extracted and could hold the evidence.",
        ),
        ReasonCode::DurationUndetermined => lang.pick(
            "Duração indeterminada: o PDF cita a competência sem um período verificável.",
            "Undetermined duration: the PDF mentions the skill without a verifiable period.",
        ),
        ReasonCode::OutsideRules => lang.pick("Fora das regras do comparador.", "Outside the comparator rules."),
        ReasonCode::Negated => lang.pick(
            "O PDF só menciona a competência de forma negada.",
            "The PDF only mentions the skill in a negative way.",
        ),
        ReasonCode::InsufficientDuration => lang.pick(
            "Tempo de experiência abaixo do mínimo pedido pela vaga.",
            "Experience below the minimum the job asks for.",
        ),
        ReasonCode::ListedOnly => lang.pick(
            "O PDF só cita a competência na lista de competências: nenhuma experiência ou projeto a descreve.",
            "The PDF only cites the skill in the skills list: no experience or project describes it.",
        ),
    }
}

/// "A, B e C" / "A, B and C".
pub(crate) fn join_list(items: &[String], lang: Lang) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), lang.pick("e", "and")),
    }
}

/// Suggested action of a finding, and whether an agent suggestion about it is pending.
fn action_text(f: &Finding, pending: &[String], lang: Lang) -> (String, bool) {
    let args = join_list(&f.action_args, lang);
    let suggested: Vec<&String> =
        f.action_args.iter().chain(f.missing.iter()).filter(|s| pending.iter().any(|p| p.eq_ignore_ascii_case(s))).collect();
    if let (Some(s), true) = (suggested.first(), matches!(f.action, ActionCode::ConfirmInProfile | ActionCode::ConfirmDependency)) {
        return (
            match lang {
                Lang::PtBr => format!("O agente sugeriu {s} para o perfil. Confirme só se for verdade."),
                Lang::EnUs => format!("The agent suggested {s} for the profile. Confirm only if it is true."),
            },
            true,
        );
    }
    let text = match (f.action, lang) {
        (ActionCode::None, _) => String::new(),
        (ActionCode::DescribeInItem, Lang::PtBr) => format!("Descreva como você usou {args} numa experiência ou projeto e inclua numa nova versão."),
        (ActionCode::DescribeInItem, Lang::EnUs) => format!("Describe how you used {args} in an experience or project and include it in a new version."),
        (ActionCode::AddFromProfile, Lang::PtBr) => format!("{args} está confirmado no perfil e não aparece neste PDF. Inclua numa nova versão."),
        (ActionCode::AddFromProfile, Lang::EnUs) => format!("{args} is confirmed in the profile and does not appear in this PDF. Include it in a new version."),
        (ActionCode::ConfirmInProfile, Lang::PtBr) => format!("Se você tem experiência com {args}, registre no perfil e inclua numa nova versão."),
        (ActionCode::ConfirmInProfile, Lang::EnUs) => format!("If you have experience with {args}, add it to the profile and include it in a new version."),
        (ActionCode::ReviewManually, _) => lang
            .pick(
                "Confira se a sua experiência atende. Se atender, deixe isso claro no texto do currículo.",
                "Check whether your experience meets it. If it does, make it clear in the resume text.",
            )
            .into(),
        (ActionCode::FixExtraction, _) => lang
            .pick(
                "Corrija a legibilidade. Depois da nova verificação, este ponto volta a ser classificado.",
                "Fix the legibility. After the new check, this point is classified again.",
            )
            .into(),
        (ActionCode::ConfirmDependency, Lang::PtBr) => format!("Confirme se você tem experiência com {args} antes de incluir no currículo."),
        (ActionCode::ConfirmDependency, Lang::EnUs) => format!("Confirm whether you have experience with {args} before adding it to the resume."),
    };
    (text, false)
}

/// Texts of a legibility check: (kind 0/1/2, text, note).
fn check_texts(c: &LegibilityCheck, pages: u32, lang: Lang) -> (i32, String, String) {
    let kind = match c.status {
        CheckStatus::Pass => 0,
        CheckStatus::Warn => 1,
        CheckStatus::Fail => 2,
    };
    let d = c.detail.clone().unwrap_or_default();
    let with_detail = |pt: &str, en: &str| {
        let base = lang.pick(pt, en);
        if d.is_empty() { format!("{base}.") } else { format!("{base}: {d}.") }
    };
    let text = match (c.code, c.status) {
        (CheckCode::TextExtracted, CheckStatus::Pass) => match lang {
            Lang::PtBr => format!("Texto selecionável e pesquisável em {pages} {}.", i18n::plural(pages as i64, "página", "páginas")),
            Lang::EnUs => format!("Selectable, searchable text on {pages} {}.", i18n::plural(pages as i64, "page", "pages")),
        },
        (CheckCode::TextExtracted, CheckStatus::Warn) => lang.pick("A extração do texto não terminou.", "The text extraction did not finish.").into(),
        (CheckCode::TextExtracted, CheckStatus::Fail) => lang.pick("Nenhum texto foi extraído do PDF.", "No text was extracted from the PDF.").into(),
        (CheckCode::ContactPresent, CheckStatus::Pass) => lang.pick("Nome e contato extraídos.", "Name and contact extracted.").into(),
        (CheckCode::ContactPresent, _) => with_detail("Parte do contato saiu diferente no texto extraído", "Part of the contact came out different in the extracted text"),
        (CheckCode::SectionsPresent, CheckStatus::Pass) => lang.pick("Títulos e itens das seções extraídos.", "Section titles and items extracted.").into(),
        (CheckCode::SectionsPresent, _) => with_detail("Partes das seções não aparecem no texto extraído", "Parts of the sections are missing from the extracted text"),
        (CheckCode::ReadingOrder, CheckStatus::Pass) => lang.pick("Ordem de leitura igual à do conteúdo preparado.", "Reading order matches the prepared content.").into(),
        (CheckCode::ReadingOrder, _) => with_detail("A ordem de leitura mudou", "The reading order changed"),
        (CheckCode::Accents, CheckStatus::Pass) => lang.pick("Acentos extraídos.", "Accents extracted.").into(),
        (CheckCode::Accents, _) => with_detail("Alguns acentos saíram diferentes", "Some accents came out different"),
        (CheckCode::TechnicalTerms, CheckStatus::Pass) => lang.pick("Termos técnicos com símbolos extraídos.", "Technical terms with symbols extracted.").into(),
        (CheckCode::TechnicalTerms, _) => with_detail("Termos técnicos perderam símbolos", "Technical terms lost their symbols"),
        (CheckCode::Bullets, CheckStatus::Pass) => lang.pick("Marcadores das listas extraídos.", "List bullets extracted.").into(),
        (CheckCode::Bullets, _) => with_detail("Alguns marcadores saíram diferentes", "Some bullets came out different"),
        (CheckCode::Dates, CheckStatus::Pass) => lang.pick("Datas e períodos extraídos.", "Dates and periods extracted.").into(),
        (CheckCode::Dates, _) => with_detail("Datas ou períodos não aparecem como esperado", "Dates or periods do not appear as expected"),
    };
    let note = match (c.code, c.status) {
        (CheckCode::TextExtracted, CheckStatus::Warn) => lang.pick(
            "Não há outra evidência de perda de conteúdo. Uma nova tentativa costuma resolver.",
            "There is no other evidence of lost content. A new attempt usually solves it.",
        ),
        (_, CheckStatus::Warn) => lang.pick("O sentido se mantém. Nenhuma ação obrigatória.", "The meaning is kept. No action required."),
        (_, CheckStatus::Fail) => lang.pick(
            "Um sistema de candidatura também pode perder este texto. Corrija numa nova revisão.",
            "An application system may lose this text too. Fix it in a new revision.",
        ),
        _ => "",
    };
    (kind, text, note.into())
}

/// Counts per classification: [all, covered, partial, missing, review].
fn class_counts(findings: &[Finding]) -> [usize; 5] {
    let mut c = [findings.len(), 0, 0, 0, 0];
    for f in findings {
        c[class_index(f.classification) as usize] += 1;
    }
    c
}

/// "Dos 7 pontos da vaga, 3 estão cobertos, 2 em parte, 1 ausente e 1 depende de revisão."
pub(crate) fn summary_sentence(c: [usize; 5], lang: Lang) -> String {
    if c[0] == 0 {
        return lang.pick("A vaga não tem requisitos reconhecidos pelo comparador.", "The comparator found no requirements in the job.").into();
    }
    let parts: Vec<String> = match lang {
        Lang::PtBr => [
            (c[1], "está coberto", "estão cobertos"),
            (c[2], "em parte", "em parte"),
            (c[3], "ausente", "ausentes"),
            (c[4], "depende de revisão", "dependem de revisão"),
        ]
        .iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, one, many)| format!("{n} {}", i18n::plural(*n as i64, one, many)))
        .collect(),
        Lang::EnUs => [
            (c[1], "is covered", "are covered"),
            (c[2], "partly", "partly"),
            (c[3], "missing", "missing"),
            (c[4], "needs review", "need review"),
        ]
        .iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, one, many)| format!("{n} {}", i18n::plural(*n as i64, one, many)))
        .collect(),
    };
    match lang {
        Lang::PtBr => format!("Dos {} pontos da vaga, {}.", c[0], join_list(&parts, lang)),
        Lang::EnUs => format!("Of the {} points of the job, {}.", c[0], join_list(&parts, lang)),
    }
}

/// "Curriculo-Marina-Duarte-Rota-Fintech-v3.pdf" (ASCII letters, digits and dashes).
pub(crate) fn default_file_name(person: &str, company: &str, version: u32) -> String {
    fn ascii(s: &str) -> String {
        let mut out = String::new();
        for ch in s.chars() {
            let c = match ch {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'É' | 'È' | 'Ê' | 'Ë' => 'E',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
                'ç' => 'c',
                'Ç' => 'C',
                'ñ' => 'n',
                c if c.is_ascii_alphanumeric() => c,
                _ => ' ',
            };
            out.push(c);
        }
        out.split_whitespace().collect::<Vec<_>>().join("-")
    }
    let parts: Vec<String> = ["Curriculo", person, company].iter().map(|p| ascii(p)).filter(|p| !p.is_empty()).collect();
    format!("{}-v{version}.pdf", parts.join("-"))
}

/// "9c1e…4b7a".
fn short_hash(h: &str) -> String {
    if h.len() <= 10 { h.to_string() } else { format!("{}…{}", &h[..4], &h[h.len() - 4..]) }
}

fn local_text(ctx: &AppCtx, at: DateTime<Utc>) -> String {
    let t = at.with_timezone(&ctx.store.clock().local_offset()).naive_local();
    let today = ctx.today();
    let lang = ctx.lang();
    match (today - t.date()).num_days() {
        0 => format!("{} {}", lang.pick("hoje às", "today at"), i18n::time(t, lang)),
        1 => format!("{} {}", lang.pick("ontem às", "yesterday at"), i18n::time(t, lang)),
        _ => format!("{} {} {}", i18n::short_date(t.date(), today, lang), lang.pick("às", "at"), i18n::time(t, lang)),
    }
}

fn agent_of(o: &Origin, lang: Lang) -> String {
    match o {
        Origin::Mcp { client_name, .. } => client_name.clone(),
        _ => lang.pick("serviço MCP", "MCP service").into(),
    }
}

fn failure_text(stage: Option<FailureStage>, lang: Lang) -> &'static str {
    match stage {
        Some(FailureStage::Template) => lang.pick("o modelo do currículo não pôde ser montado.", "the resume template could not be built."),
        Some(FailureStage::Fonts) => lang.pick("faltou uma fonte no pacote do app.", "a font is missing from the app package."),
        Some(FailureStage::Render) => lang.pick("o PDF não pôde ser desenhado.", "the PDF could not be rendered."),
        None => lang.pick(
            "o gerador de PDF não respondeu ou não foi encontrado junto do app.",
            "the PDF generator did not answer or was not found next to the app.",
        ),
    }
}

// ------------------------------------------------------------------ fill

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn banner(danger: bool, title: &str, text: String) -> AnBanner {
    AnBanner { danger, title: title.into(), text: text.into() }
}

/// Pending agent suggestions for the profile (skill names), for "Ver nas notificações".
fn pending_suggestions(store: &Store) -> Vec<String> {
    store
        .list_notifications(NotificationState::Pending, Some(NotificationGroup::Profile))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|n| match n.payload {
            NotificationPayload::ProfileSkillSuggestion { skill_name, .. } => Some(skill_name),
            NotificationPayload::ProfileEvidenceSuggestion { skill_name, .. } => Some(skill_name),
            _ => None,
        })
        .collect()
}

/// Header (breadcrumb, title) from the revision.
fn fill_header(st: &AnalysisState, ctx: &AppCtx, revision_id: &str) {
    let lang = ctx.lang();
    let Ok(rev) = ctx.store.get_revision(revision_id) else { return };
    let app = ctx.store.get_application(&rev.application_id).ok();
    st.set_application_id(rev.application_id.clone().into());
    st.set_revision_id(rev.id.clone().into());
    st.set_role(app.map(|a| a.title).unwrap_or_default().into());
    st.set_version_label(format!("{} {}", lang.pick("Versão", "Version"), rev.number).into());
    st.set_title(format!("{} {}", lang.pick("Análise do PDF da versão", "PDF analysis of version"), rev.number).into());
}

/// Fills `AnalysisState` from the session and the store.
fn fill(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<AnalysisState>();
    let lang = ctx.lang();
    let (gen_id, rev_id, generating, failure) =
        with(|s| (s.generation_id.clone(), s.revision_id.clone(), s.generating, s.render_failure.clone()));
    st.set_busy(generating);
    let generation = gen_id.as_deref().and_then(|id| ctx.store.get_generation(id).ok());
    let mut banners = Vec::new();
    if let Some(e) = with(|s| s.error.clone()) {
        banners.push(banner(true, &e, String::new()));
    }

    let header_rev = generation.as_ref().map(|g| g.revision_id.clone()).unwrap_or(rev_id.clone());
    fill_header(&st, ctx, &header_rev);

    match (&generation, generating, &failure) {
        (None, true, _) => {
            st.set_phase(1);
            st.set_head_text(lang.pick("O app está gerando o PDF da versão aprovada.", "The app is generating the PDF of the approved version.").into());
            st.set_progress(model(vec![
                ProgressStep { text: lang.pick("Montar o PDF da versão aprovada", "Build the PDF of the approved version").into(), state: StepState::Current },
                ProgressStep { text: lang.pick("Extrair o texto e conferir a legibilidade", "Extract the text and check legibility").into(), state: StepState::Pending },
                ProgressStep { text: lang.pick("Comparar com a vaga", "Compare with the job").into(), state: StepState::Pending },
            ]));
            st.set_progress_text(lang.pick("Leva alguns segundos. Você pode sair desta tela: o resultado fica na candidatura.", "It takes a few seconds. You can leave this screen: the result stays in the application.").into());
            st.set_banners(model(banners));
            return;
        }
        (None, false, Some((stage, _))) => {
            fill_render_failure(&st, ctx, &header_rev, *stage, &mut banners);
            st.set_banners(model(banners));
            return;
        }
        (None, false, None) => {
            st.set_phase(2);
            st.set_head_text(lang.pick("Esta análise não existe mais.", "This analysis no longer exists.").into());
            st.set_banners(model(banners));
            return;
        }
        _ => {}
    }
    let g = generation.expect("checked above");
    st.set_phase(0);

    // A retry that failed after a generation was shown keeps the report and explains.
    if let (Some((stage, _)), false) = (&failure, generating) {
        banners.push(banner(
            true,
            lang.pick("Falha ao gerar o PDF.", "The PDF generation failed."),
            format!("{} {}", lang.pick("Motivo:", "Reason:"), failure_text(*stage, lang)),
        ));
    }

    let decision = ctx.store.download_decision(&g.id).unwrap_or(DownloadDecision::Allowed);
    let (changed, previous, dl, blocked_during_save, has_bytes) = with(|s| {
        let has = matches!(&s.bytes, Some((id, _)) if *id == g.id);
        (s.changed, s.previous.clone(), s.dl.clone(), s.blocked_during_save, has)
    });

    // Head sentence
    let created = local_text(ctx, g.created_at);
    let recreated = previous.is_some();
    let lead = match (lang, recreated) {
        (Lang::PtBr, false) => format!("Geração {}, criada {created}.", g.number),
        (Lang::PtBr, true) => format!("Geração {}, recriada {created} para baixar.", g.number),
        (Lang::EnUs, false) => format!("Generation {}, created {created}.", g.number),
        (Lang::EnUs, true) => format!("Generation {}, recreated {created} to download.", g.number),
    };
    let findings: &[Finding] = match &g.coverage {
        Coverage::Available { findings, .. } => findings,
        Coverage::Unavailable(_) => &[],
    };
    let counts = class_counts(findings);
    let body = match (g.verdict, &g.coverage) {
        (Verdict::Failed, _) => lang.pick("O PDF perdeu texto na extração.", "The PDF lost text in the extraction.").to_string(),
        (Verdict::Inconclusive, _) => lang.pick("A análise não chegou a uma conclusão.", "The analysis did not reach a conclusion.").to_string(),
        (Verdict::Legible, Coverage::Available { .. }) => format!(
            "{} {}",
            lang.pick("O PDF está legível.", "The PDF is legible."),
            summary_sentence(counts, lang)
        ),
        (Verdict::Legible, Coverage::Unavailable(_)) => lang
            .pick("O PDF está legível, mas não pode ser comparado com a vaga.", "The PDF is legible, but it cannot be compared with the job.")
            .to_string(),
    };
    st.set_head_text(format!("{lead} {body}").into());

    // Banners
    if g.historical {
        banners.push(banner(
            false,
            lang.pick("Geração do histórico.", "Generation from the history."),
            lang.pick(
                "Esta versão deixou de ser a atual da candidatura. O relatório continua associado a esta geração.",
                "This version is no longer the application's current one. The report stays linked to this generation.",
            )
            .into(),
        ));
    }
    if blocked_during_save {
        banners.push(banner(
            true,
            lang.pick("Download interrompido: legibilidade reprovada.", "Download stopped: legibility failed."),
            lang.pick(
                "Enquanto a janela de salvar estava aberta, uma reprovação foi registrada para esta revisão. Nenhum arquivo foi gravado. O download fica bloqueado até uma revisão corrigida passar na verificação. A situação e os envios da candidatura não mudaram.",
                "While the save window was open, a failure was recorded for this revision. No file was written. The download stays blocked until a fixed revision passes the check. The application's status and submissions did not change.",
            )
            .into(),
        ));
    } else if g.verdict == Verdict::Failed {
        banners.push(banner(
            true,
            lang.pick("Legibilidade reprovada.", "Legibility failed."),
            lang.pick(
                "Parte do texto não foi extraída do PDF, então um sistema de candidatura também pode perdê-la. O download fica bloqueado até uma revisão corrigida passar na verificação. A situação e os envios da candidatura não mudaram.",
                "Part of the text was not extracted from the PDF, so an application system may lose it too. The download stays blocked until a fixed revision passes the check. The application's status and submissions did not change.",
            )
            .into(),
        ));
    } else if g.verdict == Verdict::Inconclusive {
        let tail = match &decision {
            DownloadDecision::Blocked(_) => lang.pick(
                " Como uma versão anterior foi reprovada, o download só é liberado com uma verificação conclusiva.",
                " Since an earlier version failed, the download is only released after a conclusive check.",
            ),
            _ => lang.pick(
                " Como esta versão não tem reprovação anterior, você pode baixar o PDF mesmo assim.",
                " Since this version has no earlier failure, you can download the PDF anyway.",
            ),
        };
        banners.push(banner(
            false,
            lang.pick("Não foi possível concluir a análise ATS.", "The ATS analysis could not be completed."),
            format!(
                "{}{tail}",
                lang.pick(
                    "A legibilidade não foi confirmada, então a cobertura da vaga também fica de fora. Tente a análise de novo.",
                    "Legibility was not confirmed, so the job coverage is left out too. Try the analysis again.",
                )
            ),
        ));
    }
    if changed {
        if let Some(p) = &previous {
            let pc = match &p.coverage {
                Coverage::Available { findings, .. } => Some(class_counts(findings)[1]),
                _ => None,
            };
            let who = if p.background {
                match lang {
                    Lang::PtBr => format!(", feita em segundo plano pelo {}", agent_of(&p.origin, lang)),
                    Lang::EnUs => format!(", made in the background by {}", agent_of(&p.origin, lang)),
                }
            } else {
                String::new()
            };
            let text = match (pc, &g.coverage, lang) {
                (Some(a), Coverage::Available { .. }, Lang::PtBr) => format!(
                    "A geração {}{who}, tinha {a} {} cobertos. A geração {}, recriada agora para baixar, tem {}. Confira os apontamentos marcados com “Na geração {}” antes de salvar.",
                    p.number, i18n::plural(a as i64, "ponto", "pontos"), g.number, counts[1], p.number
                ),
                (Some(a), Coverage::Available { .. }, Lang::EnUs) => format!(
                    "Generation {}{who}, had {a} covered {}. Generation {}, recreated now to download, has {}. Check the findings marked “In generation {}” before saving.",
                    p.number, i18n::plural(a as i64, "point", "points"), g.number, counts[1], p.number
                ),
                (_, _, Lang::PtBr) => format!(
                    "A geração {}{who}, e a geração {}, recriada agora para baixar, têm resultados diferentes. Confira o novo resultado antes de salvar.",
                    p.number, g.number
                ),
                (_, _, Lang::EnUs) => format!(
                    "Generation {}{who}, and generation {}, recreated now to download, have different results. Check the new result before saving.",
                    p.number, g.number
                ),
            };
            banners.push(banner(false, lang.pick("O resultado mudou ao recriar o PDF.", "The result changed when the PDF was recreated."), text));
            st.set_before_label(format!("{} {}", lang.pick("Na geração", "In generation"), p.number).into());
        }
    }
    if let (Verdict::Legible, Coverage::Unavailable(reason)) = (g.verdict, &g.coverage) {
        let why = match reason {
            CoverageUnavailable::LanguageMismatch { job, resume } => match lang {
                Lang::PtBr => format!("A vaga está em {} e este currículo em {}.", lang_name(*job, lang), lang_name(*resume, lang)),
                Lang::EnUs => format!("The job is in {} and this resume in {}.", lang_name(*job, lang), lang_name(*resume, lang)),
            },
            CoverageUnavailable::NoDescription => lang.pick("A vaga não tem descrição cadastrada.", "The job has no description.").into(),
            CoverageUnavailable::LanguageUndetermined => {
                lang.pick("O idioma da vaga não foi confirmado.", "The job language was not confirmed.").into()
            }
            CoverageUnavailable::ExtractionUnavailable => String::new(),
        };
        banners.push(banner(
            false,
            lang.pick("Comparação com a vaga indisponível.", "Comparison with the job unavailable."),
            format!("{why} {}", lang.pick("A legibilidade foi verificada e o PDF pode ser baixado.", "Legibility was checked and the PDF can be downloaded.")),
        ));
    }
    st.set_banners(model(banners));

    // Legibility
    let (vi, vl) = match g.verdict {
        Verdict::Legible => (0, lang.pick("Legível", "Legible")),
        Verdict::Inconclusive => (1, lang.pick("Inconclusiva", "Inconclusive")),
        Verdict::Failed => (2, lang.pick("Reprovada", "Failed")),
    };
    st.set_verdict(vi);
    st.set_verdict_label(vl.into());
    let checks: Vec<AnCheck> = g
        .legibility
        .checks
        .iter()
        .map(|c| {
            let (kind, text, note) = check_texts(c, g.pages, lang);
            AnCheck { kind, text: text.into(), note: note.into() }
        })
        .collect();
    st.set_checks(model(checks));
    st.set_lost(strings(g.legibility.lost_fragments.clone()));

    // Coverage
    fill_coverage(&st, ctx, &g, previous.as_ref().filter(|_| changed));

    // Download
    fill_download(&st, ctx, &g, &decision, &dl, has_bytes);

    // Presumed submission
    fill_presumed(&st, ctx, &g);

    // Improve
    let can_improve = g.verdict == Verdict::Legible && counts[0] > counts[1];
    st.set_show_improve(can_improve);
    if can_improve {
        let next = ctx.store.list_revisions(&g.application_id).ok().and_then(|r| r.first().map(|r| r.number)).unwrap_or(g.revision_number) + 1;
        st.set_improve_label(match lang {
            Lang::PtBr => format!("Criar versão {next} com ajustes"),
            Lang::EnUs => format!("Create version {next} with changes"),
        }
        .into());
        st.set_improve_text(match lang {
            Lang::PtBr => format!(
                "Os apontamentos mostram {} {} cobertos. Uma nova versão parte desta seleção, e a versão {} fica no histórico.",
                counts[0] - counts[1],
                i18n::plural((counts[0] - counts[1]) as i64, "ponto não totalmente", "pontos não totalmente"),
                g.revision_number
            ),
            Lang::EnUs => format!(
                "The findings show {} {} covered. A new version starts from this selection, and version {} stays in the history.",
                counts[0] - counts[1],
                i18n::plural((counts[0] - counts[1]) as i64, "point not fully", "points not fully"),
                g.revision_number
            ),
        }
        .into());
    }

    fill_facts(&st, ctx, &g, previous.as_ref(), changed, has_bytes);
}

/// "Falha ao gerar" without any generation to show.
fn fill_render_failure(st: &AnalysisState, ctx: &AppCtx, revision_id: &str, stage: Option<FailureStage>, banners: &mut Vec<AnBanner>) {
    let lang = ctx.lang();
    let number = ctx.store.get_revision(revision_id).map(|r| r.number).unwrap_or(0);
    st.set_phase(0);
    st.set_head_text(lang.pick("O PDF não foi gerado.", "The PDF was not generated.").into());
    banners.push(banner(
        true,
        lang.pick("Falha ao gerar o PDF.", "The PDF generation failed."),
        match lang {
            Lang::PtBr => format!("Nenhum arquivo foi criado. A versão {number} continua aprovada: tente gerar de novo."),
            Lang::EnUs => format!("No file was created. Version {number} stays approved: try generating again."),
        },
    ));
    st.set_verdict(3);
    st.set_verdict_label(lang.pick("Sem PDF para analisar", "No PDF to analyse").into());
    st.set_checks(model(vec![AnCheck {
        kind: 2,
        text: lang.pick("O PDF não foi gerado.", "The PDF was not generated.").into(),
        note: format!("{} {}", lang.pick("Motivo:", "Reason:"), failure_text(stage, lang)).into(),
    }]));
    st.set_lost(strings(vec![]));
    st.set_coverage_on(false);
    st.set_coverage_off_title(lang.pick("Sem PDF, não há texto para comparar", "Without a PDF there is no text to compare").into());
    st.set_coverage_off_text(lang.pick("Os apontamentos aparecem depois que o PDF for gerado e analisado.", "The findings appear after the PDF is generated and analysed.").into());
    st.set_coverage_fix_label("".into());
    st.set_dl_mode(4);
    st.set_dl_state(0);
    st.set_blocked_text(lang.pick("Não há PDF para baixar.", "There is no PDF to download.").into());
    st.set_presumed(0);
    st.set_show_improve(false);
    st.set_facts(model(vec![
        AnFact { label: lang.pick("Geração", "Generation").into(), value: lang.pick("Falhou", "Failed").into(), mono: false },
        AnFact { label: lang.pick("Revisão", "Revision").into(), value: format!("{} {number}", lang.pick("Versão", "Version")).into(), mono: false },
        AnFact { label: "SHA-256".into(), value: "—".into(), mono: true },
    ]));
    st.set_gen_note("".into());
}

fn fill_coverage(st: &AnalysisState, ctx: &AppCtx, g: &Generation, previous: Option<&Generation>) {
    let lang = ctx.lang();
    match &g.coverage {
        Coverage::Available { findings, .. } => {
            st.set_coverage_on(true);
            let pending = pending_suggestions(&ctx.store);
            let before_of = |id: u32| -> Option<String> {
                let Coverage::Available { findings: old, .. } = &previous?.coverage else { return None };
                let now = findings.iter().find(|f| f.requirement.id == id)?;
                let was = old.iter().find(|f| f.requirement.id == id)?;
                (was.classification != now.classification).then(|| {
                    let mut s = format!("{}.", class_label(was.classification, lang));
                    if let Some(r) = was.reason {
                        s.push(' ');
                        s.push_str(reason_text(r, lang));
                    }
                    s
                })
            };
            let rows: Vec<AnFinding> = findings
                .iter()
                .map(|f| {
                    let (action, link) = action_text(f, &pending, lang);
                    let evidence = f.evidence.iter().map(|e| format!("“{e}”")).collect::<Vec<_>>().join(" · ");
                    AnFinding {
                        kind_label: kind_label(f.requirement.kind, lang).into(),
                        cls: class_index(f.classification),
                        class_label: class_label(f.classification, lang).into(),
                        quote: f.requirement.excerpt.clone().into(),
                        evidence_empty: evidence.is_empty(),
                        evidence: if evidence.is_empty() {
                            lang.pick("Sem evidência no texto extraído.", "No evidence in the extracted text.").into()
                        } else {
                            evidence.into()
                        },
                        before: before_of(f.requirement.id).unwrap_or_default().into(),
                        missing: if f.missing.is_empty() || f.classification == Classification::Missing && f.action == ActionCode::AddFromProfile {
                            "".into()
                        } else {
                            format!("{}.", join_list(&f.missing, lang)).into()
                        },
                        reason: f.reason.map(|r| reason_text(r, lang)).unwrap_or("").into(),
                        action: action.into(),
                        link_text: if link { lang.pick("Ver nas notificações", "See in notifications").into() } else { "".into() },
                    }
                })
                .collect();
            let counts = class_counts(findings);
            let labels = [
                lang.pick("Todos", "All"),
                class_label(Classification::Covered, lang),
                class_label(Classification::Partial, lang),
                class_label(Classification::Missing, lang),
                class_label(Classification::NeedsReview, lang),
            ];
            let filters: Vec<AnFilter> = (0..5)
                .filter(|&i| counts[i] > 0)
                .map(|i| AnFilter { label: labels[i].into(), count: counts[i] as i32, cls: i as i32 })
                .collect();
            if counts.get(st.get_filter() as usize).copied().unwrap_or(0) == 0 {
                st.set_filter(0);
            }
            st.set_filters(model(filters));
            st.set_findings(model(rows));
        }
        Coverage::Unavailable(reason) => {
            st.set_coverage_on(false);
            st.set_findings(model(vec![]));
            st.set_filters(model(vec![]));
            let (title, text, fix, builder) = match reason {
                CoverageUnavailable::LanguageMismatch { job, resume: _ } => (
                    lang.pick("Os idiomas da vaga e do currículo são diferentes", "The job and resume languages differ").to_string(),
                    match lang {
                        Lang::PtBr => format!("Para comparar, o currículo precisa estar no mesmo idioma da vaga. Crie uma versão em {} ou confirme o idioma da vaga, se ele estiver errado.", lang_name(*job, lang)),
                        Lang::EnUs => format!("To compare, the resume must be in the job's language. Create a version in {} or confirm the job language if it is wrong.", lang_name(*job, lang)),
                    },
                    lang.pick("Mudar o idioma do currículo na montagem", "Change the resume language in the builder"),
                    true,
                ),
                CoverageUnavailable::NoDescription => (
                    lang.pick("A vaga não tem descrição", "The job has no description").to_string(),
                    lang.pick(
                        "Para comparar, cadastre a descrição da vaga na candidatura e aprove uma nova versão do currículo.",
                        "To compare, add the job description in the application and approve a new resume version.",
                    )
                    .to_string(),
                    lang.pick("Cadastrar a descrição na candidatura", "Add the description in the application"),
                    false,
                ),
                CoverageUnavailable::LanguageUndetermined => (
                    lang.pick("O idioma da vaga não foi confirmado", "The job language was not confirmed").to_string(),
                    lang.pick(
                        "Confirme o idioma da descrição na candidatura. Até lá, a cobertura fica indisponível; a legibilidade continua verificada.",
                        "Confirm the description language in the application. Until then coverage is unavailable; legibility is still checked.",
                    )
                    .to_string(),
                    lang.pick("Confirmar o idioma na candidatura", "Confirm the language in the application"),
                    false,
                ),
                CoverageUnavailable::ExtractionUnavailable => (
                    lang.pick("A cobertura depende do texto extraído", "Coverage depends on the extracted text").to_string(),
                    lang.pick(
                        "Quando a análise for concluída, os apontamentos por requisito aparecem aqui.",
                        "When the analysis completes, the findings per requirement appear here.",
                    )
                    .to_string(),
                    "",
                    false,
                ),
            };
            st.set_coverage_off_title(title.into());
            st.set_coverage_off_text(text.into());
            st.set_coverage_fix_label(fix.into());
            st.set_coverage_fix_builder(builder);
        }
    }
}

fn fill_download(st: &AnalysisState, ctx: &AppCtx, g: &Generation, decision: &DownloadDecision, dl: &Dl, has_bytes: bool) {
    let lang = ctx.lang();
    // Default file name, once per generation (the person may edit it).
    if with(|s| s.file_name_for != g.id) {
        let person = ctx.store.get_profile().map(|p| p.identity.display_name).unwrap_or_default();
        let company = ctx.store.get_application(&g.application_id).map(|a| a.company).unwrap_or_default();
        st.set_file_name(default_file_name(&person, &company, g.revision_number).into());
        with(|s| s.file_name_for = g.id.clone());
    }
    let mode = match decision {
        DownloadDecision::Allowed => 0,
        DownloadDecision::AllowedWithWarning => 1,
        DownloadDecision::Blocked(BlockReason::LegibilityFailed) => 2,
        DownloadDecision::Blocked(BlockReason::RequiresConclusiveVerification { .. }) => 3,
    };
    st.set_dl_mode(mode);
    st.set_blocked_text(match decision {
        DownloadDecision::Blocked(BlockReason::LegibilityFailed) => lang
            .pick(
                "Download bloqueado: este PDF perdeu texto. Corrija numa nova revisão. A correção passa pela verificação antes de liberar o arquivo.",
                "Download blocked: this PDF lost text. Fix it in a new revision. The fix goes through the check before the file is released.",
            )
            .to_string(),
        DownloadDecision::Blocked(BlockReason::RequiresConclusiveVerification { failed_revision_number, .. }) => match lang {
            Lang::PtBr => format!("Download bloqueado: a versão {failed_revision_number} foi reprovada na legibilidade, então cada PDF precisa de uma verificação conclusiva antes de ser salvo."),
            Lang::EnUs => format!("Download blocked: version {failed_revision_number} failed legibility, so every PDF needs a conclusive check before it is saved."),
        },
        _ => String::new(),
    }
    .into());
    let recreate = if has_bytes {
        ""
    } else {
        lang.pick(" Antes de salvar, o app recria o PDF e confere de novo.", " Before saving, the app recreates the PDF and checks it again.")
    };
    let hint = match (mode, &g.coverage) {
        (1, _) => lang.pick("O PDF não teve a legibilidade confirmada. Baixe só se precisar enviar agora.", "The PDF's legibility was not confirmed. Download only if you need to send it now."),
        (_, Coverage::Unavailable(CoverageUnavailable::LanguageMismatch { .. })) => {
            lang.pick("A cobertura fica registrada como indisponível por idioma diferente.", "Coverage is recorded as unavailable because of a different language.")
        }
        _ => lang.pick("Você escolhe a pasta na próxima etapa. O PDF fica só onde você salvar.", "You choose the folder in the next step. The PDF is kept only where you save it."),
    };
    st.set_dl_hint(format!("{hint}{recreate}").into());

    let place = |p: &Path| {
        let folder = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{folder} › {name}")
    };
    st.set_dl_error("".into());
    let (state, placed, note) = match dl {
        Dl::Idle => (0, String::new(), String::new()),
        Dl::Saved { path, recovered } => (
            1,
            place(path),
            match (recovered, lang) {
                (false, Lang::PtBr) => format!("Hash conferido com a geração {}: {}. O nome do arquivo fica registrado na candidatura para você encontrá-lo depois.", g.number, short_hash(&g.sha256)),
                (false, Lang::EnUs) => format!("Hash checked against generation {}: {}. The file name is recorded in the application so you can find it later.", g.number, short_hash(&g.sha256)),
                (true, Lang::PtBr) => format!("Referência recuperada: o hash do arquivo selecionado é o da geração {}, {}. O nome do arquivo fica registrado na candidatura.", g.number, short_hash(&g.sha256)),
                (true, Lang::EnUs) => format!("Reference recovered: the selected file's hash is generation {}'s, {}. The file name is recorded in the application.", g.number, short_hash(&g.sha256)),
            },
        ),
        Dl::Cancelled => (
            2,
            String::new(),
            lang.pick(
                "A versão aprovada e este relatório continuam disponíveis. O envio presumido continua aberto: complete ou corrija abaixo.",
                "The approved version and this report are still available. The presumed submission stays open: complete or correct it below.",
            )
            .into(),
        ),
        Dl::WriteFailed { path } => (
            3,
            String::new(),
            match lang {
                Lang::PtBr => format!("A pasta {} não aceitou o arquivo: o disco pode estar cheio ou sem permissão de gravação. Nenhum arquivo que já estava lá foi alterado.", path.parent().map(|d| d.display().to_string()).unwrap_or_default()),
                Lang::EnUs => format!("The folder {} did not accept the file: the disk may be full or not writable. No file that was already there was changed.", path.parent().map(|d| d.display().to_string()).unwrap_or_default()),
            },
        ),
        Dl::RefPending { path, error, .. } => {
            st.set_dl_error(error.clone().unwrap_or_default().into());
            (
                4,
                place(path),
                lang.pick(
                    "O arquivo foi gravado, mas o registro no histórico da candidatura falhou. Selecione o arquivo salvo: o app confere o hash e completa a referência, sem gerar outro PDF.",
                    "The file was written, but recording it in the application's history failed. Select the saved file: the app checks the hash and completes the reference without generating another PDF.",
                )
                .into(),
            )
        }
    };
    st.set_dl_state(state);
    st.set_dl_place(placed.into());
    st.set_dl_note(note.into());
}

fn fill_presumed(st: &AnalysisState, ctx: &AppCtx, g: &Generation) {
    let lang = ctx.lang();
    match presumed_submission(&ctx.store, g) {
        Some(sub) if sub.state == SubmissionState::Presumed => {
            let status = ctx.store.get_application(&g.application_id).map(|a| a.status).unwrap_or(ApplicationStatus::Sent);
            let gen_n = sub.generation_number.unwrap_or(g.number);
            let rev_n = sub.revision_number.unwrap_or(g.revision_number);
            let situation = match (sub.previous_status, lang) {
                (Some(prev), Lang::PtBr) if prev != status => format!("A situação passou de {} para {}.", status_text(prev, lang), status_text(status, lang)),
                (Some(prev), Lang::EnUs) if prev != status => format!("The status changed from {} to {}.", status_text(prev, lang), status_text(status, lang)),
                (_, Lang::PtBr) => format!("A situação {} foi mantida.", status_text(status, lang)),
                (_, Lang::EnUs) => format!("The {} status was kept.", status_text(status, lang)),
            };
            st.set_presumed(1);
            st.set_presumed_title(lang.pick("Envio presumido registrado", "Presumed submission recorded").into());
            st.set_presumed_text(match lang {
                Lang::PtBr => format!("A geração {gen_n} foi a primeira apta da versão {rev_n}, então o app registrou um envio presumido com detalhes pendentes. {situation}"),
                Lang::EnUs => format!("Generation {gen_n} was the first eligible one of version {rev_n}, so the app recorded a presumed submission with details pending. {situation}"),
            }
            .into());
        }
        Some(_) => {
            st.set_presumed(2);
            st.set_presumed_title(lang.pick("Indicação de envio descartada", "Submission indication discarded").into());
            st.set_presumed_text(lang.pick(
                "A indicação fica no histórico da candidatura. Você ainda pode documentar um envio desta versão pela candidatura.",
                "The indication stays in the application's history. You can still document a submission of this version from the application.",
            ).into());
        }
        None => st.set_presumed(0),
    }
}

fn fill_facts(st: &AnalysisState, ctx: &AppCtx, g: &Generation, previous: Option<&Generation>, changed: bool, has_bytes: bool) {
    let lang = ctx.lang();
    let how = match (g.background, previous.is_some()) {
        (true, _) => lang.pick("em segundo plano", "in the background"),
        (false, true) => lang.pick("recriada no desktop", "recreated in the desktop"),
        (false, false) => lang.pick("gerada no desktop", "generated in the desktop"),
    };
    let approval = ctx.store.get_approval(&g.approval_id).ok();
    let mut facts = vec![
        AnFact { label: lang.pick("Geração", "Generation").into(), value: format!("{}, {how}", g.number).into(), mono: false },
        AnFact {
            label: lang.pick("Revisão", "Revision").into(),
            value: match &approval {
                Some(a) => format!("{} {}, {} {}", lang.pick("Versão", "Version"), g.revision_number, lang.pick("aprovada", "approved"), local_text(ctx, a.info.approved_at)),
                None => format!("{} {}", lang.pick("Versão", "Version"), g.revision_number),
            }
            .into(),
            mono: false,
        },
    ];
    let desc = g.description_id.as_deref().and_then(|id| ctx.store.get_description(id).ok());
    facts.push(AnFact {
        label: lang.pick("Anúncio", "Job ad").into(),
        value: match desc {
            Some(d) => format!(
                "{} {}, {}",
                lang.pick("Versão", "Version"),
                d.number,
                d.lang.map(|l| l.as_str().to_string()).unwrap_or_else(|| lang.pick("idioma indeterminado", "undetermined language").into())
            ),
            None => lang.pick("Sem descrição", "No description").into(),
        }
        .into(),
        mono: false,
    });
    if let Some(a) = &approval {
        facts.push(AnFact { label: lang.pick("Currículo", "Resume").into(), value: lang_name(a.info.lang, lang).into(), mono: false });
    }
    facts.push(AnFact { label: lang.pick("Hash SHA-256", "SHA-256 hash").into(), value: short_hash(&g.sha256).into(), mono: true });
    facts.push(AnFact { label: lang.pick("Motor e modelo", "Engine and template").into(), value: format!("{} · {}", g.versions.engine, g.versions.template).into(), mono: false });
    facts.push(AnFact { label: lang.pick("Regras de análise", "Analysis rules").into(), value: g.versions.rules.clone().into(), mono: false });
    st.set_facts(model(facts));

    let note = match previous {
        Some(p) if p.background => {
            let asked = match lang {
                Lang::PtBr => format!("O {} pediu a geração {} {}, em segundo plano.", agent_of(&p.origin, lang), p.number, local_text(ctx, p.created_at)),
                Lang::EnUs => format!("{} requested generation {} {}, in the background.", agent_of(&p.origin, lang), p.number, local_text(ctx, p.created_at)),
            };
            let tail = if changed {
                lang.pick(" Para baixar, o app recriou o PDF e o resultado mudou. As duas gerações ficam no histórico.", " To download, the app recreated the PDF and the result changed. Both generations stay in the history.")
            } else {
                lang.pick(" Para baixar, o app recriou o PDF da versão aprovada e analisou os novos bytes. O resultado foi o mesmo.", " To download, the app recreated the PDF of the approved version and analysed the new bytes. The result was the same.")
            };
            format!("{asked}{tail}")
        }
        Some(p) => match (changed, lang) {
            (true, Lang::PtBr) => format!("O app recriou o PDF da geração {} e o resultado mudou. As duas gerações ficam no histórico.", p.number),
            (true, Lang::EnUs) => format!("The app recreated the PDF of generation {} and the result changed. Both generations stay in the history.", p.number),
            (false, Lang::PtBr) => format!("O app recriou o PDF da geração {} e analisou os novos bytes. O resultado foi o mesmo.", p.number),
            (false, Lang::EnUs) => format!("The app recreated the PDF of generation {} and analysed the new bytes. The result was the same.", p.number),
        },
        None if g.background => match lang {
            Lang::PtBr => format!("O {} pediu a geração {} {}, em segundo plano. Para baixar, o app recria o PDF da versão aprovada e analisa os novos bytes.", agent_of(&g.origin, lang), g.number, local_text(ctx, g.created_at)),
            Lang::EnUs => format!("{} requested generation {} {}, in the background. To download, the app recreates the PDF of the approved version and analyses the new bytes.", agent_of(&g.origin, lang), g.number, local_text(ctx, g.created_at)),
        },
        None if has_bytes => lang.pick("Gerada nesta janela. O PDF fica só na memória até você salvar.", "Generated in this window. The PDF stays only in memory until you save it.").into(),
        None => lang.pick("Os bytes desta geração não ficaram guardados. Para baixar, o app recria o PDF e analisa os novos bytes.", "The bytes of this generation were not kept. To download, the app recreates the PDF and analyses the new bytes.").into(),
    };
    st.set_gen_note(note.into());
}

// ------------------------------------------------------------------ screenshots

/// Puts the screen in a download state for `--screenshot analysis-<variant>` (visual checks
/// of states that need the native dialog or a disk failure).
pub fn debug_download_state(app: &AppWindow, ctx: &Rc<AppCtx>, variant: &str) {
    let path = PathBuf::from("/home/marina/Documentos/Candidaturas").join(app.global::<AnalysisState>().get_file_name().as_str());
    with(|s| {
        s.dl = match variant {
            "saved" => Dl::Saved { path, recovered: false },
            "cancelled" => Dl::Cancelled,
            "write" => Dl::WriteFailed { path },
            "ref" => Dl::RefPending { intent_id: String::new(), path, error: None },
            _ => Dl::Idle,
        };
        if variant == "blocked" {
            s.blocked_during_save = true;
        }
    });
    refresh(app, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_counts() {
        assert_eq!(
            summary_sentence([7, 3, 2, 1, 1], Lang::PtBr),
            "Dos 7 pontos da vaga, 3 estão cobertos, 2 em parte, 1 ausente e 1 depende de revisão."
        );
        assert_eq!(summary_sentence([2, 1, 0, 0, 1], Lang::EnUs), "Of the 2 points of the job, 1 is covered and 1 needs review.");
    }

    #[test]
    fn file_names() {
        assert_eq!(default_file_name("Marina Duarte", "Rota Fintech", 3), "Curriculo-Marina-Duarte-Rota-Fintech-v3.pdf");
        assert_eq!(default_file_name("", "Ipê Bank & Co.", 1), "Curriculo-Ipe-Bank-Co-v1.pdf");
        assert_eq!(normalized_file_name("meu cv", "x.pdf"), "meu cv.pdf");
        assert_eq!(normalized_file_name("  ", "x.pdf"), "x.pdf");
        assert_eq!(normalized_file_name("a/b.PDF", "x.pdf"), "ab.PDF");
    }

    #[test]
    fn lists_and_hashes() {
        assert_eq!(join_list(&["A".into(), "B".into(), "C".into()], Lang::PtBr), "A, B e C");
        assert_eq!(short_hash("9c1e00000000004b7a"), "9c1e…4b7a");
    }
}
