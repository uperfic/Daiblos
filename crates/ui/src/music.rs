//! Built-in music library helpers: media URL validation, `yt-dlp` metadata/audio import, managed
//! music cache paths, and audio response serving with HTTP Range support.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use daiblos_scene::config::MusicTrack;
use daiblos_scene::youtube::{find_external_ytdlp, parse_and_validate_youtube_url};

/// Longest accepted media URL.
const MAX_URL_LEN: usize = 2048;
/// Audio extensions the floating player can decode in WebView2/WebKitGTK.
const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "aac", "ogg", "opus", "webm", "flac", "wav", "weba",
];

/// Returns the managed per-user music cache directory.
#[must_use]
#[cfg(windows)]
pub fn music_cache_dir() -> PathBuf {
    if let Some(root) = daiblos_scene::portable::app_data_dir() {
        return root.join("music");
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("daiblos").join("music")
}

/// Returns the managed per-user music cache directory (XDG cache on Linux).
#[must_use]
#[cfg(target_os = "linux")]
pub fn music_cache_dir() -> PathBuf {
    let base = daiblos_scene::linux_paths::cache_home().unwrap_or_else(std::env::temp_dir);
    base.join("daiblos").join("music")
}

/// Returns the absolute audio path for a track stored in [`music_cache_dir`].
#[must_use]
pub fn track_audio_path(track: &MusicTrack) -> PathBuf {
    music_cache_dir().join(&track.file_name)
}

/// Deterministic 16-hex-digit FNV-1a identifier for a canonical media URL.
#[must_use]
pub fn stable_track_id(canonical_url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in canonical_url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("m{hash:016x}")
}

/// Validated media origin ready for `yt-dlp`.
#[derive(Debug, Clone)]
pub struct ResolvedMediaUrl {
    /// Canonical URL passed to `yt-dlp` after `--`.
    pub canonical_url: String,
    /// Human-readable source label stored on the track.
    pub source: String,
    /// Whether the URL belongs to a provider with a restricted extractor allow-list.
    pub known_provider: bool,
}

/// Validates a user-pasted music URL (Bilibili/YouTube via the shared validator, or any other
/// public http/https media page).
pub fn resolve_music_url(raw: &str) -> Result<ResolvedMediaUrl, String> {
    let url = raw.trim();
    if url.is_empty() {
        return Err("Enter a music URL.".to_string());
    }
    if url.len() > MAX_URL_LEN {
        return Err("The URL is too long.".to_string());
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) || url.contains('\\') {
        return Err("The URL contains invalid characters.".to_string());
    }
    if let Ok(validated) = parse_and_validate_youtube_url(url) {
        return Ok(ResolvedMediaUrl {
            canonical_url: validated.canonical_url,
            source: validated.source.display_name().to_string(),
            known_provider: true,
        });
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| "Only http(s) media URLs are supported.".to_string())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(stripped) = host_port.strip_prefix('[') {
        stripped
            .split(']')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    } else {
        host_port
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    if host.is_empty()
        || host == "localhost"
        || host == "::1"
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || host.starts_with("0.")
        || host.ends_with(".local")
    {
        return Err("This URL host is not allowed.".to_string());
    }
    let host_ok = host.contains('.')
        || host
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.');
    if !host_ok {
        return Err("The URL host is invalid.".to_string());
    }
    Ok(ResolvedMediaUrl {
        canonical_url: url.to_string(),
        source: host,
        known_provider: false,
    })
}

/// Builds a hardened `yt-dlp` command with hidden console on Windows.
fn ytdlp_command(ytdlp: &Path, allow_providers: bool) -> Command {
    let mut cmd = Command::new(ytdlp);
    for var in ["PYTHONPATH", "PYTHONHOME", "PYTHONSTARTUP"] {
        cmd.env_remove(var);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-exec",
            "--no-playlist",
            "--no-cookies",
            "--no-cache-dir",
            "--no-warnings",
            "--socket-timeout",
            "20",
            "--retries",
            "2",
        ]);
    if allow_providers {
        cmd.args(["--use-extractors", "youtube,bilibili"]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn clean_text(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(180).collect()
    }
}

fn run_metadata(ytdlp: &Path, resolved: &ResolvedMediaUrl) -> Result<(String, String, f64, String), String> {
    let mut cmd = ytdlp_command(ytdlp, resolved.known_provider);
    cmd.args(["--dump-single-json", "--skip-download", "--", &resolved.canonical_url]);
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run yt-dlp: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let line = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp could not read this URL");
        return Err(clean_text(line, "yt-dlp could not read this URL"));
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Invalid metadata from yt-dlp: {e}"))?;
    let title = json
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let artist = json
        .get("artist")
        .or_else(|| json.get("uploader"))
        .or_else(|| json.get("channel"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let duration = json
        .get("duration")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    let source = json
        .get("extractor_key")
        .and_then(serde_json::Value::as_str)
        .map_or_else(|| resolved.source.clone(), |s| clean_text(s, &resolved.source));
    Ok((
        clean_text(title, "Untitled"),
        clean_text(artist, "Unknown artist"),
        duration.max(0.0),
        source,
    ))
}

fn find_downloaded_audio(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            return Some(path);
        }
    }
    None
}

/// Imports (or returns the already cached) music track for a user-pasted URL.
///
/// Network and `yt-dlp` work happen synchronously; call from a background thread.
pub fn import_music_url(raw_url: &str, existing: &[MusicTrack]) -> Result<MusicTrack, String> {
    let resolved = resolve_music_url(raw_url)?;
    let id = stable_track_id(&resolved.canonical_url);
    if let Some(track) = existing.iter().find(|t| t.id == id && track_audio_path(t).is_file()) {
        return Ok(track.clone());
    }
    let ytdlp = find_external_ytdlp()
        .ok_or_else(|| "yt-dlp is required to import online music. Install yt-dlp first.".to_string())?;
    let (title, artist, duration_secs, source) = run_metadata(&ytdlp, &resolved)?;

    let cache_dir = music_cache_dir();
    fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Failed to create music cache directory: {e}"))?;
    let tmp_dir = cache_dir.join(format!(".tmp-{id}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Failed to create music staging directory: {e}"))?;

    let output_template = tmp_dir.join("audio.%(ext)s");
    let mut cmd = ytdlp_command(&ytdlp, resolved.known_provider);
    cmd.args([
        "-f",
        "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio[ext=opus]/bestaudio[ext=ogg]/bestaudio/best",
        "-o",
        &output_template.to_string_lossy(),
        "--",
        &resolved.canonical_url,
    ]);
    let output = cmd.output();
    let cleanup = |tmp: &Path| {
        let _ = fs::remove_dir_all(tmp);
    };
    let output = match output {
        Ok(o) => o,
        Err(e) => {
            cleanup(&tmp_dir);
            return Err(format!("Failed to run yt-dlp: {e}"));
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let line = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp download failed");
        let msg = clean_text(line, "yt-dlp download failed");
        cleanup(&tmp_dir);
        return Err(msg);
    }
    let Some(downloaded) = find_downloaded_audio(&tmp_dir) else {
        cleanup(&tmp_dir);
        return Err("No playable audio stream was downloaded.".to_string());
    };
    let ext = downloaded
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        cleanup(&tmp_dir);
        return Err(format!("Unsupported downloaded audio format: .{ext}"));
    }
    let file_name = format!("{id}.{ext}");
    let final_path = cache_dir.join(&file_name);
    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    if let Err(e) = fs::rename(&downloaded, &final_path) {
        cleanup(&tmp_dir);
        return Err(format!("Failed to store downloaded audio: {e}"));
    }
    cleanup(&tmp_dir);
    Ok(MusicTrack {
        id,
        title,
        artist,
        source,
        origin_url: resolved.canonical_url,
        file_name,
        duration_secs,
    })
}

/// Removes a track's cached audio file (best effort).
pub fn remove_track_file(track: &MusicTrack) {
    let path = track_audio_path(track);
    if path.is_file() {
        let _ = fs::remove_file(path);
    }
}

/// Maps an audio file extension to its MIME type.
#[must_use]
pub fn mime_for_audio(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "mp3" => "audio/mpeg",
        "m4a" | "mp4" => "audio/mp4",
        "aac" => "audio/aac",
        "ogg" => "audio/ogg",
        "opus" => "audio/ogg",
        "weba" => "audio/webm",
        "webm" => "audio/webm",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_known_and_generic_music_urls() {
        let yt = resolve_music_url("https://www.bilibili.com/video/BV1xx411c7mD").unwrap();
        assert_eq!(yt.source, "Bilibili");
        assert!(yt.known_provider);
        let generic = resolve_music_url("https://soundcloud.com/artist/track").unwrap();
        assert_eq!(generic.source, "soundcloud.com");
        assert!(!generic.known_provider);
        assert!(resolve_music_url("http://127.0.0.1/a.mp3").is_err());
        assert!(resolve_music_url("file:///tmp/a.mp3").is_err());
        assert!(resolve_music_url("--exec").is_err());
    }

    #[test]
    fn track_ids_are_stable() {
        let a = stable_track_id("https://example.com/a");
        assert_eq!(a, stable_track_id("https://example.com/a"));
        assert_ne!(a, stable_track_id("https://example.com/b"));
    }
}
