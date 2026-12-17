use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct DetectedEditor {
    pub name: String,
    pub command: String,
}

/// Auto-detect common installed editors on the current platform (D4-B).
pub fn detect_editors() -> Vec<DetectedEditor> {
    let mut found = Vec::new();
    let mut add = |name: &str, cmd: PathBuf| {
        let cmd_str = cmd.to_string_lossy().to_string();
        if !found
            .iter()
            .any(|e: &DetectedEditor| e.command.eq_ignore_ascii_case(&cmd_str))
        {
            found.push(DetectedEditor {
                name: name.to_string(),
                command: cmd_str,
            });
        }
    };

    #[cfg(target_os = "windows")]
    {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let prog = std::env::var_os("ProgramFiles").map(PathBuf::from);
        let prog86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);

        let candidates: &[(&str, &[Option<PathBuf>], &[&str])] = &[
            (
                "VS Code",
                &[
                    local.as_ref().map(|d| d.join(r"Programs\Microsoft VS Code\Code.exe")),
                    prog.as_ref().map(|d| d.join(r"Microsoft VS Code\Code.exe")),
                ],
                &["code.cmd", "code"],
            ),
            (
                "Cursor",
                &[local.as_ref().map(|d| d.join(r"Programs\cursor\Cursor.exe"))],
                &["cursor.cmd", "cursor"],
            ),
            (
                "Windsurf",
                &[local.as_ref().map(|d| d.join(r"Programs\Windsurf\Windsurf.exe"))],
                &["windsurf.cmd", "windsurf"],
            ),
            (
                "Zed",
                &[local.as_ref().map(|d| d.join(r"Programs\Zed\Zed.exe"))],
                &["zed"],
            ),
            (
                "Notepad++",
                &[
                    prog.as_ref().map(|d| d.join(r"Notepad++\notepad++.exe")),
                    prog86.as_ref().map(|d| d.join(r"Notepad++\notepad++.exe")),
                ],
                &["notepad++"],
            ),
            (
                "Sublime Text",
                &[prog.as_ref().map(|d| d.join(r"Sublime Text\sublime_text.exe"))],
                &["subl"],
            ),
            (
                "Neovim",
                &[],
                &["nvim-qt", "nvim"],
            ),
            (
                "Blocco note (Notepad)",
                &[],
                &["notepad.exe"],
            ),
        ];

        for (name, paths, bins) in candidates {
            let mut matched = false;
            for p in paths.iter().flatten() {
                if p.is_file() {
                    add(name, p.clone());
                    matched = true;
                    break;
                }
            }
            if !matched {
                for b in *bins {
                    if let Ok(p) = which::which(b) {
                        add(name, p);
                        break;
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let apps: &[(&str, &str, &str)] = &[
            ("VS Code", "/Applications/Visual Studio Code.app", "code"),
            ("Cursor", "/Applications/Cursor.app", "cursor"),
            ("Zed", "/Applications/Zed.app", "zed"),
            ("Sublime Text", "/Applications/Sublime Text.app", "subl"),
            ("BBEdit", "/Applications/BBEdit.app", "bbedit"),
            ("TextEdit", "/System/Applications/TextEdit.app", ""),
        ];
        for (name, app_path, bin) in apps {
            let p = PathBuf::from(app_path);
            if p.exists() {
                add(name, p);
            } else if !bin.is_empty() {
                if let Ok(found_bin) = which::which(bin) {
                    add(name, found_bin);
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let bins: &[(&str, &str)] = &[
            ("VS Code", "code"),
            ("VSCodium", "codium"),
            ("Cursor", "cursor"),
            ("Zed", "zed"),
            ("Sublime Text", "subl"),
            ("Kate", "kate"),
            ("Gedit", "gedit"),
            ("GNOME Text Editor", "gnome-text-editor"),
            ("Geany", "geany"),
            ("Mousepad", "mousepad"),
            ("Neovim", "nvim"),
            ("Vim", "vim"),
        ];
        for (name, bin) in bins {
            if let Ok(p) = which::which(bin) {
                add(name, p);
            }
        }
    }

    found
}

/// Open `file` in the configured external editor, or fall back to the OS default.
pub fn open_in_editor(file: &Path, editor_cmd: &str, editor_args: &str) -> Result<(), String> {
    let cmd_trimmed = editor_cmd.trim();
    if cmd_trimmed.is_empty() {
        return open::that(file).map_err(|e| format!("Impossibile aprire il file: {e}"));
    }

    #[cfg(target_os = "macos")]
    if cmd_trimmed.ends_with(".app") {
        let mut command = Command::new("open");
        command.arg("-a").arg(cmd_trimmed).arg(file);
        command
            .spawn()
            .map_err(|e| format!("Errore avvio editor '{cmd_trimmed}': {e}"))?;
        return Ok(());
    }

    let mut command = Command::new(cmd_trimmed);
    let args_trimmed = editor_args.trim();
    let mut used_placeholder = false;

    if !args_trimmed.is_empty() {
        for part in split_args(args_trimmed) {
            if part.contains("{file}") {
                used_placeholder = true;
                command.arg(part.replace("{file}", &file.to_string_lossy()));
            } else {
                command.arg(part);
            }
        }
    }
    if !used_placeholder {
        command.arg(file);
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if cmd_trimmed.to_ascii_lowercase().ends_with(".cmd")
            || cmd_trimmed.to_ascii_lowercase().ends_with(".bat")
        {
            command.creation_flags(CREATE_NO_WINDOW);
        }
    }

    command
        .spawn()
        .map_err(|e| format!("Errore avvio editor '{cmd_trimmed}': {e}"))?;
    Ok(())
}

fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut quote_char = '"';

    for c in input.chars() {
        if in_quotes {
            if c == quote_char {
                in_quotes = false;
            } else {
                current.push(c);
            }
        } else if c == '"' || c == '\'' {
            in_quotes = true;
            quote_char = c;
        } else if c.is_whitespace() {
            if !current.is_empty() {
                args.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}
