//! Menu entry and icon of the AppImage (Linux). A loose AppImage has neither, and the
//! taskbar takes the window icon from the entry, so the app writes its own in the
//! person's folder. It can be turned off in Configurações, which removes the files.

use std::fs;
use std::path::{Path, PathBuf};

/// Marks an entry written by the app, the only kind it removes.
const MARKER: &str = "X-ApplyNook-AppImage=true";

const ICONS: [(u32, &[u8]); 7] = [
    (16, include_bytes!("../assets/icon-16.png")),
    (32, include_bytes!("../assets/icon-32.png")),
    (48, include_bytes!("../assets/icon-48.png")),
    (64, include_bytes!("../assets/icon-64.png")),
    (128, include_bytes!("../assets/icon-128.png")),
    (256, include_bytes!("../assets/icon-256.png")),
    (512, include_bytes!("../assets/icon-512.png")),
];

/// `$XDG_DATA_HOME`, else `~/.local/share`.
fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// A quoted `Exec` value (Desktop Entry Specification).
fn exec_quote(path: &str) -> String {
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn entry(program: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Apply Nook\nComment=Job applications and resumes, on your computer\n\
         Comment[pt_BR]=Candidaturas e currículos, no seu computador\nExec={}\nIcon=apply-nook\nCategories=Office;\n\
         Terminal=false\nStartupWMClass=apply-nook\n{MARKER}\n",
        exec_quote(&program.display().to_string())
    )
}

fn write_if_changed(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, content)
}

fn icon_path(data: &Path, size: u32) -> PathBuf {
    data.join(format!("icons/hicolor/{size}x{size}/apps/apply-nook.png"))
}

fn install(data: &Path, program: &Path) -> std::io::Result<()> {
    // An entry the app did not write is the person's (or a script's): it stays, with its icons.
    let desktop = data.join("applications/apply-nook.desktop");
    if desktop.exists() && !fs::read_to_string(&desktop).is_ok_and(|text| text.contains(MARKER)) {
        return Ok(());
    }
    for (size, png) in ICONS {
        write_if_changed(&icon_path(data, size), png)?;
    }
    write_if_changed(&desktop, entry(program).as_bytes())
}

fn remove(data: &Path) {
    let desktop = data.join("applications/apply-nook.desktop");
    if !fs::read_to_string(&desktop).is_ok_and(|text| text.contains(MARKER)) {
        return;
    }
    let _ = fs::remove_file(desktop);
    for (size, _) in ICONS {
        let _ = fs::remove_file(icon_path(data, size));
    }
}

/// Writes or removes the entry of this AppImage, following the preference. Does nothing
/// when the app does not run from an AppImage.
pub fn sync(wanted: bool) {
    let (Some(program), Some(data)) = (crate::service_ctl::appimage(), data_home()) else { return };
    if wanted {
        if let Err(e) = install(&data, &program) {
            eprintln!("menu entry: could not write it: {e}");
        }
    } else {
        remove(&data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_the_program_path() {
        assert_eq!(exec_quote("/home/ana maria/100%/App.AppImage"), "\"/home/ana maria/100%%/App.AppImage\"");
        assert_eq!(exec_quote("/x/$a"), "\"/x/\\\\$a\"");
    }

    #[test]
    fn removes_only_what_it_wrote() {
        let data = std::env::temp_dir().join(format!("apply-nook-menu-{}", std::process::id()));
        let desktop = data.join("applications/apply-nook.desktop");
        install(&data, Path::new("/opt/Apply Nook.AppImage")).unwrap();
        assert!(fs::read_to_string(&desktop).unwrap().contains("Exec=\"/opt/Apply Nook.AppImage\""));
        assert!(icon_path(&data, 256).is_file());
        remove(&data);
        assert!(!desktop.exists() && !icon_path(&data, 256).exists());

        fs::create_dir_all(desktop.parent().unwrap()).unwrap();
        fs::write(&desktop, "[Desktop Entry]\nName=Mine\n").unwrap();
        remove(&data);
        assert!(desktop.exists());
        install(&data, Path::new("/opt/Apply Nook.AppImage")).unwrap();
        assert_eq!(fs::read_to_string(&desktop).unwrap(), "[Desktop Entry]\nName=Mine\n", "not overwritten");
        assert!(!icon_path(&data, 256).exists());
        fs::remove_dir_all(data).unwrap();
    }
}
