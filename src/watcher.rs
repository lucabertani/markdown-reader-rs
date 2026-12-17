use egui::Context;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub struct FileWatcher {
    _watcher: Option<RecommendedWatcher>,
    rx: Receiver<()>,
    watched_path: Option<PathBuf>,
    last_reload: Instant,
}

impl FileWatcher {
    pub fn new() -> Self {
        let (_tx, rx) = mpsc::channel();
        Self {
            _watcher: None,
            rx,
            watched_path: None,
            last_reload: Instant::now(),
        }
    }

    pub fn watch(&mut self, path: &Path, ctx: &Context) {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if self.watched_path.as_ref() == Some(&canonical) {
            return;
        }
        let Some(parent) = canonical.parent() else {
            return;
        };
        let target_name = canonical.file_name().map(|n| n.to_os_string());
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();

        let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                return;
            };
            let relevant = matches!(
                event.kind,
                EventKind::Modify(_) | EventKind::Create(_) | EventKind::Any
            );
            if !relevant {
                return;
            }
            let matches_file = event.paths.iter().any(|p| {
                p.file_name()
                    .is_some_and(|n| target_name.as_deref() == Some(n))
            });
            if matches_file {
                let _ = tx.send(());
                ctx_clone.request_repaint();
            }
        });

        match watcher {
            Ok(mut w) => {
                if w.watch(parent, RecursiveMode::NonRecursive).is_ok() {
                    self._watcher = Some(w);
                    self.rx = rx;
                    self.watched_path = Some(canonical);
                    self.last_reload = Instant::now();
                }
            }
            Err(_) => {
                self._watcher = None;
                self.watched_path = None;
            }
        }
    }

    pub fn poll_changed(&mut self) -> bool {
        let mut saw_event = false;
        while self.rx.try_recv().is_ok() {
            saw_event = true;
        }
        if saw_event && self.last_reload.elapsed() >= Duration::from_millis(180) {
            self.last_reload = Instant::now();
            true
        } else {
            false
        }
    }
}
