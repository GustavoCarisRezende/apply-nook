//! Notificações (05-notificacoes.md): agent requests and proposals, and results of
//! agent-requested PDF generations. Cards are built here from `core::notifications`;
//! each action button carries a code handled by [`act`].

use std::cell::RefCell;
use std::rc::Rc;

use apply_nook_core::applications::{DuplicateMatch, DuplicateMatchKind};
use apply_nook_core::generation::{CancelReason, Verdict};
use apply_nook_core::mcp::{ClientKind, IntakeDecision, IntakeResolveOutcome, ProposedAction};
use apply_nook_core::notifications::{
    LinkTarget, Notification, NotificationGroup, NotificationPackage, NotificationPayload, NotificationState,
    ResolutionResult,
};
use apply_nook_core::profile::{ProfileItemKind, SourceRef};
use apply_nook_core::{ApplicationStatus, Code, CoreError};
use chrono::{DateTime, Utc};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{AppWindow, Nav, NavParams, NotifAction, NotifCard, NotifRow, NotificationsState, Page};

thread_local! {
    /// Intake notification whose similar records changed when the person decided
    /// (`DataChanged`): the card is shown again with a note.
    static CHANGED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Register the callbacks of `NotificationsState` (once, at startup).
pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<NotificationsState>();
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
        let ctx = ctx.clone();
        st.on_act(move |id, code| {
            if let Some(app) = weak.upgrade() {
                act(&app, &ctx, &id, &code);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_open_link(move |id| {
            if let Some(app) = weak.upgrade() {
                open_link(&app, &ctx, &id);
            }
        });
    }
    {
        let weak = app.as_weak();
        st.on_dismiss_error(move || {
            if let Some(app) = weak.upgrade() {
                app.global::<NotificationsState>().set_error_text("".into());
            }
        });
    }
}

/// Group of the type filter index (0 = all).
fn group_of_filter(i: i32) -> Option<NotificationGroup> {
    match i {
        1 => Some(NotificationGroup::Intake),
        2 => Some(NotificationGroup::Profile),
        3 => Some(NotificationGroup::Resume),
        4 => Some(NotificationGroup::Pdf),
        _ => None,
    }
}

/// Fill `NotificationsState` from the data (on navigation, language change and every data change).
pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<NotificationsState>();
    let lang = ctx.lang();
    let state = if st.get_tab() == 1 { NotificationState::Resolved } else { NotificationState::Pending };
    let counts = ctx.store.notification_counts().unwrap_or_default();
    st.set_pending_count(counts.pending as i32);
    st.set_resolved_count(counts.resolved as i32);
    let (total, by_group) = match state {
        NotificationState::Pending => (counts.pending, &counts.pending_by_group),
        NotificationState::Resolved => (counts.resolved, &counts.resolved_by_group),
    };
    let type_counts: Vec<i32> = std::iter::once(total as i32)
        .chain((1..=4).map(|i| group_of_filter(i).and_then(|g| by_group.get(&g)).copied().unwrap_or(0) as i32))
        .collect();
    st.set_type_counts(ModelRc::new(VecModel::from(type_counts)));

    // The draft of an application and the suggestions its agent made for it travel in one card.
    let packages = if state == NotificationState::Pending { ctx.store.notification_packages().unwrap_or_default() } else { Vec::new() };
    let grouped: Vec<&str> = packages.iter().flat_map(|p| p.suggestions.iter().map(|s| s.id.as_str())).collect();
    let list = ctx.store.list_notifications(state, group_of_filter(st.get_type_filter())).unwrap_or_default();
    let changed = CHANGED.with(|c| c.borrow().clone());
    let cards: Vec<NotifCard> = list
        .iter()
        .filter(|n| !grouped.contains(&n.id.as_str()))
        .map(|n| match packages.iter().find(|p| p.draft.id == n.id) {
            Some(p) => package_card(ctx, p),
            None => card(ctx, n, changed.as_deref() == Some(n.id.as_str())),
        })
        .collect();
    st.set_empty_text(
        match (state, total) {
            (NotificationState::Pending, 0) => {
                lang.pick("Nenhum pedido dos agentes esperando por você.", "No agent requests waiting for you.")
            }
            (NotificationState::Pending, _) => lang.pick("Nenhum pedido pendente deste tipo.", "No pending requests of this type."),
            _ => lang.pick("Nenhuma notificação resolvida deste tipo.", "No resolved notifications of this type."),
        }
        .into(),
    );
    st.set_cards(ModelRc::new(VecModel::from(cards)));
}

// ------------------------------------------------------------------ cards

/// Initials of the agent box: CD (Claude Desktop), CC (Claude Code), CX (Codex), or the
/// first letters of the connection name.
pub(crate) fn agent_initials(kind: Option<ClientKind>, name: Option<&str>) -> String {
    match kind {
        Some(ClientKind::ClaudeDesktop) => "CD".into(),
        Some(ClientKind::ClaudeCode) => "CC".into(),
        Some(ClientKind::Codex) => "CX".into(),
        _ => {
            let s: String = name
                .unwrap_or("")
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .flat_map(char::to_uppercase)
                .collect();
            if s.is_empty() { "AN".into() } else { s }
        }
    }
}

/// Local date and time of an instant.
fn local(ctx: &AppCtx, at: DateTime<Utc>) -> chrono::NaiveDateTime {
    at.with_timezone(&ctx.store.clock().local_offset()).naive_local()
}

/// "Hoje, 14:20" for today and yesterday, otherwise a short date ("25 nov").
fn when_text(ctx: &AppCtx, at: DateTime<Utc>) -> String {
    let t = local(ctx, at);
    let today = ctx.today();
    let lang = ctx.lang();
    match (today - t.date()).num_days() {
        0 | 1 => i18n::relative_datetime(t, today, lang),
        _ => i18n::short_date(t.date(), today, lang),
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

fn kind_label(group_kind: &NotificationPayload, lang: Lang) -> String {
    match group_kind {
        NotificationPayload::IntakeRequest { .. } => lang.pick("Cadastro de vaga", "Job registration"),
        NotificationPayload::ProfileSkillSuggestion { .. }
        | NotificationPayload::ProfileEvidenceSuggestion { .. }
        | NotificationPayload::ProfileAliasSuggestion { .. }
        | NotificationPayload::ProfileBulletsSuggestion { .. }
        | NotificationPayload::ProfileProjectSuggestion { .. } => {
            lang.pick("Proposta para o perfil", "Profile proposal")
        }
        NotificationPayload::DraftCreated { .. } => lang.pick("Currículo", "Resume"),
        _ => lang.pick("Geração de PDF", "PDF generation"),
    }
    .to_uppercase()
}

fn action(code: &str, label: &str, aria: Option<String>, style: i32) -> NotifAction {
    NotifAction {
        code: code.into(),
        label: label.into(),
        aria: aria.unwrap_or_else(|| label.to_string()).into(),
        style,
    }
}

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// "o projeto X" / "a experiência na Y" — what becomes evidence.
fn source_phrase(source: &SourceRef, label: &str, lang: Lang) -> String {
    match (source.kind, lang) {
        (ProfileItemKind::Project, Lang::PtBr) => format!("ao projeto {label}"),
        (ProfileItemKind::Project, Lang::EnUs) => format!("to the project {label}"),
        (_, Lang::PtBr) => format!("à experiência na {label}"),
        (_, Lang::EnUs) => format!("to the experience at {label}"),
    }
}

/// Friendly reason of a background render failure, from its stage code.
pub(crate) fn failure_reason(stage: Option<&str>, lang: Lang) -> &'static str {
    match stage {
        Some("template") => lang.pick("O modelo do currículo não pôde ser montado.", "The resume template could not be built."),
        Some("fonts") => lang.pick("Faltou uma fonte no pacote do app.", "A font is missing from the app package."),
        _ => lang.pick("O PDF não pôde ser desenhado.", "The PDF could not be rendered."),
    }
}

fn duplicate_lines(ctx: &AppCtx, d: &DuplicateMatch, lang: Lang) -> Vec<String> {
    let mut lines = vec![format!("{} · {}", d.title, d.company)];
    let status = status_text(d.status, lang);
    match ctx.store.step_progress(&d.application_id) {
        Ok(p) if p.total > 0 => lines.push(match lang {
            Lang::PtBr => format!("{status} · {} de {} etapas", p.done, p.total),
            Lang::EnUs => format!("{status} · {} of {} steps", p.done, p.total),
        }),
        _ => lines.push(status.to_string()),
    }
    let date = i18n::short_date(ctx.store.clock().local_date(d.created_at), ctx.today(), lang);
    let mut created = format!("{} {date}", lang.pick("Cadastrada em", "Added on"));
    if d.archived {
        created.push_str(lang.pick(" · arquivada", " · archived"));
    }
    lines.push(created);
    lines
}

/// Builds one card (title, explanation, actions or result) from a notification.
fn card(ctx: &AppCtx, n: &Notification, changed: bool) -> NotifCard {
    let lang = ctx.lang();
    let agent = n.client_name.clone().unwrap_or_default();
    let agent_or = |fallback: &str| if agent.is_empty() { fallback.to_string() } else { agent.clone() };
    let pending = n.state == NotificationState::Pending;
    let mut c = NotifCard {
        id: n.id.clone().into(),
        kind_label: kind_label(&n.payload, lang).into(),
        agent: agent.clone().into(),
        initials: agent_initials(n.client_kind, n.client_name.as_deref()).into(),
        when: when_text(ctx, n.created_at).into(),
        pending,
        ..Default::default()
    };
    let mut actions = Vec::new();
    match &n.payload {
        NotificationPayload::IntakeRequest { request, duplicates, proposal, .. } => {
            c.title = format!("{} {} · {}", lang.pick("Cadastrar vaga:", "Register job:"), request.title, request.company).into();
            let shown = shown_duplicate(duplicates, proposal.as_ref().map(|p| &p.action));
            c.text = match shown {
                Some(d) if d.matched_by == DuplicateMatchKind::Url => lang.pick(
                    "Já existe uma candidatura com o mesmo link. Escolha o que fazer com o pedido.",
                    "An application with the same link already exists. Choose what to do with the request.",
                ),
                Some(_) => lang.pick(
                    "Já existe uma candidatura com o mesmo cargo e empresa. Escolha o que fazer com o pedido.",
                    "An application with the same role and company already exists. Choose what to do with the request.",
                ),
                None if pending => lang.pick(
                    "Nenhum registro parecido foi encontrado. O cadastro espera a sua confirmação.",
                    "No similar record was found. The registration waits for your confirmation.",
                ),
                None => lang.pick("Nenhum registro parecido foi encontrado.", "No similar record was found."),
            }
            .into();
            if pending {
                if let Some(d) = shown {
                    c.has_cmp = true;
                    let url = request.url.clone().unwrap_or_else(|| lang.pick("não informado", "not provided").into());
                    let sent = match &request.already_sent {
                        Some(s) => match s.sent_on {
                            Some(d) => i18n::short_date(d, ctx.today(), lang),
                            None => lang.pick("sim, sem data", "yes, no date").into(),
                        },
                        None => lang.pick("não informado", "not provided").into(),
                    };
                    c.req = strings(vec![
                        format!("{} · {}", request.title, request.company),
                        format!("Link: {url}"),
                        format!("{} {sent}", lang.pick("Envio anterior:", "Previous submission:")),
                    ]);
                    let mut m = duplicate_lines(ctx, d, lang);
                    if duplicates.len() > 1 {
                        m.push(match lang {
                            Lang::PtBr => format!("+ {} outros registros parecidos", duplicates.len() - 1),
                            Lang::EnUs => format!("+ {} other similar records", duplicates.len() - 1),
                        });
                    }
                    c.similar = strings(m);
                    actions.push(action("use", lang.pick("Usar o registro existente", "Use the existing record"), None, 0));
                    actions.push(action("create", lang.pick("Criar outra vaga", "Create another job"), None, 1));
                } else {
                    actions.push(action("create", lang.pick("Criar a vaga", "Create the job"), None, 0));
                }
                actions.push(action("cancel", lang.pick("Cancelar pedido", "Cancel request"), None, 2));
                if let Some(p) = proposal {
                    let who = agent_or(lang.pick("agente", "agent"));
                    c.proposal = match (&p.action, lang) {
                        (ProposedAction::UseExisting { .. }, Lang::PtBr) => format!("O {who} propõe usar o registro existente."),
                        (ProposedAction::UseExisting { .. }, Lang::EnUs) => format!("{who} proposes using the existing record."),
                        (ProposedAction::CreateDistinct, Lang::PtBr) => format!("O {who} propõe criar outra vaga."),
                        (ProposedAction::CreateDistinct, Lang::EnUs) => format!("{who} proposes creating another job."),
                        (ProposedAction::Cancel, Lang::PtBr) => format!("O {who} propõe cancelar o pedido."),
                        (ProposedAction::Cancel, Lang::EnUs) => format!("{who} proposes cancelling the request."),
                    }
                    .into();
                }
                if changed {
                    c.note = lang
                        .pick(
                            "Os registros parecidos mudaram desde que o pedido chegou. Confira e escolha de novo.",
                            "The similar records changed since the request arrived. Check them and choose again.",
                        )
                        .into();
                }
            }
            c.outcome = match n.result {
                Some(ResolutionResult::UsedExisting) => lang.pick("Você usou o registro existente.", "You used the existing record."),
                Some(ResolutionResult::CreatedDistinct) if duplicates.is_empty() => {
                    lang.pick("Você confirmou o cadastro.", "You confirmed the registration.")
                }
                Some(ResolutionResult::CreatedDistinct) => lang.pick(
                    "Você criou outra vaga com os dados do pedido.",
                    "You created another job with the request's data.",
                ),
                Some(ResolutionResult::AutoCancelled) => lang.pick(
                    "Pedido cancelado porque a permissão Editar candidaturas foi retirada.",
                    "Request cancelled because the Edit applications permission was removed.",
                ),
                _ => lang.pick(
                    "Pedido cancelado. O agente recebe o estado Cancelada.",
                    "Request cancelled. The agent receives the Cancelled state.",
                ),
            }
            .into();
        }
        NotificationPayload::ProfileSkillSuggestion { skill_name, evidence_labels, .. } => {
            c.title = format!("{} {skill_name}", lang.pick("Nova competência:", "New skill:")).into();
            let labels: Vec<&str> = evidence_labels.iter().map(String::as_str).filter(|l| !l.is_empty()).collect();
            let confirm = lang.pick("Só entra no perfil se você confirmar.", "It only enters the profile if you confirm.");
            c.text = if labels.is_empty() {
                confirm.to_string()
            } else {
                format!("{} {}. {confirm}", lang.pick("Demonstrada em:", "Shown in:"), labels.join(", "))
            }
            .into();
            push_confirm_refuse(&mut actions, lang, &format!("{} {skill_name}", lang.pick("a competência", "the skill")));
            c.outcome = match n.result {
                Some(ResolutionResult::Confirmed) => match (labels.is_empty(), lang) {
                    (true, Lang::PtBr) => format!("Confirmada: {skill_name} entrou no perfil."),
                    (true, Lang::EnUs) => format!("Confirmed: {skill_name} was added to the profile."),
                    (false, Lang::PtBr) => format!("Confirmada: {skill_name} entrou no perfil, ligada à {}.", labels.join(", ")),
                    (false, Lang::EnUs) => format!("Confirmed: {skill_name} was added to the profile, linked to {}.", labels.join(", ")),
                },
                _ => lang.pick("Recusada. O perfil não mudou.", "Refused. The profile did not change.").into(),
            }
            .into();
        }
        NotificationPayload::ProfileEvidenceSuggestion { skill_name, source, source_label, .. } => {
            c.title = format!("{} {skill_name}", lang.pick("Nova evidência:", "New evidence:")).into();
            c.text = format!(
                "{} {}. {}",
                lang.pick("Ligar a competência", "Link the skill"),
                source_phrase(source, source_label, lang),
                lang.pick("Só entra no perfil se você confirmar.", "It only enters the profile if you confirm.")
            )
            .into();
            push_confirm_refuse(&mut actions, lang, &format!("{} {skill_name}", lang.pick("a evidência de", "the evidence for")));
            c.outcome = match (n.result, lang) {
                (Some(ResolutionResult::Confirmed), Lang::PtBr) => format!("Confirmada: {source_label} passou a ser evidência de {skill_name}."),
                (Some(ResolutionResult::Confirmed), Lang::EnUs) => format!("Confirmed: {source_label} is now evidence of {skill_name}."),
                _ => lang.pick("Recusada. O perfil não mudou.", "Refused. The profile did not change.").into(),
            }
            .into();
        }
        NotificationPayload::ProfileAliasSuggestion { items, .. } => {
            c.title = match (items.as_slice(), lang) {
                ([one], Lang::PtBr) => format!("Outros nomes para {}", one.skill_name),
                ([one], Lang::EnUs) => format!("Other names for {}", one.skill_name),
                (all, Lang::PtBr) => format!("Outros nomes para {} competências", all.len()),
                (all, Lang::EnUs) => format!("Other names for {} skills", all.len()),
            }
            .into();
            let list: Vec<String> = items.iter().map(|i| format!("{}: {}", i.skill_name, i.aliases.join(", "))).collect();
            c.text = format!(
                "{}\n{}",
                list.join("\n"),
                lang.pick("Só entram no perfil se você confirmar.", "They only enter the profile if you confirm.")
            )
            .into();
            push_confirm_refuse(&mut actions, lang, lang.pick("os outros nomes", "the other names"));
            c.outcome = match n.result {
                Some(ResolutionResult::Confirmed) => lang.pick("Confirmada: os outros nomes entraram no perfil.", "Confirmed: the other names were added to the profile."),
                _ => lang.pick("Recusada. O perfil não mudou.", "Refused. The profile did not change."),
            }
            .into();
        }
        NotificationPayload::ProfileBulletsSuggestion { experience_label, bullets, skill_labels, .. } => {
            c.title = format!("{} {experience_label}", lang.pick("Novos itens para", "New bullets for")).into();
            let list: Vec<String> = bullets
                .iter()
                .map(|b| match apply_nook_core::markdown::activity_line(b) {
                    (true, words) => format!("• {words}"),
                    (false, words) => words,
                })
                .collect();
            let skills = if skill_labels.is_empty() {
                String::new()
            } else {
                format!("\n{} {}", lang.pick("Competências ligadas:", "Skills linked:"), skill_labels.join(", "))
            };
            c.text = format!(
                "{}{skills}\n{}",
                list.join("\n"),
                lang.pick(
                    "Só entram no perfil se você confirmar. Currículos aprovados que usam essa experiência voltam para revisão.",
                    "They only enter the profile if you confirm. Approved resumes that use this experience go back to review."
                )
            )
            .into();
            push_confirm_refuse(&mut actions, lang, lang.pick("os itens da experiência", "the experience bullets"));
            c.outcome = match n.result {
                Some(ResolutionResult::Confirmed) => lang.pick("Confirmada: os itens entraram na experiência.", "Confirmed: the bullets were added to the experience."),
                _ => lang.pick("Recusada. O perfil não mudou.", "Refused. The profile did not change."),
            }
            .into();
        }
        NotificationPayload::ProfileProjectSuggestion { name, context, period, description, skill_labels, .. } => {
            c.title = format!("{} {name}", lang.pick("Novo projeto:", "New project:")).into();
            let mut parts: Vec<String> = Vec::new();
            if let Some(v) = context.as_deref().or(period.as_deref()) {
                parts.push(v.to_owned());
            }
            if let Some(d) = description {
                parts.push(d.clone());
            }
            if !skill_labels.is_empty() {
                parts.push(format!("{} {}", lang.pick("Competências ligadas:", "Skills linked:"), skill_labels.join(", ")));
            }
            parts.push(lang.pick("Só entra no perfil se você confirmar.", "It only enters the profile if you confirm.").to_string());
            c.text = parts.join("\n").into();
            push_confirm_refuse(&mut actions, lang, &format!("{} {name}", lang.pick("o projeto", "the project")));
            c.outcome = match n.result {
                Some(ResolutionResult::Confirmed) => lang.pick("Confirmado: o projeto entrou no perfil.", "Confirmed: the project was added to the profile."),
                _ => lang.pick("Recusado. O perfil não mudou.", "Refused. The profile did not change."),
            }
            .into();
        }
        NotificationPayload::DraftCreated { title, company, number, items_used, gaps, .. } => {
            c.title = format!("{} {title} · {company}", lang.pick("Rascunho para revisar:", "Draft to review:")).into();
            c.text = match lang {
                Lang::PtBr => format!(
                    "O agente montou a versão {number} com {items_used} {} do perfil e apontou {gaps} {}. O PDF só pode ser gerado depois que você aprovar.",
                    i18n::plural(*items_used as i64, "item", "itens"),
                    i18n::plural(*gaps as i64, "lacuna", "lacunas")
                ),
                Lang::EnUs => format!(
                    "The agent assembled version {number} with {items_used} profile {} and pointed out {gaps} {}. The PDF can only be generated after you approve it.",
                    i18n::plural(*items_used as i64, "item", "items"),
                    i18n::plural(*gaps as i64, "gap", "gaps")
                ),
            }
            .into();
            actions.push(action("review", lang.pick("Revisar o rascunho", "Review the draft"), None, 0));
            actions.push(action("discard", lang.pick("Descartar rascunho", "Discard draft"), None, 1));
            c.outcome = match n.result {
                Some(ResolutionResult::DraftApproved) => lang.pick("Rascunho aprovado na revisão.", "Draft approved in the review.").to_string(),
                Some(ResolutionResult::Seen) => lang.pick("Vista.", "Seen.").to_string(),
                _ if *number <= 1 => lang
                    .pick("Rascunho descartado. A candidatura continua sem currículo.", "Draft discarded. The application still has no resume.")
                    .to_string(),
                _ => match lang {
                    Lang::PtBr => format!("Rascunho descartado. A versão {} continua como estava.", number - 1),
                    Lang::EnUs => format!("Draft discarded. Version {} stays as it was.", number - 1),
                },
            }
            .into();
        }
        NotificationPayload::PdfReady { title, company, revision_number, verdict, .. } => {
            c.title = format!("{} {title} · {company}", lang.pick("PDF pronto:", "PDF ready:")).into();
            let v = match verdict {
                Verdict::Legible => lang.pick("Legibilidade verificada.", "Legibility verified."),
                Verdict::Inconclusive => lang.pick("A análise ficou inconclusiva.", "The analysis was inconclusive."),
                Verdict::Failed => lang.pick("A legibilidade foi reprovada.", "Legibility failed."),
            };
            c.text = match lang {
                Lang::PtBr => format!("A geração da versão {revision_number} terminou em segundo plano. {v} Para baixar, o app recria o PDF e confere de novo antes de salvar."),
                Lang::EnUs => format!("Generating version {revision_number} finished in the background. {v} To download, the app recreates the PDF and checks it again before saving."),
            }
            .into();
            actions.push(action("analysis", lang.pick("Ver análise e baixar", "See analysis and download"), None, 0));
            actions.push(action("seen", lang.pick("Marcar como vista", "Mark as seen"), None, 1));
            c.outcome = lang.pick("Vista. A análise continua na candidatura.", "Seen. The analysis stays in the application.").into();
        }
        NotificationPayload::PdfFailed { title, company, revision_number, stage, revision_id, .. } => {
            c.title = format!("{} {title} · {company}", lang.pick("Falha ao gerar o PDF:", "PDF generation failed:")).into();
            c.text = match lang {
                Lang::PtBr => format!(
                    "{} Nenhum arquivo foi criado e a versão {revision_number} continua aprovada.",
                    failure_reason(stage.as_deref(), lang)
                ),
                Lang::EnUs => format!(
                    "{} No file was created and version {revision_number} stays approved.",
                    failure_reason(stage.as_deref(), lang)
                ),
            }
            .into();
            if revision_id.is_some() {
                actions.push(action("retry", lang.pick("Tentar gerar de novo", "Try generating again"), None, 0));
            }
            actions.push(action("seen", lang.pick("Marcar como vista", "Mark as seen"), None, 1));
            c.outcome = match (n.result, lang) {
                (Some(ResolutionResult::RetryQueued), _) => {
                    lang.pick("Novo pedido enviado para a fila de gerações.", "New request sent to the generation queue.").into()
                }
                (_, Lang::PtBr) => format!("Vista. A versão {revision_number} continua aprovada."),
                (_, Lang::EnUs) => format!("Seen. Version {revision_number} stays approved."),
            }
            .into();
        }
        NotificationPayload::PdfCancelled { title, company, reason, .. } => {
            c.title = format!("{} {title} · {company}", lang.pick("Geração cancelada:", "Generation cancelled:")).into();
            let who = agent_or(lang.pick("agente", "agent"));
            c.text = match (reason, lang) {
                (CancelReason::PermissionRevoked, Lang::PtBr) => {
                    format!("A permissão Gerar PDF do {who} foi retirada antes de a geração terminar.")
                }
                (CancelReason::PermissionRevoked, Lang::EnUs) => {
                    format!("The Generate PDF permission of {who} was removed before the generation finished.")
                }
                (CancelReason::ByPerson, _) => lang.pick("Você cancelou a geração na fila.", "You cancelled the generation in the queue.").into(),
                (CancelReason::ServiceDisabled, _) => lang
                    .pick("O serviço MCP foi desativado antes de a geração terminar.", "The MCP service was disabled before the generation finished.")
                    .into(),
                (CancelReason::ApplicationDeleted, _) => {
                    lang.pick("A candidatura foi excluída antes de a geração terminar.", "The application was deleted before the generation finished.").into()
                }
            }
            .into();
            c.outcome = lang.pick("Geração cancelada. A versão continua aprovada.", "Generation cancelled. The version stays approved.").into();
        }
    }
    if !pending {
        c.open_label = link_label(n.link.as_ref(), lang).into();
    }
    c.actions = ModelRc::new(VecModel::from(actions));
    c
}

/// The card of a pending draft with the suggestions of its application (05-notificacoes.md,
/// "Pacote da candidatura"). The draft's actions stay on the card; each suggestion has its own.
fn package_card(ctx: &AppCtx, p: &NotificationPackage) -> NotifCard {
    let lang = ctx.lang();
    let mut c = card(ctx, &p.draft, false);
    c.kind_label = lang.pick("Pacote da candidatura", "Application package").to_uppercase().into();
    let n = p.suggestions.len() as i64;
    c.text = match lang {
        Lang::PtBr => format!(
            "{} O agente também enviou {n} {} para o perfil, abaixo. Cada uma só entra no perfil se você confirmar.",
            c.text,
            i18n::plural(n, "sugestão", "sugestões")
        ),
        Lang::EnUs => format!(
            "{} The agent also sent {n} {} for the profile, below. Each one only enters the profile if you confirm.",
            c.text,
            i18n::plural(n, "suggestion", "suggestions")
        ),
    }
    .into();
    let rows: Vec<NotifRow> = p
        .suggestions
        .iter()
        .map(|s| {
            let sc = card(ctx, s, false);
            NotifRow { id: s.id.clone().into(), title: sc.title, text: sc.text, actions: sc.actions }
        })
        .collect();
    c.rows = ModelRc::new(VecModel::from(rows));
    let mut actions: Vec<NotifAction> = c.actions.iter().collect();
    actions.push(action("confirm_all", lang.pick("Confirmar todas as sugestões", "Confirm all suggestions"), None, 1));
    actions.push(action("refuse_all", lang.pick("Recusar todas as sugestões", "Refuse all suggestions"), None, 2));
    c.actions = ModelRc::new(VecModel::from(actions));
    c
}

/// The similar record shown in the comparison: the one the agent proposed, else the first.
fn shown_duplicate<'a>(duplicates: &'a [DuplicateMatch], proposal: Option<&ProposedAction>) -> Option<&'a DuplicateMatch> {
    let proposed = match proposal {
        Some(ProposedAction::UseExisting { application_id }) => duplicates.iter().find(|d| &d.application_id == application_id),
        _ => None,
    };
    proposed.or(duplicates.first())
}

fn push_confirm_refuse(actions: &mut Vec<NotifAction>, lang: Lang, what: &str) {
    let confirm = lang.pick("Confirmar", "Confirm");
    let refuse = lang.pick("Recusar", "Refuse");
    actions.push(action("confirm", confirm, Some(format!("{confirm} {what}")), 0));
    actions.push(action("refuse", refuse, Some(format!("{refuse} {what}")), 1));
}

/// Label of the link of a resolved card.
pub(crate) fn link_label(link: Option<&LinkTarget>, lang: Lang) -> &'static str {
    match link {
        Some(LinkTarget::Application { .. }) => lang.pick("Abrir a candidatura", "Open the application"),
        Some(LinkTarget::Applications) => lang.pick("Ver em Candidaturas", "See in Applications"),
        Some(LinkTarget::Profile) => lang.pick("Ver no perfil", "See in the profile"),
        Some(LinkTarget::Queue) => lang.pick("Ver a fila", "See the queue"),
        Some(LinkTarget::Analysis { .. }) => lang.pick("Ver análise", "See analysis"),
        Some(LinkTarget::Review { .. }) => lang.pick("Abrir a revisão", "Open the review"),
        None => "",
    }
}

// ------------------------------------------------------------------ actions

fn params(application_id: &str, revision_id: &str, generation_id: &str) -> NavParams {
    NavParams {
        application_id: application_id.into(),
        revision_id: revision_id.into(),
        generation_id: generation_id.into(),
        ..Default::default()
    }
}

fn navigate(app: &AppWindow, page: Page, p: NavParams) {
    app.global::<Nav>().invoke_navigate(page, p);
}

/// Runs the action `code` of the notification `id`.
fn act(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str, code: &str) {
    let store = &ctx.store;
    let Ok(n) = store.get_notification(id) else {
        crate::app::refresh_current(app, ctx);
        return;
    };
    let result: Result<(), CoreError> = match (code, &n.payload) {
        ("review", NotificationPayload::DraftCreated { application_id, revision_id, .. }) => {
            navigate(app, Page::Review, params(application_id, revision_id, ""));
            return;
        }
        ("analysis", NotificationPayload::PdfReady { application_id, generation_id, .. }) => {
            navigate(app, Page::Analysis, params(application_id.as_deref().unwrap_or(""), "", generation_id));
            return;
        }
        ("use" | "create" | "cancel", NotificationPayload::IntakeRequest { duplicates, proposal, .. }) => {
            let decision = match code {
                "use" => match shown_duplicate(duplicates, proposal.as_ref().map(|p| &p.action)) {
                    Some(d) => IntakeDecision::UseExisting { application_id: d.application_id.clone() },
                    None => return,
                },
                "create" => IntakeDecision::CreateDistinct,
                _ => IntakeDecision::Cancel,
            };
            let presented: Vec<String> = duplicates.iter().map(|d| d.application_id.clone()).collect();
            match store.resolve_intake_notification(id, decision, &presented) {
                Ok(IntakeResolveOutcome::DataChanged { .. }) => {
                    CHANGED.with(|c| *c.borrow_mut() = Some(id.to_string()));
                    Ok(())
                }
                Ok(IntakeResolveOutcome::Done { .. }) => {
                    CHANGED.with(|c| *c.borrow_mut() = None);
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }
        ("confirm_all" | "refuse_all", NotificationPayload::DraftCreated { .. }) => {
            // Every suggestion in the package of this draft; the first failure is shown.
            let suggestions = store
                .notification_packages()
                .map(|all| all.into_iter().find(|p| p.draft.id == id).map(|p| p.suggestions).unwrap_or_default());
            suggestions.and_then(|list| {
                let mut first_error = None;
                for s in &list {
                    let r = if code == "confirm_all" { store.confirm_suggestion(&s.id) } else { store.refuse_suggestion(&s.id) };
                    if let Err(e) = r {
                        first_error.get_or_insert(e);
                    }
                }
                first_error.map_or(Ok(()), Err)
            })
        }
        ("confirm", _) => store.confirm_suggestion(id).map(drop),
        ("refuse", _) => store.refuse_suggestion(id).map(drop),
        ("seen", _) => store.mark_notification_seen(id).map(drop),
        ("discard", _) => store.discard_draft_from_notification(id).map(drop),
        ("retry", _) => store.retry_generation_from_notification(id).map(drop),
        _ => Ok(()),
    };
    let st = app.global::<NotificationsState>();
    st.set_error_text(result.err().map(|e| error_text(&e, ctx.lang())).unwrap_or_default().into());
    crate::app::refresh_current(app, ctx);
}

/// Friendly message for a failed action (never the raw error).
pub(crate) fn error_text(e: &CoreError, lang: Lang) -> String {
    match e.code() {
        Some(Code::NotificationResolved | Code::IntakeNotPending) => lang
            .pick("Este pedido já foi resolvido. A lista foi atualizada.", "This request was already resolved. The list was updated.")
            .into(),
        Some(Code::DraftNotDiscardable) => lang
            .pick(
                "O rascunho não pode mais ser descartado porque já foi aprovado ou gerado.",
                "The draft can no longer be discarded because it was approved or generated.",
            )
            .into(),
        Some(Code::RevisionNotApproved | Code::RevisionNotCurrent) => lang
            .pick(
                "A versão não está mais aprovada ou deixou de ser a atual. Aprove a versão atual para gerar o PDF.",
                "The version is no longer approved or current. Approve the current version to generate the PDF.",
            )
            .into(),
        Some(Code::SkillNameTaken) => lang
            .pick("Já existe uma competência com esse nome ou apelido no perfil.", "A skill with this name or alias already exists in the profile.")
            .into(),
        _ => match e {
            CoreError::NotFound { .. } => lang
                .pick("O registro ligado a este pedido não existe mais.", "The record linked to this request no longer exists.")
                .into(),
            _ => lang.pick("Não foi possível concluir a ação. Tente de novo.", "The action could not be completed. Try again.").into(),
        },
    }
}

/// Follows the link of a resolved card.
fn open_link(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str) {
    let Ok(n) = ctx.store.get_notification(id) else { return };
    let app_id = n.application_id.clone().unwrap_or_default();
    match n.link {
        Some(LinkTarget::Application { application_id }) => {
            app.global::<Nav>().invoke_open_application(application_id.into(), false)
        }
        Some(LinkTarget::Applications) => navigate(app, Page::Applications, NavParams::default()),
        Some(LinkTarget::Profile) => navigate(app, Page::Profile, NavParams::default()),
        Some(LinkTarget::Queue) => navigate(app, Page::Agent, NavParams::default()),
        Some(LinkTarget::Analysis { generation_id }) => navigate(app, Page::Analysis, params(&app_id, "", &generation_id)),
        Some(LinkTarget::Review { revision_id }) => navigate(app, Page::Review, params(&app_id, &revision_id, "")),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_by_client() {
        assert_eq!(agent_initials(Some(ClientKind::ClaudeDesktop), None), "CD");
        assert_eq!(agent_initials(Some(ClientKind::ClaudeCode), None), "CC");
        assert_eq!(agent_initials(Some(ClientKind::Codex), None), "CX");
        assert_eq!(agent_initials(Some(ClientKind::Other), Some("meu agente local")), "MA");
        assert_eq!(agent_initials(None, None), "AN");
    }

    #[test]
    fn link_labels() {
        assert_eq!(link_label(Some(&LinkTarget::Profile), Lang::PtBr), "Ver no perfil");
        assert_eq!(link_label(Some(&LinkTarget::Applications), Lang::EnUs), "See in Applications");
        assert_eq!(link_label(None, Lang::PtBr), "");
    }

    #[test]
    fn failure_reasons() {
        assert_eq!(failure_reason(Some("fonts"), Lang::PtBr), "Faltou uma fonte no pacote do app.");
        assert_eq!(failure_reason(None, Lang::EnUs), "The PDF could not be rendered.");
    }
}
