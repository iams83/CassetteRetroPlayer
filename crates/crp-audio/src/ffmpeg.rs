use crp_core::model::{BLANK_FRAME_SECONDS, FRAME_SAMPLES, TrackMetadata};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::OnceLock;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static FFMPEG_BIN: OnceLock<Option<PathBuf>> = OnceLock::new();
static FFPROBE_BIN: OnceLock<Option<PathBuf>> = OnceLock::new();

fn new_hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn find_tool(env_var: &str, default_name: &str) -> Option<PathBuf> {
    if let Ok(custom) = std::env::var(env_var) {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    let candidate = PathBuf::from(default_name);
    let ok = new_hidden_command(&candidate)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(candidate)
}

pub fn ffmpeg_path() -> Option<&'static Path> {
    FFMPEG_BIN
        .get_or_init(|| find_tool("CASSETTE_FFMPEG", "ffmpeg"))
        .as_deref()
}

pub fn ffprobe_path() -> Option<&'static Path> {
    FFPROBE_BIN
        .get_or_init(|| find_tool("CASSETTE_FFPROBE", "ffprobe"))
        .as_deref()
}

/// Probes metadata & duration via `ffprobe` for codecs not natively handled by `lofty`/`symphonia`
/// (e.g. Opus, WMA, APE, WavPack, Musepack, HE-AAC).
pub fn probe_with_ffprobe(path: &Path) -> Option<TrackMetadata> {
    let ffprobe = ffprobe_path()?;
    let output = new_hidden_command(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "format=duration,bit_rate:format_tags:stream=codec_name,sample_rate,channels,bit_rate,duration:stream_tags",
            "-of",
            "json",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let stream = json.get("streams")?.as_array()?.first()?;
    let format = json.get("format");

    let tag = |key: &str| -> String {
        for container in [
            format.and_then(|f| f.get("tags")),
            stream.get("tags"),
        ] {
            if let Some(obj) = container.and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if k.eq_ignore_ascii_case(key) {
                        if let Some(s) = v.as_str() {
                            let t = s.trim();
                            if !t.is_empty() {
                                return t.to_string();
                            }
                        }
                    }
                }
            }
        }
        String::new()
    };

    let artist = tag("artist");
    let album = tag("album");
    let mut title = tag("title");
    if title.is_empty() {
        title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string();
    }
    let date = {
        let d = tag("date");
        if d.is_empty() { tag("year") } else { d }
    };
    let year = if date.len() >= 4 && date.chars().take(4).all(|c| c.is_ascii_digit()) {
        date[..4].to_string()
    } else {
        String::new()
    };

    let parse_f64 = |v: Option<&serde_json::Value>| -> Option<f64> {
        v.and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
    };

    let duration = parse_f64(format.and_then(|f| f.get("duration")))
        .or_else(|| parse_f64(stream.get("duration")))
        .filter(|d| *d > 0.0)?;

    let src_rate = parse_f64(stream.get("sample_rate"))
        .map(|v| v as u32)
        .unwrap_or(48_000);
    let eff_rate = if src_rate == 44_100 || src_rate == 48_000 {
        src_rate
    } else {
        48_000
    };
    let frame_time = FRAME_SAMPLES as f64 / eff_rate as f64;
    let total_frame_count = ((duration / frame_time.max(BLANK_FRAME_SECONDS * 0.5)).ceil() as u32).max(1);

    let codec = stream
        .get("codec_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bps = parse_f64(stream.get("bit_rate"))
        .or_else(|| parse_f64(format.and_then(|f| f.get("bit_rate"))))
        .unwrap_or(0.0);
    let bitrate = if matches!(codec, "flac" | "alac" | "ape" | "wavpack" | "tta")
        || codec.starts_with("pcm_")
    {
        "Lossless".to_string()
    } else if bps > 0.0 {
        format!("{} Kbps", (bps / 1000.0).round() as u32)
    } else if !codec.is_empty() {
        codec.to_ascii_uppercase()
    } else {
        "AUDIO".to_string()
    };

    let ch = stream.get("channels").and_then(|v| v.as_u64()).unwrap_or(2);
    let channels = match ch {
        1 => "Mono".to_string(),
        2 => "Stereo".to_string(),
        n => format!("{n} channels"),
    };

    Some(TrackMetadata {
        file: path.to_path_buf(),
        artist,
        album,
        year,
        title,
        bitrate,
        channels,
        track_length: duration,
        total_frame_count,
        clip_start_seconds: 0.0,
    })
}

/// Optional `ffmpeg` streaming pipe decoder fallback for codecs outside `symphonia` (Opus, WMA, APE, WavPack, MPC, HE-AAC).
pub struct FfmpegPipeDecoder {
    child: Child,
    stdout: BufReader<ChildStdout>,
    target_rate: u32,
    start_seconds: f64,
    decoded_frames: u64,
    byte_buf: Vec<u8>,
}

impl FfmpegPipeDecoder {
    pub fn open(path: &Path, start_seconds: f64, target_rate: u32) -> Result<Self, String> {
        let ffmpeg = ffmpeg_path()
            .ok_or_else(|| "Unsupported codec and `ffmpeg` is not installed on PATH".to_string())?;
        let mut cmd = new_hidden_command(ffmpeg);
        cmd.args(["-nostdin", "-v", "error"]);
        if start_seconds > 0.05 {
            cmd.arg("-ss").arg(format!("{start_seconds:.3}"));
        }
        cmd.arg("-i")
            .arg(path)
            .args([
                "-vn",
                "-ac",
                "2",
                "-ar",
                &target_rate.to_string(),
                "-f",
                "f32le",
                "-acodec",
                "pcm_f32le",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch ffmpeg for {}: {e}", path.display()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to capture ffmpeg stdout".to_string())?;

        Ok(Self {
            child,
            stdout: BufReader::with_capacity(32 * 1024, stdout),
            target_rate: target_rate.max(1),
            start_seconds: start_seconds.max(0.0),
            decoded_frames: 0,
            byte_buf: vec![0u8; 8192],
        })
    }

    pub fn position_seconds(&self) -> f64 {
        self.start_seconds + self.decoded_frames as f64 / self.target_rate as f64
    }

    pub fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        // Read a multiple of 8 bytes (stereo f32 frame = 2 * 4 bytes)
        let mut filled = 0usize;
        while filled < 8 {
            match self.stdout.read(&mut self.byte_buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let usable = filled - (filled % 8);
        if usable == 0 {
            return Ok(false);
        }
        let frames = usable / 8;
        out.reserve(frames * 2);
        for chunk in self.byte_buf[..usable].chunks_exact(4) {
            out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        self.decoded_frames = self.decoded_frames.saturating_add(frames as u64);
        Ok(true)
    }
}

impl Drop for FfmpegPipeDecoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Optional WAV -> FLAC transcoding via `ffmpeg` when finishing a recording.
pub fn transcode_wav_to_flac(wav_path: &Path) -> Option<PathBuf> {
    let ffmpeg = ffmpeg_path()?;
    let flac_path = wav_path.with_extension("flac");
    let ok = new_hidden_command(ffmpeg)
        .args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(wav_path)
        .args(["-c:a", "flac"])
        .arg(&flac_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok && flac_path.is_file() {
        let _ = std::fs::remove_file(wav_path);
        Some(flac_path)
    } else {
        None
    }
}
