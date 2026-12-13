//! Pure text building of the detail screen (pt-BR / en-US): origins, step dates, history
//! titles, resume versions, submissions, time input and friendly error messages.

use apply_nook_core::actions::NextAction;
use apply_nook_core::events::{EventData, InvalidationReason, StatusReason};
use apply_nook_core::generation::{CancelReason, Coverage, Generation, JobStage, Verdict};
use apply_nook_core::steps::StepEdit;
use apply_nook_core::{ApplicationStatus, CloseReason, Code, CoreError, Origin, WorkMode};
use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

use crate::i18n::{self, Lang};
use crate::AppStatus;

/// Core status → UI enum.
pub fn ui_status(s: ApplicationStatus) -> AppStatus {
    match s {
        ApplicationStatus::Saved => AppStatus::Saved,
        ApplicationStatus::Preparing => AppStatus::Preparing,
        ApplicationStatus::Sent => AppStatus::Sent,
        ApplicationStatus::InProcess => AppStatus::InProcess,
        ApplicationStatus::Offer => AppStatus::Offer,
        ApplicationStatus::Closed => AppStatus::Closed,
    }
}

/// Status order of the "Mudar situação" radio list.
pub const STATUS_ORDER: [ApplicationStatus; 6] = [
    ApplicationStatus::Saved,
    ApplicationStatus::Preparing,
    ApplicationStatus::Sent,
    ApplicationStatus::InProcess,
    ApplicationStatus::Offer,
    ApplicationStatus::Closed,
];

/// Close reasons in the order of the dialog's select.
pub const CLOSE_REASONS: [CloseReason; 6] = [
    CloseReason::Rejected,
    CloseReason::Withdrawn,
    CloseReason::PositionCancelled,
    CloseReason::OfferAccepted,
    CloseReason::OfferDeclined,
    CloseReason::Other,
];

/// Work modes in the order of the details drawer select (index 0 = not informed).
pub const MODES: [WorkMode; 3] = [WorkMode::Remote, WorkMode::Hybrid, WorkMode::OnSite];

pub fn status_name(s: ApplicationStatus, lang: Lang) -> &'static str {
    i18n::status_label(ui_status(s), lang)
}

pub fn close_reason_label(r: CloseReason, lang: Lang) -> &'static str {
    match r {
        CloseReason::Rejected => lang.pick("Recusa da empresa", "Rejected by the company"),
        CloseReason::Withdrawn => lang.pick("Desistência", "Withdrawn"),
        CloseReason::PositionCancelled => lang.pick("Vaga cancelada", "Position cancelled"),
        CloseReason::OfferAccepted => lang.pick("Oferta aceita", "Offer accepted"),
        CloseReason::OfferDeclined => lang.pick("Oferta recusada", "Offer declined"),
        CloseReason::Other => lang.pick("Outro motivo", "Other reason"),
    }
}

pub fn mode_label(m: WorkMode, lang: Lang) -> &'static str {
    match m {
        WorkMode::Remote => lang.pick("Remoto", "Remote"),
        WorkMode::Hybrid => lang.pick("Híbrido", "Hybrid"),
        WorkMode::OnSite => lang.pick("Presencial", "On-site"),
    }
}

/// Name of whoever performed an operation, as the object of "por/pelo" ("by").
fn agent_name(origin: &Origin, lang: Lang) -> String {
    match origin {
        Origin::Ui => lang.pick("você", "you").into(),
        Origin::Mcp { client_name, .. } => client_name.clone(),
        Origin::Service => lang.pick("serviço MCP", "the MCP service").into(),
    }
}

/// "por você" / "pelo Claude Desktop" ("by you" / "by Claude Desktop").
pub fn by(origin: &Origin, lang: Lang) -> String {
    match (lang, origin) {
        (Lang::PtBr, Origin::Ui) => "por você".into(),
        (Lang::PtBr, _) => format!("pelo {}", agent_name(origin, lang)),
        (Lang::EnUs, _) => format!("by {}", agent_name(origin, lang)),
    }
}

/// "Registrado por você" / "Recorded by Claude Desktop".
pub fn recorded_by(origin: &Origin, lang: Lang) -> String {
    format!("{} {}", lang.pick("Registrado", "Recorded"), by(origin, lang))
}

/// "Cadastrada em 10 nov pelo Claude Desktop" / "Added on Nov 10 by Claude Desktop".
pub fn registered_line(created: NaiveDate, origin: &Origin, today: NaiveDate, lang: Lang) -> String {
    let date = i18n::short_date(created, today, lang);
    match lang {
        Lang::PtBr => format!("Cadastrada em {date} {}", by(origin, lang)),
        Lang::EnUs => format!("Added on {date} {}", by(origin, lang)),
    }
}

/// "hoje" / "em 20 nov" ("today" / "on Nov 20").
fn on_day(d: NaiveDate, today: NaiveDate, lang: Lang) -> String {
    if d == today {
        lang.pick("hoje", "today").into()
    } else {
        format!("{} {}", lang.pick("em", "on"), i18n::short_date(d, today, lang))
    }
}

/// "15:00" / "3:00 PM".
pub fn clock_time(t: NaiveTime, lang: Lang) -> String {
    i18n::time(NaiveDate::default().and_time(t), lang)
}

/// "hoje, 15:00" / "5 dez" for a planned date.
fn planned(date: NaiveDate, time: Option<NaiveTime>, today: NaiveDate, lang: Lang) -> String {
    let day = if date == today { lang.pick("hoje", "today").to_string() } else { i18n::short_date(date, today, lang) };
    match time {
        Some(t) => format!("{day}, {}", clock_time(t, lang)),
        None => day,
    }
}

/// Meta line of a step: "Concluída em 20 nov", "Prevista para hoje, 15:00", "Sem data prevista".
pub fn step_meta(done: bool, done_on: Option<NaiveDate>, date: Option<NaiveDate>, time: Option<NaiveTime>, today: NaiveDate, lang: Lang) -> String {
    if done {
        return match done_on {
            Some(d) => format!("{} {}", lang.pick("Concluída", "Done"), on_day(d, today, lang)),
            None => lang.pick("Concluída", "Done").into(),
        };
    }
    match date {
        Some(d) => format!("{} {}", lang.pick("Prevista para", "Planned for"), planned(d, time, today, lang)),
        None => lang.pick("Sem data prevista", "No planned date").into(),
    }
}

/// Collapsed summary of a "Gerenciar etapas" item.
pub fn draft_summary(e: &StepEdit, is_new: bool, today: NaiveDate, lang: Lang) -> String {
    if e.done {
        return step_meta(true, e.done_on, None, None, today, lang);
    }
    let state = if is_new { lang.pick("Nova etapa", "New step") } else { lang.pick("Pendente", "Pending") };
    match e.planned_date {
        Some(d) => format!("{state} · {} {}", lang.pick("prevista para", "planned for"), planned(d, e.planned_time, today, lang)),
        None => state.into(),
    }
}

/// Display title of a step ("Etapa sem título" when empty).
pub fn step_title(title: &str, lang: Lang) -> String {
    let t = title.trim();
    if t.is_empty() { lang.pick("Etapa sem título", "Untitled step").into() } else { t.into() }
}

/// "5 etapas · 3 concluídas".
pub fn steps_count(total: usize, done: usize, lang: Lang) -> String {
    match lang {
        Lang::PtBr => format!("{total} {} · {done} {}", i18n::plural(total as i64, "etapa", "etapas"), i18n::plural(done as i64, "concluída", "concluídas")),
        Lang::EnUs => format!("{total} {} · {done} done", i18n::plural(total as i64, "step", "steps")),
    }
}

/// Overline of the next-action strip, upper case: "PRÓXIMA AÇÃO · HOJE, 15:00".
pub fn next_overline(next: &NextAction, today: NaiveDate, lang: Lang) -> (String, crate::WhenTone) {
    let (when, tone) = match next.due_date {
        Some(d) => {
            let at = next.due_time.map(|t| d.and_time(t));
            let (mut s, tone) = i18n::due_text(d, at, today, lang);
            if let (crate::WhenTone::Neutral | crate::WhenTone::Overdue, Some(t)) = (tone, next.due_time) {
                if tone == crate::WhenTone::Neutral {
                    s = format!("{s}, {}", clock_time(t, lang));
                }
            }
            (s, tone)
        }
        None => (lang.pick("Sem data", "No date").to_string(), crate::WhenTone::Neutral),
    };
    (format!("{} · {}", lang.pick("Próxima ação", "Next action"), when).to_uppercase(), tone)
}

/// Text of the progress stage of a generation job.
pub fn stage_text(stage: Option<JobStage>, lang: Lang) -> &'static str {
    match stage {
        None | Some(JobStage::Queued) => lang.pick("Na fila, aguardando o serviço MCP", "Queued, waiting for the MCP service"),
        Some(JobStage::Rendering) => lang.pick("Montando o PDF", "Rendering the PDF"),
        Some(JobStage::Analyzing) => lang.pick("Analisando o texto extraído", "Analysing the extracted text"),
        Some(JobStage::Publishing) => lang.pick("Publicando o resultado", "Publishing the result"),
    }
}

pub fn cancel_reason_text(r: CancelReason, lang: Lang) -> &'static str {
    match r {
        CancelReason::ByPerson => lang.pick("cancelada por você", "cancelled by you"),
        CancelReason::PermissionRevoked => lang.pick("cancelada porque a permissão do agente foi removida", "cancelled because the agent's permission was removed"),
        CancelReason::ServiceDisabled => lang.pick("cancelada porque o serviço MCP foi desativado", "cancelled because the MCP service was disabled"),
        CancelReason::ApplicationDeleted => lang.pick("cancelada porque a candidatura foi excluída", "cancelled because the application was deleted"),
    }
}

/// "Análise: legível, 2 apontamentos" from a generation.
pub fn analysis_summary(g: &Generation, lang: Lang) -> String {
    let verdict = match g.verdict {
        Verdict::Legible => lang.pick("legível", "legible"),
        Verdict::Inconclusive => lang.pick("inconclusiva", "inconclusive"),
        Verdict::Failed => lang.pick("legibilidade reprovada", "legibility failed"),
    };
    let detail = match &g.coverage {
        Coverage::Available { findings, .. } => {
            let n = findings
                .iter()
                .filter(|f| f.classification != apply_nook_core::ats::Classification::Covered)
                .count() as i64;
            match (lang, n) {
                (Lang::PtBr, 0) => "nenhum apontamento".to_string(),
                (Lang::PtBr, n) => format!("{n} {}", i18n::plural(n, "apontamento", "apontamentos")),
                (Lang::EnUs, 0) => "no findings".to_string(),
                (Lang::EnUs, n) => format!("{n} {}", i18n::plural(n, "finding", "findings")),
            }
        }
        Coverage::Unavailable(_) => lang.pick("sem comparação com a vaga", "no comparison with the job").into(),
    };
    format!("{}: {verdict}, {detail}", lang.pick("Análise", "Analysis"))
}

fn invalidation_text(r: InvalidationReason, lang: Lang) -> &'static str {
    match r {
        InvalidationReason::DraftEdited => lang.pick("O rascunho foi editado", "The draft was edited"),
        InvalidationReason::DescriptionEdited => lang.pick("A descrição da vaga mudou", "The job description changed"),
        InvalidationReason::ProfileItemChanged => lang.pick("Um item do perfil usado mudou", "A profile item in use changed"),
        InvalidationReason::ProfileItemDeleted => lang.pick("Um item do perfil usado foi excluído", "A profile item in use was deleted"),
        InvalidationReason::Restored => lang.pick("Restauração de cópia de segurança", "Backup restored"),
    }
}

/// Title and origin line of a history event. `feedback` resolves a feedback id to its
/// content and channel.
pub fn event_texts(
    data: &EventData,
    origin: &Origin,
    lang: Lang,
    feedback: impl Fn(&str) -> Option<(String, Option<String>)>,
) -> (String, String) {
    let who = recorded_by(origin, lang);
    let with_channel = |channel: &Option<String>| match channel {
        Some(c) if !c.trim().is_empty() => format!("{c} · {}", who.to_lowercase_first()),
        _ => who.clone(),
    };
    let p = |pt: &str, en: &str| lang.pick(pt, en).to_string();
    match data {
        EventData::Created { .. } => (p("Candidatura cadastrada", "Application added"), capitalize(&by(origin, lang))),
        EventData::DetailsEdited { .. } => (p("Detalhes da vaga editados", "Job details edited"), who),
        EventData::StatusChanged { from, to, reason, close_reason, note, revision_number } => {
            let mut title = format!("{}: {} → {}", p("Situação alterada", "Status changed"), status_name(*from, lang), status_name(*to, lang));
            if let Some(r) = close_reason {
                title = format!("{title} ({})", close_reason_label(*r, lang));
            }
            let meta = match (note, reason) {
                (Some(n), _) if !n.trim().is_empty() => n.clone(),
                (_, StatusReason::PresumedSubmission) => match (lang, revision_number) {
                    (Lang::PtBr, Some(n)) => format!("Primeira geração apta da versão {n}"),
                    (Lang::EnUs, Some(n)) => format!("First eligible generation of version {n}"),
                    _ => p("Primeira geração apta do PDF", "First eligible PDF generation"),
                },
                (_, StatusReason::PresumptionDiscarded) => p("Envio presumido descartado", "Presumed submission discarded"),
                (_, StatusReason::DeclaredSubmission) => p("Envio registrado", "Submission recorded"),
                _ => who,
            };
            (title, meta)
        }
        EventData::StepCompleted { title, .. } => (format!("{}: {}", p("Etapa concluída", "Step completed"), step_title(title, lang)), who),
        EventData::StepUncompleted { title, .. } => (
            format!("{}: {}", p("Etapa desmarcada", "Step unmarked"), step_title(title, lang)),
            format!("{} · {}", p("Correção", "Correction"), who.to_lowercase_first()),
        ),
        EventData::StepsEdited { added, removed, edited, reordered } => {
            let mut parts = Vec::new();
            let count = |n: usize, pt1: &str, ptn: &str, en: &str| -> Option<String> {
                (n > 0).then(|| match lang {
                    Lang::PtBr => format!("{n} {}", i18n::plural(n as i64, pt1, ptn)),
                    Lang::EnUs => format!("{n} {en}"),
                })
            };
            parts.extend(count(added.len(), "adicionada", "adicionadas", "added"));
            parts.extend(count(removed.len(), "removida", "removidas", "removed"));
            parts.extend(count(edited.len(), "editada", "editadas", "edited"));
            if *reordered {
                parts.push(p("ordem alterada", "order changed"));
            }
            let title = if parts.is_empty() { p("Etapas editadas", "Steps edited") } else { format!("{}: {}", p("Etapas editadas", "Steps edited"), parts.join(", ")) };
            (title, who)
        }
        EventData::Feedback { feedback_id, channel, .. } => {
            let (content, ch) = feedback(feedback_id).unwrap_or_default();
            let title = if content.is_empty() { p("Retorno registrado", "Reply recorded") } else { format!("{}: {content}", p("Retorno", "Reply")) };
            (title, with_channel(&ch.or_else(|| channel.clone())))
        }
        EventData::ActionCompleted { description, .. } => (format!("{}: {description}", p("Ação concluída", "Action completed")), who),
        EventData::DescriptionEdited { number, .. } => (
            match lang {
                Lang::PtBr => format!("Descrição da vaga salva (versão {number})"),
                Lang::EnUs => format!("Job description saved (version {number})"),
            },
            who,
        ),
        EventData::DescriptionFormatted { number, .. } => (
            match lang {
                Lang::PtBr => format!("Descrição da vaga formatada (versão {number})"),
                Lang::EnUs => format!("Job description formatted (version {number})"),
            },
            who,
        ),
        EventData::SubmissionRegistered { channel, .. } => (p("Envio registrado", "Submission recorded"), with_channel(channel)),
        EventData::SubmissionPresumed { revision_number, .. } => (
            match lang {
                Lang::PtBr => format!("Envio presumido: versão {revision_number}"),
                Lang::EnUs => format!("Presumed submission: version {revision_number}"),
            },
            p("Primeira geração apta do PDF", "First eligible PDF generation"),
        ),
        EventData::SubmissionDocumented { channel, .. } => (p("Envio documentado", "Submission documented"), with_channel(channel)),
        EventData::SubmissionDiscarded { restored_status, .. } => (
            p("Envio presumido descartado", "Presumed submission discarded"),
            match restored_status {
                Some(s) => format!("{} {}", p("A situação voltou para", "Status restored to"), status_name(*s, lang)),
                None => who,
            },
        ),
        EventData::SubmissionSuperseded { .. } => (p("Envio presumido substituído", "Presumed submission superseded"), p("Uma versão mais nova foi gerada", "A newer version was generated")),
        EventData::ResumeDraftSaved { number, .. } => (version_title(lang, "Rascunho da versão {} salvo", "Draft of version {} saved", *number), who),
        EventData::ResumeApproved { number, .. } => (version_title(lang, "Versão {} do currículo aprovada", "Resume version {} approved", *number), who),
        EventData::ApprovalInvalidated { number, reason, .. } => (
            version_title(lang, "Aprovação da versão {} retirada", "Approval of version {} withdrawn", *number),
            invalidation_text(*reason, lang).into(),
        ),
        EventData::ResumeGenerated { revision_number, verdict, historical, .. } => {
            let v = match verdict {
                Verdict::Legible => p("Legível", "Legible"),
                Verdict::Inconclusive => p("Análise inconclusiva", "Inconclusive analysis"),
                Verdict::Failed => p("Legibilidade reprovada", "Legibility failed"),
            };
            let meta = if *historical { format!("{v} · {}", p("resultado guardado no histórico", "result kept in history")) } else { v };
            (version_title(lang, "PDF gerado da versão {}", "PDF generated from version {}", *revision_number), format!("{meta} · {}", who.to_lowercase_first()))
        }
        EventData::GenerationFailed { revision_number, .. } => (version_title(lang, "Falha ao gerar o PDF da versão {}", "PDF generation failed for version {}", *revision_number), who),
        EventData::GenerationCancelled { revision_number, reason, .. } => (
            version_title(lang, "Geração do PDF da versão {} cancelada", "PDF generation of version {} cancelled", *revision_number),
            capitalize(cancel_reason_text(*reason, lang)),
        ),
        EventData::PdfDownloaded { file_name, .. } => (format!("{}: {file_name}", p("PDF salvo", "PDF saved")), who),
        EventData::Archived => (p("Candidatura arquivada", "Application archived"), who),
        EventData::Unarchived => (p("Candidatura recuperada", "Application restored"), who),
        #[allow(unreachable_patterns)]
        _ => (p("Registro", "Record"), who),
    }
}

fn version_title(lang: Lang, pt: &str, en: &str, n: u32) -> String {
    lang.pick(pt, en).replacen("{}", &n.to_string(), 1)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

trait LowerFirst {
    fn to_lowercase_first(&self) -> String;
}

impl LowerFirst for String {
    fn to_lowercase_first(&self) -> String {
        let mut c = self.chars();
        match c.next() {
            Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    }
}

/// Date typed in a field: pt-BR "03/12/2025", en-US "12/03/2025".
pub fn date_input(d: NaiveDate, lang: Lang) -> String {
    match lang {
        Lang::PtBr => format!("{:02}/{:02}/{}", d.day(), d.month(), d.year()),
        Lang::EnUs => format!("{:02}/{:02}/{}", d.month(), d.day(), d.year()),
    }
}

/// Time typed in a field: always 24h "15:00" (also accepted on input in en-US).
pub fn time_input(t: NaiveTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// Parses "15:00", "9:30", "15h", "15h30", "3 PM", "3:30 pm". Empty → Ok(None).
pub fn parse_time(text: &str) -> Result<Option<NaiveTime>, ()> {
    let t = text.trim().to_lowercase().replace(' ', "");
    if t.is_empty() {
        return Ok(None);
    }
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', 'h']) {
        Some((h, m)) => (h.to_string(), if m.is_empty() { "0".to_string() } else { m.to_string() }),
        None => (body.clone(), "0".to_string()),
    };
    let (mut h, m): (u32, u32) = (h.parse().map_err(|_| ())?, m.parse().map_err(|_| ())?);
    match pm {
        Some(true) if (1..=12).contains(&h) => h = h % 12 + 12,
        Some(false) if (1..=12).contains(&h) => h %= 12,
        Some(_) => return Err(()),
        None => {}
    }
    NaiveTime::from_hms_opt(h, m, 0).map(Some).ok_or(())
}

/// "Hoje às 11:42" / "em 14 nov" for an instant (local time).
pub fn at_text(t: NaiveDateTime, today: NaiveDate, lang: Lang) -> String {
    if t.date() == today {
        format!("{} {}", lang.pick("hoje às", "today at"), i18n::time(t, lang))
    } else {
        on_day(t.date(), today, lang)
    }
}

/// Friendly message for a core error (never the raw error).
pub fn error_text(err: &CoreError, lang: Lang) -> String {
    let p = |pt: &str, en: &str| lang.pick(pt, en).to_string();
    match err {
        CoreError::Conflict { .. } => p(
            "Esta candidatura foi alterada em outro lugar enquanto você editava. A tela foi atualizada: confira e tente de novo.",
            "This application was changed elsewhere while you were editing. The screen was refreshed: check it and try again.",
        ),
        CoreError::NotFound { .. } => p("Este registro não existe mais. A tela foi atualizada.", "This record no longer exists. The screen was refreshed."),
        _ => match err.code() {
            Some(Code::RequiredField) => p("Preencha os campos obrigatórios.", "Fill in the required fields."),
            Some(Code::InvalidFormat) => p("Confira o formato dos campos.", "Check the format of the fields."),
            Some(Code::CloseReasonRequired) => p("Escolha o motivo do encerramento.", "Choose why the application was closed."),
            Some(Code::StepNotCurrent) => p("Só a etapa atual pode ser marcada como concluída.", "Only the current step can be marked as done."),
            Some(Code::StepNotLastDone) => p("Só a última etapa concluída pode ser desmarcada.", "Only the last completed step can be unmarked."),
            Some(Code::StepDoneCannotBeRemoved) => p("Etapas concluídas não podem ser removidas.", "Completed steps cannot be removed."),
            Some(Code::StepInvalidOrder) => p("Etapas concluídas ficam na posição em que foram feitas.", "Completed steps keep their position."),
            Some(Code::RevisionNotApproved | Code::RevisionNotCurrent | Code::NothingToGenerate) => p(
                "Esta versão não está aprovada como a atual. Revise e aprove antes de gerar o PDF.",
                "This version is not the current approved one. Review and approve it before generating the PDF.",
            ),
            Some(Code::ApplicationArchived) => p("A candidatura está arquivada. Recupere-a para fazer isso.", "The application is archived. Restore it to do this."),
            Some(Code::ApplicationNotArchived) => p("A candidatura já está ativa.", "The application is already active."),
            Some(Code::SubmissionInvalidState) => p("Este envio já foi atualizado.", "This submission was already updated."),
            Some(Code::JobTerminal) => p("A geração já terminou e o resultado foi mantido.", "The generation already finished; its result was kept."),
            Some(Code::LanguageUndetermined) => p("Confirme o idioma da vaga.", "Confirm the job language."),
            _ => p("Não foi possível concluir a ação. Tente de novo.", "The action could not be completed. Try again."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn mcp() -> Origin {
        Origin::Mcp { connection_id: "c".into(), client_name: "Claude Desktop".into() }
    }

    #[test]
    fn origins_and_registration() {
        let today = d(2025, 12, 3);
        assert_eq!(registered_line(d(2025, 11, 10), &mcp(), today, Lang::PtBr), "Cadastrada em 10 nov pelo Claude Desktop");
        assert_eq!(registered_line(d(2025, 11, 10), &Origin::Ui, today, Lang::PtBr), "Cadastrada em 10 nov por você");
        assert_eq!(registered_line(d(2025, 11, 10), &Origin::Ui, today, Lang::EnUs), "Added on Nov 10 by you");
        assert_eq!(recorded_by(&mcp(), Lang::PtBr), "Registrado pelo Claude Desktop");
    }

    #[test]
    fn step_meta_texts() {
        let today = d(2025, 12, 3);
        let at = NaiveTime::from_hms_opt(15, 0, 0);
        assert_eq!(step_meta(true, Some(d(2025, 11, 20)), None, None, today, Lang::PtBr), "Concluída em 20 nov");
        assert_eq!(step_meta(true, Some(today), None, None, today, Lang::PtBr), "Concluída hoje");
        assert_eq!(step_meta(false, None, Some(today), at, today, Lang::PtBr), "Prevista para hoje, 15:00");
        assert_eq!(step_meta(false, None, Some(d(2025, 12, 5)), at, today, Lang::EnUs), "Planned for Dec 5, 3:00 PM");
        assert_eq!(step_meta(false, None, None, None, today, Lang::PtBr), "Sem data prevista");
        assert_eq!(steps_count(5, 3, Lang::PtBr), "5 etapas · 3 concluídas");
        assert_eq!(steps_count(1, 1, Lang::PtBr), "1 etapa · 1 concluída");
    }

    #[test]
    fn times() {
        let t = |h, m| Ok(NaiveTime::from_hms_opt(h, m, 0));
        assert_eq!(parse_time("15:00"), t(15, 0));
        assert_eq!(parse_time("9:30"), t(9, 30));
        assert_eq!(parse_time("15h"), t(15, 0));
        assert_eq!(parse_time("15h30"), t(15, 30));
        assert_eq!(parse_time("3 PM"), t(15, 0));
        assert_eq!(parse_time("12:15 am"), t(0, 15));
        assert_eq!(parse_time(""), Ok(None));
        assert!(parse_time("25:00").is_err());
        assert!(parse_time("abc").is_err());
        assert_eq!(time_input(NaiveTime::from_hms_opt(9, 5, 0).unwrap()), "09:05");
        assert_eq!(date_input(d(2025, 12, 3), Lang::PtBr), "03/12/2025");
        assert_eq!(date_input(d(2025, 12, 3), Lang::EnUs), "12/03/2025");
    }

    #[test]
    fn history_titles() {
        let data = EventData::StatusChanged {
            from: ApplicationStatus::Preparing,
            to: ApplicationStatus::Sent,
            reason: StatusReason::PresumedSubmission,
            close_reason: None,
            note: None,
            revision_number: Some(2),
        };
        let (title, meta) = event_texts(&data, &Origin::Service, Lang::PtBr, |_| None);
        assert_eq!(title, "Situação alterada: Em preparação → Enviada");
        assert_eq!(meta, "Primeira geração apta da versão 2");
        let fb = EventData::Feedback { feedback_id: "f".into(), channel: None, received_on: d(2025, 12, 2) };
        let (title, meta) = event_texts(&fb, &Origin::Ui, Lang::PtBr, |_| Some(("Entrevista confirmada".into(), Some("E-mail".into()))));
        assert_eq!(title, "Retorno: Entrevista confirmada");
        assert_eq!(meta, "E-mail · registrado por você");
        let (title, _) = event_texts(&EventData::StepCompleted { step_id: "s".into(), title: "".into(), position: 1 }, &mcp(), Lang::EnUs, |_| None);
        assert_eq!(title, "Step completed: Untitled step");
    }

    #[test]
    fn next_action_overline() {
        let today = d(2025, 12, 3);
        let next = NextAction {
            source: apply_nook_core::actions::NextActionSource::Action { action_id: "a".into() },
            description: "Entrevista".into(),
            due_date: Some(today),
            due_time: NaiveTime::from_hms_opt(15, 0, 0),
            step_id: None,
        };
        assert_eq!(next_overline(&next, today, Lang::PtBr).0, "PRÓXIMA AÇÃO · HOJE, 15:00");
        let later = NextAction { due_date: Some(d(2025, 12, 5)), ..next };
        assert_eq!(next_overline(&later, today, Lang::PtBr).0, "PRÓXIMA AÇÃO · SEX, 5 DEZ, 15:00");
    }
}
