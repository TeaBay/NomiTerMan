use crate::{config::Config, pty::Session};
use serde::Serialize;
use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub fn folders(base: &Path) -> io::Result<Vec<String>> {
    let mut result = Vec::new();
    for item in fs::read_dir(base)? {
        let entry = item?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.starts_with('.') && !name.chars().any(char::is_control) {
            result.push(name);
        }
    }
    result.sort_unstable();
    Ok(result)
}

fn directory(root: &Path, folder: &str) -> io::Result<PathBuf> {
    let folder = folder.trim();
    if folder.chars().any(char::is_control) || folder.len() > 4096 {
        return Err(ErrorKind::InvalidInput.into());
    }
    let path = if folder == "~" || folder.starts_with("~/") {
        std::env::home_dir()
            .ok_or(ErrorKind::InvalidInput)?
            .join(folder[1..].trim_start_matches('/'))
    } else {
        root.join(folder)
    };
    let path = path.canonicalize().map_err(|_| ErrorKind::InvalidInput)?;
    if !path.is_dir() {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(path)
}

pub(crate) struct Listing {
    pub sessions: Vec<Session>,
    pub incomplete: bool,
    pub tmux_unavailable: bool,
}

pub(crate) fn list(settings: &Config) -> io::Result<Listing> {
    let (mut sessions, incomplete) = settings.terminals.list()?;
    let mut tmux_unavailable = false;
    if settings.tmux {
        match crate::tmux::list() {
            Ok(panes) => sessions.extend(panes),
            Err(_) => tmux_unavailable = true,
        }
    }
    sessions.iter_mut().for_each(crate::agent::identify);
    Ok(Listing {
        sessions,
        incomplete,
        tmux_unavailable,
    })
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Created {
    Started {
        id: String,
    },
    Conflict {
        conflicts: Vec<Session>,
        cwd: PathBuf,
        incomplete: bool,
    },
}

pub fn create(
    settings: &Config,
    folder: &str,
    task: Option<&str>,
    shared: bool,
    cols: u16,
    rows: u16,
    expires: u128,
) -> io::Result<Created> {
    static CREATE: Mutex<()> = Mutex::new(());
    let task = match task {
        None => None,
        Some(text) if text.trim().is_empty() || text.len() > 16384 || text.contains('\0') => {
            return Err(ErrorKind::InvalidInput.into())
        }
        Some(text) => Some((
            settings
                .task_agent
                .as_deref()
                .ok_or(ErrorKind::InvalidInput)?,
            text,
        )),
    };
    let cwd = directory(&settings.workspace, folder)?;
    let _guard = CREATE.try_lock().map_err(|_| ErrorKind::ResourceBusy)?;
    if !shared {
        let listing = list(settings)?;
        let conflicts: Vec<_> = listing
            .sessions
            .into_iter()
            .filter(|s| Path::new(&s.cwd) == cwd)
            .collect();
        if !conflicts.is_empty() || listing.incomplete {
            return Ok(Created::Conflict {
                conflicts,
                cwd,
                incomplete: listing.incomplete,
            });
        }
    }
    let id = settings.terminals.create(&cwd, cols, rows, expires, task)?;
    Ok(Created::Started { id })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_directories_and_manual_override() {
        let workspace = std::env::current_dir().unwrap();
        let resolve = |folder| directory(&workspace, folder);
        assert_eq!(resolve(" ").unwrap(), workspace);
        assert_eq!(resolve("src").unwrap(), workspace.join("src"));
        assert_eq!(resolve("/tmp").unwrap(), Path::new("/tmp"));
        assert!(resolve("Cargo.toml").is_err());
        assert!(resolve("/tmp\n/foo").is_err());
    }
}
