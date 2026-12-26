use std::{
    ffi::OsString,
    fs::OpenOptions,
    io::{self, Error, ErrorKind, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub(crate) const MAX_SCROLLBACK: usize = 10_000;

pub(crate) struct Config {
    pub workspace: PathBuf,
    pub terminals: crate::native::Native,
    pub task_agent: Option<OsString>,
    pub tmux: bool,
    pub scrollback: usize,
}

#[derive(Default)]
pub(crate) struct Settings {
    pub proxy_origin: Option<String>,
    pub port: Option<u16>,
    workspace: Option<PathBuf>,
    shell: Option<OsString>,
    agent: Option<OsString>,
    task_agent: Option<OsString>,
    tmux: Option<bool>,
    scrollback: Option<usize>,
}

impl Settings {
    pub fn build(self, port: u16, command: Option<Vec<OsString>>) -> io::Result<Config> {
        let command = command.unwrap_or_else(|| {
            vec![self
                .agent
                .or(self.shell)
                .or_else(|| std::env::var_os("SHELL").filter(|s| !s.is_empty()))
                .unwrap_or_else(|| "/bin/sh".into())]
        });
        let workspace = match self.workspace {
            Some(root) => root.canonicalize()?,
            None => std::env::current_dir()?,
        };
        if !workspace.is_dir() {
            return Err(invalid("工作區必須是現有目錄。"));
        }
        let scrollback = self.scrollback.unwrap_or(MAX_SCROLLBACK);
        let terminals = crate::native::Native::new(command, &format!("local-{port}"), scrollback)?;
        Ok(Config {
            workspace,
            terminals,
            tmux: self.tmux.unwrap_or(false),
            task_agent: self.task_agent,
            scrollback,
        })
    }
}

fn invalid(message: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

pub(crate) fn load(path: &Path) -> io::Result<Settings> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| Error::new(e.kind(), "無法讀取 Nomi 設定檔，請檢查路徑與權限。"))?;
    let meta = file.metadata()?;
    // SAFETY: geteuid has no preconditions.
    if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o022 != 0 {
        return Err(invalid(
            "設定檔必須由目前使用者擁有，且不能允許其他人寫入。",
        ));
    }
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    // Git checkouts can make the public, comment-only template world-readable.
    if meta.mode() & 0o077 != 0 {
        if path.file_name().is_some_and(|name| name == ".env") && entries(&text).next().is_none() {
            return Ok(Settings::default());
        }
        return Err(invalid("私人設定檔的權限必須設為 600。"));
    }
    parse(&text)
}

pub(crate) fn proxy_origin(origin: &str) -> io::Result<String> {
    let authority = origin
        .strip_prefix("https://")
        .ok_or_else(|| invalid("代理來源必須使用 HTTPS。"))?;
    let host = match authority.split_once(':') {
        Some((name, port))
            if port.parse::<u16>().is_ok_and(|p| p > 0 && p != 443)
                && !port.starts_with(['0', '+']) =>
        {
            name
        }
        None => authority,
        _ => return Err(invalid("代理通訊埠無效，預設的 443 請省略。")),
    };
    if host.len() > 253
        || host.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
    {
        return Err(invalid("請提供完整的 HTTPS 網站來源，不含路徑或結尾斜線。"));
    }
    Ok(origin.to_owned())
}

fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn executable(value: &str) -> io::Result<OsString> {
    if !Path::new(value).is_absolute()
        && (value.starts_with('-')
            || !value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
            || matches!(value, "." | ".."))
    {
        return Err(invalid("請使用單一執行檔名稱或絕對路徑，不加參數。"));
    }
    Ok(value.into())
}

fn parse(text: &str) -> io::Result<Settings> {
    let mut settings = Settings::default();
    for line in entries(text) {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| invalid("設定檔需要 KEY=value 格式。"))?;
        let value = value.trim();
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err(invalid("設定檔包含空值或控制字元。"));
        }
        match key.trim() {
            "NOMI_TMUX" if settings.tmux.is_none() => {
                settings.tmux = Some(
                    value
                        .parse()
                        .map_err(|_| invalid("NOMI_TMUX 必須是 true 或 false。"))?,
                );
            }
            "NOMI_PORT" if settings.port.is_none() => {
                settings.port = Some(
                    value
                        .parse::<u16>()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or_else(|| invalid("NOMI_PORT 必須介於 1 至 65535。"))?,
                );
            }
            "NOMI_SCROLLBACK" if settings.scrollback.is_none() => {
                settings.scrollback = Some(
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|&n| n <= MAX_SCROLLBACK)
                        .ok_or_else(|| invalid("NOMI_SCROLLBACK 必須介於 0 至 10000。"))?,
                );
            }
            "NOMI_SHELL" if settings.shell.is_none() => settings.shell = Some(executable(value)?),
            "NOMI_AGENT" if settings.agent.is_none() => settings.agent = Some(executable(value)?),
            "NOMI_TASK_AGENT" if settings.task_agent.is_none() => {
                settings.task_agent = Some(executable(value)?);
            }
            "NOMI_ORIGIN" if settings.proxy_origin.is_none() => {
                settings.proxy_origin = Some(proxy_origin(value)?);
            }
            "NOMI_WORKSPACE" if settings.workspace.is_none() => {
                if !Path::new(value).is_absolute() {
                    return Err(invalid("工作區必須是絕對路徑。"));
                }
                settings.workspace = Some(value.into());
            }
            _ => return Err(invalid("設定檔包含重複或不支援的設定。")),
        }
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_launch_options() {
        for setting in [
            "NOMI_PORT=0",
            "NOMI_PORT=65536",
            "NOMI_TMUX=on",
            "NOMI_SCROLLBACK=-1",
            "NOMI_SCROLLBACK=10001",
            "NOMI_SHELL=./sh",
            "NOMI_AGENT=agent --resume",
            "NOMI_TASK_AGENT=agent --resume",
            "NOMI_TASK_AGENT=omp\nNOMI_TASK_AGENT=pi",
            "NOMI_TMUX=false\nNOMI_TMUX=true",
            "NOMI_SCROLLBACK=0\nNOMI_SCROLLBACK=2",
            "NOMI_AGENT=foo\nNOMI_AGENT=bar",
            "NOMI_SHELL=sh\nNOMI_SHELL=bash",
            "NOMI_PORT=8453\nNOMI_PORT=8454",
        ] {
            assert!(parse(setting).is_err(), "{setting}");
        }
    }

    #[test]
    fn refuses_ambiguous_or_untrusted_configuration() {
        let sample = parse("# NOMI_ORIGIN=https://terminal.example.org\n\n").unwrap();
        assert!(sample.proxy_origin.is_none());
        assert!(sample.workspace.is_none());
        let origin = "https://terminal.example.org";
        let settings = format!("NOMI_WORKSPACE=/srv/projects\nNOMI_ORIGIN={origin}\n");
        let parsed = parse(&settings).unwrap();
        assert_eq!(parsed.proxy_origin.as_deref(), Some(origin));
        assert_eq!(
            parsed.workspace.as_deref(),
            Some(Path::new("/srv/projects"))
        );
        for bad in [
            "http://terminal.example.org",
            "https://*.example.org",
            "https://terminal.example.org/",
            "https://user@terminal.example.org",
            "https://terminal.example.org:99999",
        ] {
            assert!(parse(&settings.replace(origin, bad)).is_err());
        }
        assert!(parse(&format!("{settings}NOMI_ORIGIN={origin}\n")).is_err());
        assert!(parse("NOMI_WORKSPACE=relative").is_err());
        assert!(parse("NOMI_WORKSPACE=").is_err());
    }
}
