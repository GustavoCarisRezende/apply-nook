//! Configurações (15-configuracoes.md): tab Geral (language and theme, applied immediately
//! and persisted by `core::settings`) and tab Backup e restauração
//! (16-backup-e-restauracao.md).
//!
//! Backups and restores run on worker threads with a clone of the `Arc<Store>`; results
//! come back with `upgrade_in_event_loop`. The restore swaps the database file *inside*
//! the shared `Store` (core reopens its own connection under the store lock), so every
//! screen keeps using `ctx.store` unchanged afterwards.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use apply_nook_core::backup::{default_backup_file_name, BackupInspection, RestoreOptions};
use apply_nook_core::db::LATEST_SCHEMA_VERSION;
use apply_nook_core::{Code, CoreError, Store};
use chrono::{DateTime, NaiveDate, Utc};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::{AppWindow, BackupCheck, CheckKind, NavParams, ProgressStep, SettingsState, StepState};

/// Free-form setting holding the folder chosen in "Salvar em".
const BACKUP_DIR_KEY: &str = "backup_dir";

/// Backup chosen for restoring and its inspection (UI thread only).
struct Chosen {
    path: PathBuf,
    inspection: BackupInspection,
}

thread_local! {
    static CHOSEN: RefCell<Option<Chosen>> = const { RefCell::new(None) };
}

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<SettingsState>();
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_set_lang(move |i| {
            if let Some(app) = weak.upgrade() {
                crate::app::set_language(&app, &ctx, Lang::from_index(i));
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        {
            let (ctx, weak) = (ctx.clone(), app.as_weak());
            st.on_set_menu_shortcut(move |on| {
                if let Err(e) = ctx.store.set_menu_shortcut(on) {
                    eprintln!("settings: could not save the menu entry choice: {e}");
                }
                if let Some(app) = weak.upgrade() {
                    app.global::<SettingsState>().set_menu_shortcut(on);
                }
                // Screenshots and throw-away databases never touch the person's menu.
                if ctx.store.path() == Some(apply_nook_core::db::default_db_path().as_path()) {
                    crate::menu_entry::sync(on);
                }
            });
        }
        st.on_set_theme(move |i| {
            if let Some(app) = weak.upgrade() {
                crate::app::set_dark(&app, &ctx, i == 0);
            }
        });
    }
    let on = |f: fn(&AppWindow, &Rc<AppCtx>)| {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                f(&app, &ctx);
            }
        }
    };
    st.on_choose_folder(on(choose_folder));
    st.on_make_backup(on(make_backup));
    st.on_choose_file(on(|app, ctx| {
        choose_file(app, ctx);
    }));
    st.on_ask_restore(on(ask_restore));
    st.on_confirm_restore(on(confirm_restore));
    st.on_restored(on(after_restore));
    st.on_confirm_reset(on(confirm_reset));
}

pub fn enter(app: &AppWindow, ctx: &Rc<AppCtx>, params: &NavParams) {
    let st = app.global::<SettingsState>();
    st.set_tab(params.tab.clamp(0, 1));
    // Results of an earlier visit are not shown again; work in progress is.
    if st.get_bk_state() != 1 {
        st.set_bk_state(0);
    }
    if st.get_rs_state() != 2 {
        st.set_rs_state(0);
        CHOSEN.with(|c| c.borrow_mut().take());
    }
    st.set_confirm_open(false);
    refresh(app, ctx);
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<SettingsState>();
    st.set_app_version(env!("CARGO_PKG_VERSION").into());
    if crate::service_ctl::appimage().is_some() {
        st.set_from_appimage(true);
    }
    st.set_menu_shortcut(ctx.store.settings().map(|s| s.menu_shortcut).unwrap_or(true));
    let lang = ctx.lang();
    {
        let prefs = ctx.prefs.borrow();
        st.set_lang_index(prefs.lang.index());
        st.set_theme_index(if prefs.dark { 0 } else { 1 });
    }
    let last = ctx.store.settings().ok().and_then(|s| s.last_backup).map(|b| b.at);
    st.set_last_backup(last_backup_text(last, ctx.store.as_ref(), lang).into());
    st.set_folder(backup_dir(ctx).display().to_string().into());
    st.set_file_name(default_backup_file_name(ctx.store.clock().now()).into());
}

// ------------------------------------------------------------------ formatting

/// "18 nov 2025" / "Nov 18, 2025" (always with the year).
fn full_date(d: NaiveDate, lang: Lang) -> String {
    i18n::short_date(d, NaiveDate::MIN, lang)
}

/// "2,4 MB" / "2.4 MB".
fn size_text(bytes: u64, lang: Lang) -> String {
    let (value, unit) = match bytes {
        b if b < 1024 => return format!("{b} B"),
        b if b < 1024 * 1024 => (b as f64 / 1024.0, "KB"),
        b => (b as f64 / (1024.0 * 1024.0), "MB"),
    };
    let s = format!("{value:.1} {unit}");
    match lang {
        Lang::PtBr => s.replace('.', ","),
        Lang::EnUs => s,
    }
}

/// "hoje, 15:20" / "ontem, 09:10" / "18 nov 2025" / "nenhuma ainda".
fn last_backup_text(at: Option<DateTime<Utc>>, store: &Store, lang: Lang) -> String {
    let Some(at) = at else { return lang.pick("nenhuma ainda", "none yet").into() };
    let clock = store.clock();
    let local = at.with_timezone(&clock.local_offset()).naive_local();
    let today = clock.today();
    match (today - local.date()).num_days() {
        0 | 1 => {
            let s = i18n::relative_datetime(local, today, lang);
            match lang {
                Lang::PtBr => s.to_lowercase(),
                Lang::EnUs => s,
            }
        }
        _ => full_date(local.date(), lang),
    }
}

fn plural_apps(n: usize, lang: Lang) -> String {
    match lang {
        Lang::PtBr => format!("{n} {}", i18n::plural(n as i64, "candidatura", "candidaturas")),
        Lang::EnUs => format!("{n} {}", i18n::plural(n as i64, "application", "applications")),
    }
}

/// Friendly reason of a backup/restore failure (never the raw error).
fn failure_reason(e: &CoreError, lang: Lang) -> String {
    match e.code() {
        Some(Code::BackupInvalid) => lang.pick(
            "o arquivo não é uma cópia válida do Apply Nook.",
            "the file is not a valid Apply Nook backup.",
        ),
        Some(Code::BackupChecksumMismatch) => lang.pick(
            "o arquivo está danificado: o conteúdo não confere com a verificação gravada nele.",
            "the file is damaged: its content does not match the checksum stored in it.",
        ),
        Some(Code::BackupTooNew) => lang.pick(
            "a cópia foi feita por uma versão mais nova do Apply Nook. Atualize o app para restaurá-la.",
            "the backup was made by a newer version of Apply Nook. Update the app to restore it.",
        ),
        Some(Code::BackupBrokenReferences) => lang.pick(
            "a cópia tem vínculos quebrados entre candidaturas, versões e relatórios.",
            "the backup has broken links between applications, versions and reports.",
        ),
        Some(Code::RestoreSwapFailed) => lang.pick(
            "não foi possível trocar a base de dados. Feche outros programas que usem os dados e tente de novo.",
            "the database could not be swapped. Close other programs using the data and try again.",
        ),
        _ => match e {
            CoreError::Validation { field: Some("store"), .. } => lang.pick(
                "o app está usando dados temporários (modo de demonstração), que não podem ser substituídos.",
                "the app is using temporary data (demo mode), which cannot be replaced.",
            ),
            CoreError::Io(_) => lang.pick(
                "não foi possível ler ou gravar os arquivos. Confira o espaço em disco e as permissões da pasta.",
                "files could not be read or written. Check the disk space and the folder permissions.",
            ),
            CoreError::Json(_) | CoreError::Corrupt(_) => lang.pick(
                "o arquivo não é uma cópia válida do Apply Nook.",
                "the file is not a valid Apply Nook backup.",
            ),
            _ => lang.pick("ocorreu um erro inesperado. Tente de novo.", "an unexpected error occurred. Try again."),
        },
    }
    .to_string()
}

/// Capitalized reason, for sentences that start with it.
fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ make a copy

/// "Salvar em": the folder chosen before, else the folder of the last backup, else
/// ~/Documents (or the home folder).
fn backup_dir(ctx: &AppCtx) -> PathBuf {
    if let Some(dir) = ctx.store.get_setting(BACKUP_DIR_KEY).ok().flatten().filter(|d| !d.is_empty()) {
        return dir.into();
    }
    if let Some(parent) = ctx.store.settings().ok().and_then(|s| s.last_backup).and_then(|b| b.path.parent().map(Path::to_owned)) {
        return parent;
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    match home {
        Some(h) if h.join("Documents").is_dir() => h.join("Documents"),
        Some(h) => h,
        None => PathBuf::from("."),
    }
}

fn choose_folder(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let title = ctx.lang().pick("Salvar a cópia em", "Save the backup in");
    if let Some(dir) = rfd::FileDialog::new().set_title(title).set_directory(backup_dir(ctx)).pick_folder() {
        let _ = ctx.store.set_setting(BACKUP_DIR_KEY, &dir.display().to_string());
        refresh(app, ctx);
    }
}

fn make_backup(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<SettingsState>();
    if st.get_bk_state() == 1 {
        return;
    }
    st.set_bk_state(1);
    let store = ctx.store.clone();
    let lang = ctx.lang();
    let path = backup_dir(ctx).join(default_backup_file_name(store.clock().now()));
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let (state, text, last) = match store.export_backup(&path) {
            Ok(s) => {
                let c = &s.counts;
                let what = match lang {
                    Lang::PtBr => format!("perfil, {} e {} {}", plural_apps(c.applications, lang), c.resume_versions,
                        i18n::plural(c.resume_versions as i64, "versão de currículo", "versões de currículo")),
                    Lang::EnUs => format!("profile, {} and {} {}", plural_apps(c.applications, lang), c.resume_versions,
                        i18n::plural(c.resume_versions as i64, "resume version", "resume versions")),
                };
                let text = format!("{} · {} · {what}.", s.path.display(), size_text(s.size_bytes, lang));
                (2, text, Some(last_backup_text(Some(s.created_at), &store, lang)))
            }
            Err(e) => (3, capitalize(&failure_reason(&e, lang)), None),
        };
        let _ = weak.upgrade_in_event_loop(move |app| {
            let st = app.global::<SettingsState>();
            st.set_bk_state(state);
            st.set_bk_result(text.into());
            if let Some(last) = last {
                st.set_last_backup(last.into());
            }
        });
    });
}

// ------------------------------------------------------------------ restore

/// Native picker + inspection; false when the person cancelled.
pub(crate) fn choose_file(app: &AppWindow, ctx: &Rc<AppCtx>) -> bool {
    let lang = ctx.lang();
    let picked = rfd::FileDialog::new()
        .set_title(lang.pick("Escolher arquivo de cópia", "Choose a backup file"))
        .set_directory(backup_dir(ctx))
        .add_filter("Apply Nook", &[apply_nook_core::backup::BACKUP_EXTENSION, "json"])
        .pick_file();
    if let Some(path) = &picked {
        load_file(app, ctx, path);
    }
    picked.is_some()
}

/// Inspects the chosen file and shows its summary, checks and impact (or why it can't
/// be restored).
fn load_file(app: &AppWindow, ctx: &Rc<AppCtx>, path: &Path) {
    let st = app.global::<SettingsState>();
    let lang = ctx.lang();
    st.set_rs_file_name(path.file_name().unwrap_or_default().to_string_lossy().to_string().into());
    match ctx.store.inspect_backup(path) {
        Ok(insp) => {
            show_inspection(&st, ctx, &insp);
            CHOSEN.with(|c| *c.borrow_mut() = Some(Chosen { path: path.to_owned(), inspection: insp }));
            st.set_rs_state(1);
        }
        Err(e) => {
            CHOSEN.with(|c| c.borrow_mut().take());
            st.set_rs_checks(checks(failed_check(&e), false, lang));
            st.set_rs_invalid(format!("{} {}", lang.pick("Motivo:", "Reason:"), failure_reason(&e, lang)).into());
            st.set_rs_state(5);
        }
    }
}

/// Index of the check that failed: 0 integrity, 1 version, 2 references.
fn failed_check(e: &CoreError) -> usize {
    match e.code() {
        Some(Code::BackupTooNew) => 1,
        Some(Code::BackupBrokenReferences) => 2,
        _ => 0,
    }
}

/// The three verifications; with `failed < 3` the ones before pass, that one fails and
/// the later ones are not shown (they were not run).
fn checks(failed: usize, will_upgrade: bool, lang: Lang) -> ModelRc<BackupCheck> {
    let texts = [
        lang.pick("Arquivo íntegro", "File intact"),
        if will_upgrade {
            lang.pick("Versão compatível com este app (será atualizada)", "Version compatible with this app (will be upgraded)")
        } else {
            lang.pick("Versão compatível com este app", "Version compatible with this app")
        },
        lang.pick("Vínculos entre candidaturas, versões e relatórios conferidos", "Links between applications, versions and reports checked"),
    ];
    let fail_texts = [
        lang.pick("Arquivo danificado ou de outro formato", "File damaged or in another format"),
        lang.pick("Versão mais nova que este app", "Version newer than this app"),
        lang.pick("Vínculos entre candidaturas, versões e relatórios quebrados", "Broken links between applications, versions and reports"),
    ];
    let items: Vec<BackupCheck> = (0..3)
        .take_while(|i| *i <= failed)
        .map(|i| {
            if i == failed {
                BackupCheck { kind: CheckKind::Fail, text: fail_texts[i].into() }
            } else {
                BackupCheck { kind: CheckKind::Ok, text: texts[i].into() }
            }
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn show_inspection(st: &SettingsState<'_>, ctx: &AppCtx, insp: &BackupInspection) {
    let lang = ctx.lang();
    let clock = ctx.store.clock();
    let local = insp.created_at.with_timezone(&clock.local_offset()).naive_local();
    st.set_rs_created(format!("{}, {}", full_date(local.date(), lang), i18n::time(local, lang)).into());
    let c = &insp.counts;
    let content = match lang {
        Lang::PtBr => format!("{}, {} {} e {} {} do perfil", plural_apps(c.applications, lang), c.resume_versions,
            i18n::plural(c.resume_versions as i64, "versão", "versões"), c.profile_items, i18n::plural(c.profile_items as i64, "item", "itens")),
        Lang::EnUs => format!("{}, {} {} and {} profile {}", plural_apps(c.applications, lang), c.resume_versions,
            i18n::plural(c.resume_versions as i64, "version", "versions"), c.profile_items, i18n::plural(c.profile_items as i64, "item", "items")),
    };
    st.set_rs_content(content.into());
    let format = match (insp.will_upgrade, lang) {
        (true, Lang::PtBr) => format!("Versão {}, será atualizado para a {LATEST_SCHEMA_VERSION}", insp.schema_version),
        (true, Lang::EnUs) => format!("Version {}, will be upgraded to {LATEST_SCHEMA_VERSION}", insp.schema_version),
        (false, Lang::PtBr) => format!("Versão {}, a mesma deste app", insp.schema_version),
        (false, Lang::EnUs) => format!("Version {}, the same as this app", insp.schema_version),
    };
    st.set_rs_format(format.into());
    st.set_rs_checks(checks(3, insp.will_upgrade, lang));
    let agents: Vec<String> = ctx
        .store
        .list_connections()
        .map(|cs| cs.into_iter().filter(|c| c.revoked_at.is_none()).map(|c| c.display_name).collect())
        .unwrap_or_default();
    let impact = impact_lines(insp, &agents, short_day(ctx, insp), lang);
    st.set_rs_impact(ModelRc::new(VecModel::from(impact.into_iter().map(SharedString::from).collect::<Vec<_>>())));
}

/// "18 nov" — the backup day as used in sentences.
fn short_day(ctx: &AppCtx, insp: &BackupInspection) -> String {
    i18n::short_date(ctx.store.clock().local_date(insp.created_at), ctx.today(), ctx.lang())
}

/// "O que acontece ao restaurar" (16-backup-e-restauracao.md, item 2).
fn impact_lines(insp: &BackupInspection, agents: &[String], day: String, lang: Lang) -> Vec<String> {
    let (now, then) = (insp.current_applications, insp.counts.applications);
    let replaced = match lang {
        Lang::PtBr => format!(
            "Tudo o que foi criado ou alterado depois de {day} é substituído. Hoje há {}; a cópia tem {}.",
            plural_apps(now, lang), plural_apps(then, lang)
        ),
        Lang::EnUs => format!(
            "Everything created or changed after {day} is replaced. Today there are {}; the backup has {}.",
            plural_apps(now, lang), plural_apps(then, lang)
        ),
    };
    let queue = match (insp.jobs_to_cancel, lang) {
        (0, _) => lang.pick("A fila de gerações recomeça vazia.", "The generation queue starts empty.").to_string(),
        (1, _) => lang
            .pick("A fila de gerações recomeça vazia: 1 geração em andamento será cancelada.", "The generation queue starts empty: 1 open generation will be cancelled.")
            .to_string(),
        (n, Lang::PtBr) => format!("A fila de gerações recomeça vazia: {n} gerações em andamento serão canceladas."),
        (n, Lang::EnUs) => format!("The generation queue starts empty: {n} open generations will be cancelled."),
    };
    let names = match agents {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} {} {last}", init.join(", "), lang.pick("e", "and")),
    };
    let agents_line = match (agents.len(), lang) {
        (0, _) => lang
            .pick("As conexões com agentes deixam de valer e precisam ser feitas de novo.", "Agent connections stop working and must be made again.")
            .to_string(),
        (1, Lang::PtBr) => format!("{names} precisa ser conectado de novo."),
        (_, Lang::PtBr) => format!("{names} precisam ser conectados de novo."),
        (_, Lang::EnUs) => format!("{names} must be connected again."),
    };
    vec![
        replaced,
        lang.pick("Por alguns segundos, o app e o serviço MCP pausam as alterações.", "For a few seconds, the app and the MCP service pause changes.").into(),
        queue,
        agents_line,
        lang.pick(
            "Aprovações antigas ficam no histórico. Para gerar um PDF novo, aprove a versão de novo.",
            "Old approvals stay in the history. To generate a new PDF, approve the version again.",
        )
        .into(),
        lang.pick("Os PDFs que você baixou não mudam.", "The PDFs you downloaded do not change.").into(),
    ]
}

fn ask_restore(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<SettingsState>();
    let lang = ctx.lang();
    let Some(day) = CHOSEN.with(|c| c.borrow().as_ref().map(|c| short_day(ctx, &c.inspection))) else {
        st.set_rs_state(0);
        return;
    };
    let folder = backup_dir(ctx).display().to_string();
    let (title, text) = match lang {
        Lang::PtBr => (
            format!("Restaurar a cópia de {day}?"),
            format!(
                "Os dados atuais serão substituídos pelos de {day}. {}A fila de gerações será esvaziada e os agentes precisarão ser conectados de novo.",
                if st.get_copy_first() {
                    format!("Antes, o app salva uma cópia dos dados atuais em {folder}. ")
                } else {
                    format!("Você escolheu não fazer uma cópia dos dados atuais: o que mudou depois de {day} será perdido. ")
                }
            ),
        ),
        Lang::EnUs => (
            format!("Restore the backup from {day}?"),
            format!(
                "The current data will be replaced by the data from {day}. {}The generation queue will be emptied and agents will need to be connected again.",
                if st.get_copy_first() {
                    format!("First, the app saves a copy of the current data in {folder}. ")
                } else {
                    format!("You chose not to copy the current data: what changed after {day} will be lost. ")
                }
            ),
        ),
    };
    st.set_confirm_title(title.into());
    st.set_confirm_text(text.into());
    st.set_confirm_open(true);
}

/// Restore stages shown in the progress list.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stage {
    Copy,
    Validate,
    Prepare,
    Pause,
    Swap,
    Resume,
}

const STAGES: [Stage; 6] = [Stage::Copy, Stage::Validate, Stage::Prepare, Stage::Pause, Stage::Swap, Stage::Resume];

fn stage_text(s: Stage, lang: Lang) -> &'static str {
    match s {
        Stage::Copy => lang.pick("Copiar os dados atuais", "Copy the current data"),
        Stage::Validate => lang.pick("Validar a cópia escolhida", "Validate the chosen backup"),
        Stage::Prepare => lang.pick("Preparar e atualizar a base numa área separada", "Prepare and upgrade the database in a separate area"),
        Stage::Pause => lang.pick("Pausar as alterações e fechar as conexões MCP", "Pause changes and close the MCP connections"),
        Stage::Swap => lang.pick("Trocar a base", "Swap the database"),
        Stage::Resume => lang.pick("Retomar com a fila vazia", "Resume with an empty queue"),
    }
}

/// Progress list: stages before `current` done, `current` running (or failed), later
/// ones pending. `current = None` = all done.
fn progress(copy_first: bool, current: Option<Stage>, failed: bool, lang: Lang) -> Vec<ProgressStep> {
    STAGES
        .iter()
        .filter(|s| copy_first || **s != Stage::Copy)
        .map(|s| {
            let state = match current {
                None => StepState::Done,
                Some(c) if *s < c => StepState::Done,
                Some(c) if *s == c => if failed { StepState::Failed } else { StepState::Current },
                Some(_) => StepState::Pending,
            };
            ProgressStep { text: stage_text(*s, lang).into(), state }
        })
        .collect()
}

fn set_progress(app: &AppWindow, steps: Vec<ProgressStep>) {
    app.global::<SettingsState>().set_rs_steps(ModelRc::new(VecModel::from(steps)));
}

/// Restores the copy chosen in the first run. There is normally nothing to keep; if there is,
/// it is copied first.
pub(crate) fn import_chosen(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let used = CHOSEN.with(|c| c.borrow().as_ref().is_some_and(|c| c.inspection.current_applications > 0))
        || ctx.store.get_profile().map_or(true, |p| !p.identity.display_name.is_empty());
    app.global::<SettingsState>().set_copy_first(used);
    confirm_restore(app, ctx);
}

fn confirm_restore(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<SettingsState>();
    st.set_confirm_open(false);
    let Some((path, day)) = CHOSEN.with(|c| c.borrow().as_ref().map(|c| (c.path.clone(), short_day(ctx, &c.inspection)))) else {
        return;
    };
    let lang = ctx.lang();
    let copy_first = st.get_copy_first();
    let dir = backup_dir(ctx);
    set_progress(app, progress(copy_first, Some(if copy_first { Stage::Copy } else { Stage::Validate }), false, lang));
    st.set_rs_state(2);
    let store = ctx.store.clone();
    let weak = app.as_weak();
    std::thread::spawn(move || run_restore(store, weak, path, dir, copy_first, day, lang));
}

/// Worker: optional copy of the current data, validation, then the core restore (prepare,
/// pause, swap, resume happen inside `Store::restore_backup`).
fn run_restore(store: Arc<Store>, weak: slint::Weak<AppWindow>, path: PathBuf, dir: PathBuf, copy_first: bool, day: String, lang: Lang) {
    let report = |stage: Stage| {
        let _ = weak.upgrade_in_event_loop(move |app| set_progress(&app, progress(copy_first, Some(stage), false, lang)));
    };
    let fail = |stage: Stage, e: CoreError| {
        let reason = failure_reason(&e, lang);
        let _ = weak.upgrade_in_event_loop(move |app| {
            set_progress(&app, progress(copy_first, Some(stage), true, lang));
            let st = app.global::<SettingsState>();
            st.set_rs_result_title(lang.pick("A restauração não foi concluída e nada mudou.", "The restore was not completed and nothing changed.").into());
            st.set_rs_result_text(format!("{} {reason}", lang.pick("O app voltou a usar os dados de antes. Motivo:", "The app is back on the previous data. Reason:")).into());
            st.set_rs_state(4);
        });
    };
    let mut saved_before = None;
    if copy_first {
        let name = default_backup_file_name(store.clock().now()).replacen("apply-nook-", "apply-nook-before-restore-", 1);
        match store.export_backup(&dir.join(name)) {
            Ok(s) => saved_before = Some(s.path),
            Err(e) => return fail(Stage::Copy, e),
        }
    }
    report(Stage::Validate);
    if let Err(e) = store.inspect_backup(&path) {
        return fail(Stage::Validate, e);
    }
    report(Stage::Prepare);
    if let Err(e) = store.restore_backup(&path, &RestoreOptions::default()) {
        let stage = if e.code() == Some(Code::RestoreSwapFailed) { Stage::Swap } else { Stage::Prepare };
        return fail(stage, e);
    }
    let (title, text) = success_texts(&day, saved_before.as_deref(), lang);
    let _ = weak.upgrade_in_event_loop(move |app| {
        set_progress(&app, progress(copy_first, None, false, lang));
        let st = app.global::<SettingsState>();
        st.set_rs_result_title(title.into());
        st.set_rs_result_text(text.into());
        st.set_rs_state(3);
        st.invoke_restored();
    });
}

fn success_texts(day: &str, saved_before: Option<&Path>, lang: Lang) -> (String, String) {
    let mut text = lang
        .pick("O app já está usando os dados restaurados, com a fila de gerações vazia.", "The app is already using the restored data, with an empty generation queue.")
        .to_string();
    if let Some(p) = saved_before {
        text.push_str(&format!(" {} {}.", lang.pick("Os dados de antes foram salvos em", "The previous data was saved in"), p.display()));
    }
    let title = match lang {
        Lang::PtBr => format!("Cópia de {day} restaurada."),
        Lang::EnUs => format!("Backup from {day} restored."),
    };
    (title, text)
}

/// After a successful restore: the records behind the back stack may be gone, so it is
/// cleared; the shell (badge, MCP box) and the screen are refreshed from the new data.
fn after_restore(app: &AppWindow, ctx: &Rc<AppCtx>) {
    CHOSEN.with(|c| c.borrow_mut().take());
    ctx.history.borrow_mut().clear();
    app.global::<crate::Nav>().set_can_go_back(false);
    if app.global::<crate::Nav>().get_page() == crate::Page::FirstRun {
        let st = app.global::<SettingsState>();
        st.set_rs_state(0);
        st.set_copy_first(true);
        super::first_run::imported(app, ctx);
    }
    crate::app::refresh_current(app, ctx);
}

// ------------------------------------------------------------------ screenshots

// ------------------------------------------------------------------ factory reset

/// "Apagar tudo": optional copy, service removal, erase and restart. Any failure before the
/// erase leaves the data as it was.
fn confirm_reset(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<SettingsState>();
    if st.get_reset_running() {
        return;
    }
    st.set_reset_running(true);
    st.set_reset_error("".into());
    let (store, lang) = (ctx.store.clone(), ctx.lang());
    let copy_dir = st.get_reset_copy().then(|| backup_dir(ctx));
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = run_reset(&store, copy_dir, lang);
        let _ = weak.upgrade_in_event_loop(move |app| match result {
            Ok(()) => restart(),
            Err(message) => {
                let st = app.global::<SettingsState>();
                st.set_reset_running(false);
                st.set_reset_error(message.into());
            }
        });
    });
}

fn run_reset(store: &Store, copy_dir: Option<PathBuf>, lang: Lang) -> Result<(), String> {
    if let Some(dir) = copy_dir {
        let name = default_backup_file_name(store.clock().now()).replacen("apply-nook-", "apply-nook-before-reset-", 1);
        store.export_backup(&dir.join(name)).map_err(|e| {
            let why = failure_reason(&e, lang);
            format!("{}{why}", lang.pick("Nada foi apagado. A cópia falhou: ", "Nothing was erased. The copy failed: "))
        })?;
    }
    // The service belongs to the person's own database, never to --memory or --db runs.
    let own = store.path() == Some(apply_nook_core::db::default_db_path().as_path());
    if own && store.service_status().is_ok_and(|s| s.installed) {
        crate::service_ctl::uninstall_blocking().map_err(|e| {
            eprintln!("settings: could not remove the service: {e:?}");
            lang.pick(
                "Nada foi apagado. Não foi possível remover o serviço MCP. Tente de novo.",
                "Nothing was erased. The MCP service could not be removed. Try again.",
            )
            .to_string()
        })?;
    }
    store.factory_reset().map_err(|e| {
        eprintln!("settings: factory reset failed: {e}");
        lang.pick("Nada foi apagado. Feche outros programas que usem os dados e tente de novo.", "Nothing was erased. Close other programs using the data and try again.").to_string()
    })?;
    if own {
        let data = apply_nook_core::db::default_data_dir();
        for dir in ["bin", "logs"] {
            let _ = std::fs::remove_dir_all(data.join(dir));
        }
    }
    Ok(())
}

/// Starts the app again from scratch, so no screen keeps anything from before the reset.
/// Only the database choice (`--memory`, `--db`) is kept from the command line.
fn restart() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut keep: Vec<String> = args.iter().filter(|a| *a == "--memory").cloned().collect();
    if let Some(db) = crate::arg_value(&args, "--db") {
        keep.extend(["--db".to_string(), db]);
    }
    // From an AppImage the running program is inside a temporary mount: start the file again.
    if let Some(exe) = crate::service_ctl::appimage().or_else(|| std::env::current_exe().ok()) {
        let mut command = std::process::Command::new(exe);
        command.args(keep);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // Replaces this process; only returns on failure.
            eprintln!("settings: could not restart: {}", command.exec());
        }
        #[cfg(not(unix))]
        let _ = command.spawn();
    }
    std::process::exit(0);
}

/// Puts the Backup tab in a given state for `--screenshot settings-backup-<state>`
/// (chosen, invalid, running, done, failed, copied). Uses the in-memory demo store.
pub fn screenshot_state(app: &AppWindow, ctx: &Rc<AppCtx>, state: &str) {
    let lang = ctx.lang();
    let st = app.global::<SettingsState>();
    let file = std::env::temp_dir().join(format!("apply-nook-shot-{}.backup", std::process::id()));
    if matches!(state, "chosen" | "running" | "done" | "failed") {
        if ctx.store.export_backup(&file).is_ok() {
            load_file(app, ctx, &file);
        }
    }
    match state {
        "invalid" => {
            let _ = std::fs::write(&file, b"{\"format\":\"something-else\"}");
            load_file(app, ctx, &file);
        }
        "running" => {
            set_progress(app, progress(true, Some(Stage::Prepare), false, lang));
            st.set_rs_state(2);
        }
        "done" => {
            let day = i18n::short_date(ctx.today(), ctx.today(), lang);
            let (t, x) = success_texts(&day, Some(&backup_dir(ctx).join("apply-nook-before-restore-2025-12-03-100000.backup")), lang);
            set_progress(app, progress(true, None, false, lang));
            st.set_rs_result_title(t.into());
            st.set_rs_result_text(x.into());
            st.set_rs_state(3);
        }
        "failed" => {
            set_progress(app, progress(true, Some(Stage::Swap), true, lang));
            st.set_rs_result_title(lang.pick("A restauração não foi concluída e nada mudou.", "The restore was not completed and nothing changed.").into());
            st.set_rs_result_text(
                format!(
                    "{} {}",
                    lang.pick("O app voltou a usar os dados de antes. Motivo:", "The app is back on the previous data. Reason:"),
                    failure_reason(&CoreError::rule(Code::RestoreSwapFailed), lang)
                )
                .into(),
            );
            st.set_rs_state(4);
        }
        "copied" => {
            st.set_bk_state(2);
            st.set_bk_result(format!("{} · {} · …", backup_dir(ctx).join(default_backup_file_name(ctx.store.clock().now())).display(), size_text(2_516_582, lang)).into());
        }
        _ => {}
    }
    let _ = std::fs::remove_file(&file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(size_text(512, Lang::PtBr), "512 B");
        assert_eq!(size_text(2_516_582, Lang::PtBr), "2,4 MB");
        assert_eq!(size_text(2_516_582, Lang::EnUs), "2.4 MB");
        assert_eq!(size_text(10_240, Lang::EnUs), "10.0 KB");
    }

    #[test]
    fn progress_states() {
        let p = progress(false, Some(Stage::Swap), true, Lang::PtBr);
        assert_eq!(p.len(), 5);
        assert_eq!(p[0].state, StepState::Done);
        assert_eq!(p[3].state, StepState::Failed);
        assert_eq!(p[4].state, StepState::Pending);
        assert!(progress(true, None, false, Lang::EnUs).iter().all(|s| s.state == StepState::Done));
    }

    #[test]
    fn impact_mentions_counts_and_agents() {
        let insp = BackupInspection {
            created_at: Utc::now(),
            format_version: 1,
            schema_version: 1,
            will_upgrade: false,
            counts: Default::default(),
            current_applications: 14,
            jobs_to_cancel: 2,
        };
        let lines = impact_lines(&insp, &["Claude Desktop".into(), "Claude Code".into()], "18 nov".into(), Lang::PtBr);
        assert_eq!(lines[0], "Tudo o que foi criado ou alterado depois de 18 nov é substituído. Hoje há 14 candidaturas; a cópia tem 0 candidaturas.");
        assert_eq!(lines[2], "A fila de gerações recomeça vazia: 2 gerações em andamento serão canceladas.");
        assert_eq!(lines[3], "Claude Desktop e Claude Code precisam ser conectados de novo.");
    }

    #[test]
    fn check_lists() {
        use slint::Model;
        let ok = checks(3, false, Lang::PtBr);
        assert_eq!(ok.row_count(), 3);
        let bad = checks(1, false, Lang::PtBr);
        assert_eq!(bad.row_count(), 2);
        assert_eq!(bad.row_data(1).unwrap().kind, CheckKind::Fail);
    }
}
