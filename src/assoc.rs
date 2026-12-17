/// Register this application as a handler for `.md` / `.markdown` files using
/// each OS's official per-user mechanism (no administrator privileges required).
pub fn register_default_markdown_app() -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Impossibile individuare l'eseguibile: {e}"))?;
    let exe_str = strip_verbatim(&exe.to_string_lossy());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let run_reg = |args: &[&str]| -> Result<(), String> {
            let out = Command::new("reg.exe")
                .args(args)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Errore avvio reg.exe: {e}"))?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                return Err(format!("Errore registro Windows: {}", err.trim()));
            }
            Ok(())
        };

        let prog_id = "MarkdownPreview.md";
        let icon_val = format!("\"{exe_str}\",0");
        let cmd_val = format!("\"{exe_str}\" \"%1\"");

        // 1. Register ProgID under HKCU (no admin required)
        run_reg(&["add", r"HKCU\Software\Classes\MarkdownPreview.md", "/ve", "/d", "Markdown Document", "/f"])?;
        run_reg(&["add", r"HKCU\Software\Classes\MarkdownPreview.md\DefaultIcon", "/ve", "/d", &icon_val, "/f"])?;
        run_reg(&["add", r"HKCU\Software\Classes\MarkdownPreview.md\shell\open\command", "/ve", "/d", &cmd_val, "/f"])?;

        // 2. Register in OpenWithProgids for .md and .markdown
        for ext in [".md", ".markdown"] {
            let key = format!(r"HKCU\Software\Classes\{ext}\OpenWithProgids");
            run_reg(&["add", &key, "/v", prog_id, "/t", "REG_SZ", "/d", "", "/f"])?;
        }

        // 3. Register application capabilities so it shows in Windows Default Apps
        run_reg(&["add", r"HKCU\Software\MarkdownPreview\Capabilities", "/v", "ApplicationName", "/d", "Markdown Preview", "/f"])?;
        run_reg(&["add", r"HKCU\Software\MarkdownPreview\Capabilities", "/v", "ApplicationDescription", "/d", "Reader Markdown nativo veloce in Rust", "/f"])?;
        run_reg(&["add", r"HKCU\Software\MarkdownPreview\Capabilities\FileAssociations", "/v", ".md", "/d", prog_id, "/f"])?;
        run_reg(&["add", r"HKCU\Software\MarkdownPreview\Capabilities\FileAssociations", "/v", ".markdown", "/d", prog_id, "/f"])?;
        run_reg(&["add", r"HKCU\Software\RegisteredApplications", "/v", "MarkdownPreview", "/d", r"Software\MarkdownPreview\Capabilities", "/f"])?;

        // 4. Refresh Explorer icons/associations
        let _ = Command::new("ie4uinit.exe")
            .arg("-show")
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        // 5. Open Windows Default Apps (Windows 10/11 blocks silent UserChoice overrides)
        let uri = "ms-settings:defaultapps?registeredAppUser=MarkdownPreview";
        if open::that(uri).is_err() {
            let _ = open::that("ms-settings:defaultapps");
        }

        Ok("App registrata! Nelle Impostazioni di Windows appena aperte clicca \"Imposta predefinito\" (oppure tasto destro su un .md -> Apri con).".to_string())
    }

    #[cfg(target_os = "linux")]
    {
        use std::fs;
        use std::process::Command;

        let home = std::env::var_os("HOME").ok_or("Variabile HOME non trovata")?;
        let apps_dir = std::path::PathBuf::from(home).join(".local/share/applications");
        fs::create_dir_all(&apps_dir).map_err(|e| format!("Errore creazione cartella: {e}"))?;
        let desktop_path = apps_dir.join("markdown-preview.desktop");
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=Markdown Preview\nExec=\"{exe_str}\" %f\nMimeType=text/markdown;text/x-markdown;\nCategories=Utility;TextEditor;\nTerminal=false\n"
        );
        fs::write(&desktop_path, content).map_err(|e| format!("Errore scrittura .desktop: {e}"))?;

        let status = Command::new("xdg-mime")
            .args(["default", "markdown-preview.desktop", "text/markdown", "text/x-markdown"])
            .status()
            .map_err(|e| format!("Errore esecuzione xdg-mime: {e}"))?;
        if status.success() {
            Ok("Markdown Preview impostato come predefinito per i file .md.".to_string())
        } else {
            Err("File .desktop creato, ma xdg-mime non ha confermato l'associazione.".to_string())
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = exe_str;
        Ok("Su macOS fai tasto destro su un file .md -> Ottieni informazioni -> Apri con -> Markdown Preview -> Modifica tutto.".to_string())
    }
}

fn strip_verbatim(s: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return stripped.to_string();
        }
    }
    s.to_string()
}
