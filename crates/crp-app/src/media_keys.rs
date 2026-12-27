use crossbeam_channel::{Receiver, unbounded};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKeyAction {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
}

/// Cross-platform OS media-key bridge (Windows SMTC, macOS Now Playing, Linux MPRIS).
pub struct MediaKeysBridge {
    controls: Option<MediaControls>,
    rx: Receiver<MediaKeyAction>,
}

impl MediaKeysBridge {
    pub fn new(enabled: bool, hwnd: Option<*mut std::ffi::c_void>) -> Self {
        let (tx, rx) = unbounded::<MediaKeyAction>();
        if !enabled {
            return Self { controls: None, rx };
        }

        let config = PlatformConfig {
            dbus_name: "cassette_retro_player",
            display_name: "Cassette Retro Player",
            hwnd,
        };

        let controls = match MediaControls::new(config) {
            Ok(mut ctrl) => {
                let attach_res = ctrl.attach(move |ev: MediaControlEvent| {
                    let mapped = match ev {
                        MediaControlEvent::Play => Some(MediaKeyAction::Play),
                        MediaControlEvent::Pause => Some(MediaKeyAction::Pause),
                        MediaControlEvent::Toggle => Some(MediaKeyAction::Toggle),
                        MediaControlEvent::Stop => Some(MediaKeyAction::Stop),
                        MediaControlEvent::Next => Some(MediaKeyAction::Next),
                        MediaControlEvent::Previous => Some(MediaKeyAction::Previous),
                        _ => None,
                    };
                    if let Some(a) = mapped {
                        let _ = tx.send(a);
                    }
                });
                if let Err(e) = attach_res {
                    tracing::warn!("Could not attach media keys: {e:?}");
                    None
                } else {
                    Some(ctrl)
                }
            }
            Err(e) => {
                tracing::debug!("MediaControls unavailable: {e:?}");
                None
            }
        };

        Self { controls, rx }
    }

    pub fn drain_actions(&self) -> Vec<MediaKeyAction> {
        let mut out = Vec::new();
        while let Ok(a) = self.rx.try_recv() {
            out.push(a);
        }
        out
    }

    pub fn set_metadata(&mut self, title: &str, artist: &str, album: &str, duration_secs: Option<f64>) {
        let Some(ctrl) = self.controls.as_mut() else {
            return;
        };
        let _ = ctrl.set_metadata(MediaMetadata {
            title: Some(title),
            artist: if artist.is_empty() { None } else { Some(artist) },
            album: if album.is_empty() { None } else { Some(album) },
            duration: duration_secs.map(std::time::Duration::from_secs_f64),
            cover_url: None,
        });
    }

    pub fn set_playback(&mut self, playing: bool, paused: bool) {
        let Some(ctrl) = self.controls.as_mut() else {
            return;
        };
        let state = if playing && !paused {
            MediaPlayback::Playing { progress: None }
        } else if playing && paused {
            MediaPlayback::Paused { progress: None }
        } else {
            MediaPlayback::Stopped
        };
        let _ = ctrl.set_playback(state);
    }
}
