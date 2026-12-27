use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

/// Optional external tape-simulation controller (`band-an` / `band-aus`).
pub struct TapeMachine {
    folder: Option<PathBuf>,
    on: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
}

impl TapeMachine {
    pub fn new(folder: Option<PathBuf>) -> Self {
        let valid = folder.filter(|dir| dir.join("band-an").is_file() && dir.join("band-aus").is_file());
        Self {
            folder: valid,
            on: Arc::new(AtomicBool::new(false)),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_available(&self) -> bool {
        self.folder.is_some()
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }

    pub fn toggle(&self) {
        let Some(dir) = self.folder.clone() else {
            return;
        };
        if self.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let target_on = !self.on.load(Ordering::Relaxed);
        let script = dir.join(if target_on { "band-an" } else { "band-aus" });
        let on_ref = Arc::clone(&self.on);
        let busy_ref = Arc::clone(&self.busy);
        let _ = thread::Builder::new().name("crp-tapemachine".into()).spawn(move || {
            let status = Command::new(&script)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if matches!(status, Ok(s) if s.success()) {
                on_ref.store(target_on, Ordering::Relaxed);
            }
            busy_ref.store(false, Ordering::Release);
        });
    }
}
