//! The window shown when the database cannot be opened. Without it the app would close
//! without a word: a release build on Windows has no console, and neither does an AppImage
//! opened from the file manager.

use std::path::Path;

use apply_nook_core::db::OpenFailure;
use apply_nook_core::CoreError;
use slint::ComponentHandle;

use crate::i18n::Lang;
use crate::{arg_value, StartupErrorWindow, Theme};

/// `--lang`, else the language saved in the database (still readable when it only comes
/// from a newer version), else the one of the system.
fn language(args: &[String], path: &Path) -> Lang {
    let system = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()));
    arg_value(args, "--lang")
        .or_else(|| apply_nook_core::settings::saved_ui_language(path).map(|l| l.as_str().to_string()))
        .map(|code| Lang::from_code(&code))
        .unwrap_or_else(|| system_language(system.as_deref()))
}

/// Language of a POSIX locale name; the app's default when there is none (as on Windows).
fn system_language(locale: Option<&str>) -> Lang {
    match locale {
        None => Lang::default(),
        Some(l) if l.starts_with("pt") || l.starts_with('C') || l.starts_with("POSIX") => Lang::PtBr,
        Some(_) => Lang::EnUs,
    }
}

/// What happened and what the person can do about it.
fn explanation(failure: OpenFailure, file_name: &str, lang: Lang) -> String {
    match (failure, lang) {
        (OpenFailure::NewerVersion, _) => lang.pick(
            "Eles foram gravados por uma versão mais nova do Apply Nook. Atualize o app e abra de novo. Nada foi alterado.",
            "It was written by a newer version of Apply Nook. Update the app and open it again. Nothing was changed.",
        ).into(),
        (OpenFailure::Damaged, Lang::PtBr) => format!(
            "O arquivo de dados está danificado ou não é uma base do Apply Nook. Nada foi apagado.\n\nSe você tem um arquivo de backup: feche o app, mova para outra pasta os arquivos que começam com {file_name}, abra o app de novo e escolha “Importar meus dados”."
        ),
        (OpenFailure::Damaged, Lang::EnUs) => format!(
            "The data file is damaged or is not an Apply Nook database. Nothing was erased.\n\nIf you have a backup file: close the app, move the files starting with {file_name} to another folder, open the app again and choose “Import my data”."
        ),
        (OpenFailure::Unreadable, _) => lang.pick(
            "Não foi possível ler ou gravar o arquivo de dados. Confira o espaço em disco e as permissões da pasta, feche outros programas que usem os dados e abra o app de novo.",
            "The data file could not be read or written. Check the disk space and the folder permissions, close other programs using the data and open the app again.",
        ).into(),
    }
}

/// The folder of the database; the current one for a bare file name (`--db file.db`).
fn folder(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
}

/// The window, filled in but not shown.
pub fn build(lang: Lang, path: &Path, error: &CoreError) -> Result<StartupErrorWindow, slint::PlatformError> {
    let window = StartupErrorWindow::new()?;
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    window.set_heading(lang.pick("Não foi possível abrir os seus dados", "Your data could not be opened").into());
    window.set_message(explanation(OpenFailure::of(error), &file_name, lang).into());
    window.set_path_label(lang.pick("Arquivo de dados", "Data file").into());
    window.set_path(path.display().to_string().into());
    window.set_detail(format!("{} {error}", lang.pick("Detalhe técnico:", "Technical detail:")).into());
    window.set_open_label(lang.pick("Abrir a pasta", "Open the folder").into());
    window.set_close_label(lang.pick("Fechar", "Close").into());
    window.set_can_open(folder(path).is_dir());
    let dir = folder(path).to_owned();
    window.on_open_folder(move || {
        if !crate::service_ctl::open_folder(&dir) {
            eprintln!("startup: could not open {}", dir.display());
        }
    });
    window.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });
    Ok(window)
}

/// Shows the window and waits until it is closed.
pub fn show(args: &[String], path: &Path, error: &CoreError) -> Result<(), slint::PlatformError> {
    let window = build(language(args, path), path, error)?;
    window.global::<Theme>().set_dark(!args.iter().any(|a| a == "--light"));
    if let Err(e) = slint::set_xdg_app_id("apply-nook") {
        eprintln!("startup: could not set the application id: {e}");
    }
    window.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_locale_picks_the_language() {
        assert_eq!(system_language(None), Lang::PtBr);
        assert_eq!(system_language(Some("pt_BR.UTF-8")), Lang::PtBr);
        assert_eq!(system_language(Some("C.UTF-8")), Lang::PtBr);
        assert_eq!(system_language(Some("en_US.UTF-8")), Lang::EnUs);
        assert_eq!(system_language(Some("de_DE")), Lang::EnUs);
    }

    #[test]
    fn a_bare_file_name_opens_the_current_folder() {
        assert_eq!(folder(Path::new("a.db")), Path::new("."));
        assert_eq!(folder(Path::new("/x/a.db")), Path::new("/x"));
    }

    #[test]
    fn each_failure_says_what_to_do() {
        let text = explanation(OpenFailure::Damaged, "apply-nook.db", Lang::PtBr);
        assert!(text.contains("apply-nook.db") && text.contains("Importar meus dados"));
        assert!(explanation(OpenFailure::NewerVersion, "x", Lang::EnUs).contains("Update the app"));
    }
}
