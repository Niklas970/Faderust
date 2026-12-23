//! Native open/save dialogs: the Windows ones, or `kdialog` / `zenity` on
//! Linux.

use std::path::PathBuf;

/// Where to save a preset; `None` if the user cancelled.
#[cfg(windows)]
pub fn save_path(name: &str) -> Result<Option<PathBuf>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("Preset exportieren")
        .set_file_name(format!("{name}.json"))
        .add_filter("Faderust-Preset", &["json"])
        .save_file())
}

/// The preset file to import; `None` if the user cancelled.
#[cfg(windows)]
pub fn open_path() -> Result<Option<PathBuf>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("Preset importieren")
        .add_filter("Faderust-Preset", &["json"])
        .pick_file())
}

#[cfg(not(windows))]
pub fn save_path(name: &str) -> Result<Option<PathBuf>, String> {
    Ok(linux::pick(
        &linux::Ask::Save(format!("{name}.json")),
        "Preset exportieren",
    )?
    .pop())
}

#[cfg(not(windows))]
pub fn open_path() -> Result<Option<PathBuf>, String> {
    Ok(linux::pick(&linux::Ask::Open("*.json"), "Preset importieren")?.pop())
}

/// WAV and MP3 files for the soundboard; empty if the user cancelled.
#[cfg(windows)]
pub fn sound_paths() -> Result<Vec<PathBuf>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("Sounds hinzufügen")
        .add_filter("WAV, MP3", &["wav", "mp3"])
        .pick_files()
        .unwrap_or_default())
}

#[cfg(not(windows))]
pub fn sound_paths() -> Result<Vec<PathBuf>, String> {
    linux::pick(&linux::Ask::OpenMany("*.wav *.mp3"), "Sounds hinzufügen")
}

/// Linux: the desktop's own dialog program, so no toolkit is linked. KDE has
/// `kdialog`, GNOME and most others `zenity`.
#[cfg(not(windows))]
mod linux {
    use std::path::PathBuf;
    use std::process::Command;

    pub enum Ask {
        Open(&'static str),
        OpenMany(&'static str),
        Save(String),
    }

    /// The chosen files; empty when the user cancelled.
    pub fn pick(ask: &Ask, title: &str) -> Result<Vec<PathBuf>, String> {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let mut kdialog = Command::new("kdialog");
        let mut zenity = Command::new("zenity");
        zenity.args(["--file-selection", "--title", title]);
        kdialog.args(["--title", title]);
        match ask {
            Ask::Open(filter) => {
                kdialog.args(["--getopenfilename", &home, &format!("{filter}|Dateien")]);
            }
            Ask::OpenMany(filter) => {
                kdialog.args([
                    "--getopenfilename",
                    &home,
                    &format!("{filter}|Dateien"),
                    "--multiple",
                    "--separate-output",
                ]);
                zenity.args(["--multiple", "--separator", "\n"]);
            }
            Ask::Save(name) => {
                kdialog.args(["--getsavefilename", &format!("{home}/{name}")]);
                zenity.args(["--save", "--confirm-overwrite", "--filename", name]);
            }
        }
        for cmd in [&mut kdialog, &mut zenity] {
            match cmd.output() {
                Ok(out) if out.status.success() => {
                    return Ok(String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .filter(|l| !l.is_empty())
                        .map(PathBuf::from)
                        .collect());
                }
                // Cancelled.
                Ok(out) if out.status.code() == Some(1) => return Ok(Vec::new()),
                // Not installed or failed: try the next one.
                _ => {}
            }
        }
        Err("Dateiauswahl: weder kdialog noch zenity gefunden".into())
    }
}
