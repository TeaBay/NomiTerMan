use crate::pty::Session;

// These are display names, never commands. Unknown programs stay usable as-is.
fn name(program: &str) -> Option<&'static str> {
    match program {
        "omp" | "oh-my-pi" => Some("OMP"),
        "pi" => Some("Pi"),
        "claude" | "claude.exe" | "claude-code" => Some("Claude Code"),
        "codex" | "codex.js" => Some("Codex"),
        "agy" | "antigravity" => Some("AGY"),
        "gemini" => Some("Gemini CLI"),
        _ => None,
    }
}

pub(crate) fn identify(session: &mut Session) {
    if let Some(label) = name(&session.title) {
        session.title = label.into();
    }
    if session.summary == session.cwd || session.summary.eq_ignore_ascii_case(&session.title) {
        session.summary.clear();
    }
}

// Some Node/Bun CLIs set their process name. Never read prompts or argv to guess.
pub(crate) fn foreground(group: u32, program: &str) -> String {
    if matches!(program, "node" | "bun" | "nodejs" | "deno") {
        if let Ok(comm) = std::fs::read_to_string(format!("/proc/{group}/comm")) {
            if let Some(label) = name(comm.trim()) {
                return label.into();
            }
        }
    }
    program.into()
}

// Only use program-provided titles, not screen contents, command lines or logs.
pub(crate) fn summary(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() || text.starts_with(['/', '~']) || text.contains('@') || text.contains("://")
    {
        return String::new();
    }
    static HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let host = HOST.get_or_init(|| {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .unwrap_or_default()
            .trim()
            .to_owned()
    });
    if text == host {
        return String::new();
    }
    let mut result = String::new();
    for (i, c) in text.chars().enumerate() {
        if i == 96 {
            result.push('…');
            break;
        }
        if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            return String::new();
        }
        result.push(c);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_titles_are_bounded_and_do_not_expose_login_prompts() {
        assert_eq!(
            summary("  Review the login flow  "),
            "Review the login flow"
        );
        assert_eq!(summary("user@host: ~"), "");
        assert_eq!(summary("status\u{202e}fake"), "");
        assert_eq!(summary(&"字".repeat(100)), "字".repeat(96) + "…");
    }
}
