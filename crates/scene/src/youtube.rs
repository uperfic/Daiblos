//! Pure YouTube URL validation, quality selection, folder slugging, and safe external
//! `yt-dlp` / `ffmpeg` binary discovery (never bundled or auto-downloaded).

use std::env;
use std::path::{Component, Path, PathBuf};

/// Supported online media providers for `yt-dlp`-backed import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSource {
    /// YouTube (`youtube.com`, `youtu.be`).
    YouTube,
    /// Bilibili (`bilibili.com`, `b23.tv`).
    Bilibili,
}

impl MediaSource {
    /// Stable lowercase slug persisted in `stream.json` and `project.json`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::YouTube => "youtube",
            Self::Bilibili => "bilibili",
        }
    }

    /// Human-readable provider name used in titles, tags, and messages.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Bilibili => "Bilibili",
        }
    }
}

/// Strict YouTube/Bilibili media identifier and reconstructed canonical URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedYouTubeUrl {
    /// Detected media provider.
    pub source: MediaSource,
    /// Case-sensitive provider media ID (11-char YouTube ID, Bilibili BV/av/ep/ss ID, or
    /// b23.tv short code).
    pub video_id: String,
    /// Reconstructed canonical URL (`https://www.youtube.com/watch?v=<id>`,
    /// `https://www.bilibili.com/video/<id>`, or `https://b23.tv/<id>`).
    ///
    /// Raw user input is discarded after ID extraction so arbitrary hosts, query payloads,
    /// or CLI flags can never reach `yt-dlp`.
    pub canonical_url: String,
    /// NTFS-safe, lowercase folder slug (`yt-<id_lower>-<hash8>` or `bl-<id_lower>-<hash8>`)
    /// preventing case-folding collisions on Windows for distinct IDs.
    pub folder_slug: String,
}

/// Supported target maximum vertical resolutions for YouTube video downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YouTubeQuality {
    /// Up to 720p (`1280x720`).
    P720,
    /// Up to 1080p (`1920x1080`, default).
    #[default]
    P1080,
    /// Up to 1440p (`2560x1440`).
    P1440,
    /// Up to 2160p / 4K (`3840x2160`).
    P2160,
}

impl YouTubeQuality {
    /// Parses a UI/IPC quality string (`"720p"`, `"1080p"`, `"1440p"`, `"2160p"`, `"4k"`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "720" | "720p" | "hd" => Some(Self::P720),
            "1080" | "1080p" | "fhd" => Some(Self::P1080),
            "1440" | "1440p" | "qhd" | "2k" => Some(Self::P1440),
            "2160" | "2160p" | "4k" | "uhd" => Some(Self::P2160),
            _ => None,
        }
    }

    /// Returns the maximum vertical pixel height for this tier.
    #[must_use]
    pub const fn max_height(self) -> u32 {
        match self {
            Self::P720 => 720,
            Self::P1080 => 1080,
            Self::P1440 => 1440,
            Self::P2160 => 2160,
        }
    }

    /// Returns the canonical UI label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::P720 => "720p",
            Self::P1080 => "1080p",
            Self::P1440 => "1440p",
            Self::P2160 => "4K",
        }
    }

    /// Builds a typed `yt-dlp -f` format selector (never accepts raw user strings).
    ///
    /// Returns `(selector, audio_fallback_without_ffmpeg)`.
    #[must_use]
    pub fn ytdlp_format_selector(self, include_audio: bool, has_ffmpeg: bool) -> (String, bool) {
        let h = self.max_height();
        if !include_audio {
            if h > 1080 {
                // YouTube does not encode H.264 (`avc1`) above 1080p; do not put `avc1` ahead
                // of VP9/AV1 or 1440p/4K silently downgrades to 1080p.
                return (
                    format!("bv*[height<={h}][vcodec!^=av01]/bv*[height<={h}]/b[height<={h}]"),
                    false,
                );
            }
            // Silent video-only background at <=1080p: prefers H.264/MP4 for universal hardware
            // decoding and requires zero ffmpeg merging.
            return (
                format!(
                    "bv*[height<={h}][ext=mp4][vcodec^=avc1]/bv*[height<={h}][ext=mp4]/bv*[height<={h}]/b[height<={h}]"
                ),
                false,
            );
        }
        if has_ffmpeg {
            if h > 1080 {
                return (
                    format!(
                        "bv*[height<={h}][vcodec!^=av01]+ba[ext=m4a]/bv*[height<={h}][vcodec!^=av01]+ba/bv*[height<={h}]+ba/b[height<={h}]"
                    ),
                    false,
                );
            }
            return (
                format!(
                    "bv*[height<={h}][ext=mp4][vcodec^=avc1]+ba[ext=m4a]/bv*[height<={h}][ext=mp4]+ba[ext=m4a]/b[height<={h}][ext=mp4]/bv*[height<={h}]+ba/b[height<={h}]"
                ),
                false,
            );
        }
        // Without external ffmpeg, yt-dlp can only save pre-muxed single-file streams.
        (format!("b[height<={h}][ext=mp4]/b[height<={h}]/b"), true)
    }
}

/// Strictly validates a user-supplied YouTube or Bilibili URL, extracts its media ID,
/// and returns a reconstructed canonical URL safe to pass after `--` to `yt-dlp`.
///
/// Rejects non-HTTPS schemes, unsupported hosts, userinfo (`@`), custom ports, backslashes,
/// control characters, playlists without a video ID, local paths, and flag-like strings.
pub fn parse_and_validate_youtube_url(raw: &str) -> Result<ValidatedYouTubeUrl, String> {
    if raw.bytes().any(|b| b < 0x20 || b == 0x7F || b == b'\\') {
        return Err("URL contains invalid characters.".to_string());
    }
    let trimmed = raw.trim_matches(' ');
    if trimmed.is_empty() {
        return Err("Paste a YouTube or Bilibili video URL first.".to_string());
    }
    if trimmed.len() > 2048 {
        return Err("URL is too long.".to_string());
    }
    if trimmed.starts_with('-') {
        return Err("Invalid URL (must start with https://).".to_string());
    }
    if trimmed.bytes().any(|b| b == b' ') {
        return Err("URL contains invalid characters.".to_string());
    }

    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| "Only https:// YouTube or Bilibili URLs are supported.".to_string())?;

    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let after_auth = &rest[authority_end..];

    if authority.is_empty() || authority.contains('@') || authority.contains(':') {
        return Err("Invalid media URL host.".to_string());
    }

    let host = authority.to_ascii_lowercase();
    let without_frag = after_auth.split('#').next().unwrap_or("");
    let (path, query) = match without_frag.find('?') {
        Some(idx) => (&without_frag[..idx], &without_frag[idx + 1..]),
        None => (without_frag, ""),
    };

    let is_bilibili_short_host = matches!(host.as_str(), "b23.tv" | "www.b23.tv");
    let is_bilibili_host = matches!(
        host.as_str(),
        "bilibili.com" | "www.bilibili.com" | "m.bilibili.com"
    );
    if is_bilibili_short_host || is_bilibili_host {
        return parse_bilibili_url(is_bilibili_short_host, path);
    }

    let is_short_host = host == "youtu.be";
    let is_youtube_host = matches!(
        host.as_str(),
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "www.youtube-nocookie.com"
    );
    if !is_short_host && !is_youtube_host {
        return Err(
            "Unsupported host. Paste a link from youtube.com, youtu.be, bilibili.com, or b23.tv."
                .to_string(),
        );
    }

    let video_id = if is_short_host {
        let seg = path.trim_start_matches('/').split('/').next().unwrap_or("");
        if seg.is_empty() {
            return Err("Missing video ID in youtu.be URL.".to_string());
        }
        seg.to_string()
    } else if path == "/watch" || path == "/watch/" {
        extract_single_v_param(query)?
    } else if let Some(seg) = path
        .strip_prefix("/shorts/")
        .or_else(|| path.strip_prefix("/embed/"))
        .or_else(|| path.strip_prefix("/live/"))
    {
        let id = seg.split('/').next().unwrap_or("");
        if id.is_empty() {
            return Err("Missing video ID in YouTube URL.".to_string());
        }
        id.to_string()
    } else if path == "/playlist" {
        return Err("Playlists are not supported. Paste a single YouTube video URL.".to_string());
    } else {
        return Err(
            "Unsupported YouTube link format. Paste a video watch, shorts, live, or youtu.be link."
                .to_string(),
        );
    };

    if !is_valid_video_id(&video_id) {
        return Err("Invalid YouTube video ID (expected 11 characters).".to_string());
    }

    let canonical_url = format!("https://www.youtube.com/watch?v={video_id}");
    let folder_slug = build_youtube_folder_slug(&video_id);
    Ok(ValidatedYouTubeUrl {
        source: MediaSource::YouTube,
        video_id,
        canonical_url,
        folder_slug,
    })
}

fn parse_bilibili_url(is_short_host: bool, path: &str) -> Result<ValidatedYouTubeUrl, String> {
    if is_short_host {
        let seg = path.trim_matches('/').split('/').next().unwrap_or("");
        if seg.is_empty() {
            return Err("Missing video ID in b23.tv URL.".to_string());
        }
        if !(4..=24).contains(&seg.len())
            || !seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err("Invalid b23.tv short link.".to_string());
        }
        let video_id = seg.to_string();
        let canonical_url = format!("https://b23.tv/{video_id}");
        let folder_slug = build_bilibili_folder_slug(&video_id);
        return Ok(ValidatedYouTubeUrl {
            source: MediaSource::Bilibili,
            video_id,
            canonical_url,
            folder_slug,
        });
    }

    let mut segs = path.trim_matches('/').split('/');
    let first = segs.next().unwrap_or("");
    let second = segs.next().unwrap_or("");
    let (video_id, canonical_url) = if first == "video" {
        if second.starts_with("BV") && second.len() == 12 {
            if !second.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err("Invalid Bilibili BV video ID.".to_string());
            }
            let id = second.to_string();
            let url = format!("https://www.bilibili.com/video/{id}");
            (id, url)
        } else if second.is_ascii()
            && second.len() > 2
            && second[..2].eq_ignore_ascii_case("av")
            && second[2..].bytes().all(|b| b.is_ascii_digit())
            && second.len() <= 17
        {
            let id = format!("av{}", &second[2..]);
            let url = format!("https://www.bilibili.com/video/{id}");
            (id, url)
        } else {
            return Err("Invalid Bilibili video ID (expected BV... or av...).".to_string());
        }
    } else if first == "bangumi" && second == "play" {
        let third = segs.next().unwrap_or("");
        let is_ep = third.is_ascii()
            && third.len() > 2
            && third[..2].eq_ignore_ascii_case("ep")
            && third[2..].bytes().all(|b| b.is_ascii_digit())
            && third.len() <= 17;
        let is_ss = third.is_ascii()
            && third.len() > 2
            && third[..2].eq_ignore_ascii_case("ss")
            && third[2..].bytes().all(|b| b.is_ascii_digit())
            && third.len() <= 17;
        if !is_ep && !is_ss {
            return Err("Invalid Bilibili bangumi ID (expected ep... or ss...).".to_string());
        }
        let id = format!("{}{}", third[..2].to_ascii_lowercase(), &third[2..]);
        let url = format!("https://www.bilibili.com/bangumi/play/{id}");
        (id, url)
    } else {
        return Err(
            "Unsupported Bilibili link format. Paste a /video/BV..., /video/av..., or bangumi link."
                .to_string(),
        );
    };

    let folder_slug = build_bilibili_folder_slug(&video_id);
    Ok(ValidatedYouTubeUrl {
        source: MediaSource::Bilibili,
        video_id,
        canonical_url,
        folder_slug,
    })
}

/// Returns `true` when `id` is exactly 11 ASCII base64url characters (`[A-Za-z0-9_-]{11}`).
#[must_use]
pub fn is_valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Computes an NTFS case-collision-safe folder slug for a validated YouTube ID.
#[must_use]
pub fn build_youtube_folder_slug(video_id: &str) -> String {
    format!(
        "yt-{}-{}",
        video_id.to_ascii_lowercase(),
        fnv1a_hex8(video_id)
    )
}

/// Computes an NTFS case-collision-safe folder slug for a validated Bilibili ID.
#[must_use]
pub fn build_bilibili_folder_slug(video_id: &str) -> String {
    format!(
        "bl-{}-{}",
        video_id.to_ascii_lowercase(),
        fnv1a_hex8(video_id)
    )
}

fn fnv1a_hex8(value: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for b in value.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

fn extract_single_v_param(query: &str) -> Result<String, String> {
    let mut found: Option<String> = None;
    for pair in query.split('&') {
        if let Some(val) = pair.strip_prefix("v=") {
            if found.is_some() {
                return Err("YouTube URL contains multiple video IDs.".to_string());
            }
            found = Some(val.to_string());
        }
    }
    found.ok_or_else(|| "Missing `v=` video ID in YouTube watch URL.".to_string())
}

/// Safely locates an externally installed `yt-dlp` binary without relying on CWD or bundling.
///
/// Lookup order:
/// 1. `DAIBLOS_YTDLP_PATH` (must be absolute, non-UNC, and exist as a file)
/// 2. `<exe_dir>\bin\yt-dlp.exe` and `<exe_dir>\yt-dlp.exe`
/// 3. Absolute directories listed in `PATH` (skipping empty, `.`, relative, and CWD entries)
#[must_use]
pub fn find_external_ytdlp() -> Option<PathBuf> {
    find_external_tool(
        Some("DAIBLOS_YTDLP_PATH"),
        &["yt-dlp.exe", "yt-dlp"],
        &["yt-dlp.yt-dlp_"],
        env::current_exe().ok().as_deref(),
        env::var_os("PATH").as_deref(),
    )
}

/// Safely locates an optional external `ffmpeg` binary (used only to merge high-res video+audio).
#[must_use]
pub fn find_external_ffmpeg() -> Option<PathBuf> {
    find_external_tool(
        None,
        &["ffmpeg.exe", "ffmpeg"],
        &["Gyan.FFmpeg_"],
        env::current_exe().ok().as_deref(),
        env::var_os("PATH").as_deref(),
    )
}

fn is_safe_absolute_local_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let s = path.to_string_lossy();
    // Reject UNC network paths (`\\server\share`) and extended device paths other than local
    // drive-letter verbatim paths (`\\?\C:\...`).
    if s.starts_with(r"\\") {
        let Some(rest) = s.strip_prefix(r"\\?\") else {
            return false;
        };
        let bytes = rest.as_bytes();
        let is_drive_verbatim = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\';
        if !is_drive_verbatim {
            return false;
        }
    }
    !path.components().any(|c| matches!(c, Component::ParentDir))
}

fn find_external_tool(
    env_override: Option<&str>,
    names: &[&str],
    winget_prefixes: &[&str],
    exe_path: Option<&Path>,
    path_var: Option<&std::ffi::OsStr>,
) -> Option<PathBuf> {
    if let Some(var) = env_override
        && let Some(raw) = env::var_os(var)
        && !raw.is_empty()
    {
        let p = PathBuf::from(raw);
        if is_safe_absolute_local_path(&p) && p.is_file() {
            return Some(p);
        }
        return None;
    }

    if let Some(exe_dir) = exe_path.and_then(Path::parent) {
        for sub in ["bin", ""] {
            let base = if sub.is_empty() {
                exe_dir.to_path_buf()
            } else {
                exe_dir.join(sub)
            };
            for name in names {
                let candidate = base.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let cwd_norm = env::current_dir()
        .ok()
        .map(|d| d.to_string_lossy().to_ascii_lowercase());

    if let Some(raw_path) = path_var {
        for dir in env::split_paths(raw_path) {
            if dir.as_os_str().is_empty() || dir.as_os_str() == "." || !dir.is_absolute() {
                continue;
            }
            if !is_safe_absolute_local_path(&dir) {
                continue;
            }
            if let Some(ref cwd) = cwd_norm
                && dir.to_string_lossy().to_ascii_lowercase() == *cwd
            {
                continue;
            }
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    // `pipx` / `pip --user` install here; autostarted sessions may not have it on `PATH`.
    #[cfg(target_os = "linux")]
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        for name in names {
            let candidate = home.join(".local/bin").join(name);
            if is_safe_absolute_local_path(&candidate) && candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // Fallback for freshly WinGet-installed tools before the parent process inherits the new PATH.
    if let Some(local_appdata) = env::var_os("LOCALAPPDATA") {
        let winget_root = PathBuf::from(local_appdata)
            .join("Microsoft")
            .join("WinGet");
        let links_dir = winget_root.join("Links");
        for name in names {
            let link = links_dir.join(name);
            if link.is_file() {
                return Some(link);
            }
        }
        let pkgs_dir = winget_root.join("Packages");
        if let Ok(entries) = std::fs::read_dir(&pkgs_dir) {
            for entry in entries.flatten() {
                let dir_name = entry.file_name();
                let dir_name = dir_name.to_string_lossy();
                if !winget_prefixes.iter().any(|p| dir_name.starts_with(p)) {
                    continue;
                }
                let pkg_path = entry.path();
                for name in names {
                    let direct = pkg_path.join(name);
                    if direct.is_file() {
                        return Some(direct);
                    }
                    let bin_sub = pkg_path.join("bin").join(name);
                    if bin_sub.is_file() {
                        return Some(bin_sub);
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_standard_youtube_url_forms() {
        let watch =
            parse_and_validate_youtube_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s")
                .expect("watch url");
        assert_eq!(watch.video_id, "dQw4w9WgXcQ");
        assert_eq!(
            watch.canonical_url,
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );

        let short = parse_and_validate_youtube_url("https://youtu.be/dQw4w9WgXcQ?si=abc")
            .expect("youtu.be url");
        assert_eq!(short.video_id, "dQw4w9WgXcQ");

        let shorts = parse_and_validate_youtube_url("https://m.youtube.com/shorts/AbC_123-xyZ")
            .expect("shorts url");
        assert_eq!(shorts.video_id, "AbC_123-xyZ");

        let live = parse_and_validate_youtube_url("https://youtube.com/live/jfKfPfyJRdk")
            .expect("live url");
        assert_eq!(live.video_id, "jfKfPfyJRdk");

        let music = parse_and_validate_youtube_url("https://music.youtube.com/watch?v=jfKfPfyJRdk")
            .expect("music url");
        assert_eq!(music.video_id, "jfKfPfyJRdk");
    }

    #[test]
    fn rejects_unsafe_or_non_youtube_urls() {
        for bad in [
            "",
            "--exec=calc.exe",
            "http://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "file:///C:/Windows/win.ini",
            "ytsearch:lofi",
            "https://evil.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com.evil.com/watch?v=dQw4w9WgXcQ",
            "https://user:pass@youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com:8443/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com\\@evil.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/playlist?list=PL123",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&v=jfKfPfyJRdk",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ\r\n",
        ] {
            assert!(
                parse_and_validate_youtube_url(bad).is_err(),
                "expected rejection for `{bad}`"
            );
        }
    }

    #[test]
    fn folder_slug_avoids_ntfs_case_collisions() {
        let a = build_youtube_folder_slug("AbCdEfGhIjK");
        let b = build_youtube_folder_slug("abcdefghijk");
        assert_ne!(a, b);
        assert!(a.starts_with("yt-abcdefghijk-"));
        assert!(b.starts_with("yt-abcdefghijk-"));
    }

    #[test]
    fn builds_expected_format_selectors() {
        let (silent, fb_s) = YouTubeQuality::P1080.ytdlp_format_selector(false, false);
        assert!(silent.contains("bv*[height<=1080]"));
        assert!(!silent.contains("+ba"));
        assert!(!fb_s);

        let (muxed, fb_m) = YouTubeQuality::P2160.ytdlp_format_selector(true, true);
        assert!(muxed.starts_with("bv*[height<=2160][vcodec!^=av01]+ba[ext=m4a]"));
        assert!(!muxed.contains("[vcodec^=avc1]"));
        assert!(!fb_m);

        let (muxed_1080, fb_m1080) = YouTubeQuality::P1080.ytdlp_format_selector(true, true);
        assert!(muxed_1080.contains("[vcodec^=avc1]+ba[ext=m4a]"));
        assert!(!fb_m1080);

        let (silent_4k, fb_s4k) = YouTubeQuality::P2160.ytdlp_format_selector(false, false);
        assert!(silent_4k.starts_with("bv*[height<=2160][vcodec!^=av01]"));
        assert!(!silent_4k.contains("[vcodec^=avc1]"));
        assert!(!fb_s4k);

        let (nof, fb_n) = YouTubeQuality::P1080.ytdlp_format_selector(true, false);
        assert!(nof.starts_with("b[height<=1080]"));
        assert!(fb_n);
    }

    #[test]
    fn rejects_unc_and_device_paths_for_external_tools() {
        assert!(!is_safe_absolute_local_path(Path::new(
            r"\\server\share\yt-dlp.exe"
        )));
        assert!(!is_safe_absolute_local_path(Path::new(
            r"\\?\UNC\server\share\yt-dlp.exe"
        )));
        assert!(!is_safe_absolute_local_path(Path::new(
            r"\\?\unc\server\share\yt-dlp.exe"
        )));
        assert!(!is_safe_absolute_local_path(Path::new(
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\yt-dlp.exe"
        )));
        #[cfg(windows)]
        {
            assert!(is_safe_absolute_local_path(Path::new(
                r"C:\Tools\yt-dlp.exe"
            )));
            assert!(is_safe_absolute_local_path(Path::new(
                r"\\?\C:\Tools\yt-dlp.exe"
            )));
        }
        #[cfg(not(windows))]
        {
            assert!(is_safe_absolute_local_path(Path::new("/usr/bin/yt-dlp")));
            assert!(!is_safe_absolute_local_path(Path::new(
                "/usr/bin/../bin/yt-dlp"
            )));
        }
    }

    #[test]
    fn validates_bilibili_url_forms() {
        let bv = parse_and_validate_youtube_url(
            "https://www.bilibili.com/video/BV1GJ411x7h7/?spm_id_from=333.999",
        )
        .expect("bv url");
        assert_eq!(bv.source, MediaSource::Bilibili);
        assert_eq!(bv.video_id, "BV1GJ411x7h7");
        assert_eq!(
            bv.canonical_url,
            "https://www.bilibili.com/video/BV1GJ411x7h7"
        );
        assert!(bv.folder_slug.starts_with("bl-bv1gj411x7h7-"));

        let av = parse_and_validate_youtube_url("https://m.bilibili.com/video/av170001")
            .expect("av url");
        assert_eq!(av.video_id, "av170001");
        assert_eq!(av.canonical_url, "https://www.bilibili.com/video/av170001");

        let ep = parse_and_validate_youtube_url(
            "https://www.bilibili.com/bangumi/play/ep123456?from=search",
        )
        .expect("bangumi ep url");
        assert_eq!(ep.video_id, "ep123456");
        assert_eq!(
            ep.canonical_url,
            "https://www.bilibili.com/bangumi/play/ep123456"
        );

        let short =
            parse_and_validate_youtube_url("https://b23.tv/BV1GJ411x7h7").expect("b23 short url");
        assert_eq!(short.video_id, "BV1GJ411x7h7");
        assert_eq!(short.canonical_url, "https://b23.tv/BV1GJ411x7h7");

        for bad in [
            "https://www.bilibili.com/",
            "https://www.bilibili.com/video/",
            "https://www.bilibili.com/video/BVshort",
            "https://www.bilibili.com/video/av12x",
            "https://www.bilibili.com/bangumi/play/xx1",
            "https://b23.tv/",
            "https://b23.tv/a",
            "https://b23.tv/bad/code/extra",
            "https://evil-bilibili.com/video/BV1GJ411x7h7",
            "https://www.bilibili.com.evil.com/video/BV1GJ411x7h7",
            "https://user@www.bilibili.com/video/BV1GJ411x7h7",
            "http://www.bilibili.com/video/BV1GJ411x7h7",
        ] {
            assert!(
                parse_and_validate_youtube_url(bad).is_err(),
                "expected rejection for `{bad}`"
            );
        }
    }

    #[test]
    fn bilibili_folder_slug_avoids_ntfs_case_collisions() {
        let a = build_bilibili_folder_slug("BV1GJ411x7h7");
        let b = build_bilibili_folder_slug("bv1gj411x7h7");
        assert_ne!(a, b);
        assert!(a.starts_with("bl-bv1gj411x7h7-"));
    }

    #[test]
    fn quality_parser_handles_labels() {
        assert_eq!(YouTubeQuality::parse("720p"), Some(YouTubeQuality::P720));
        assert_eq!(YouTubeQuality::parse("1080p"), Some(YouTubeQuality::P1080));
        assert_eq!(YouTubeQuality::parse("1440p"), Some(YouTubeQuality::P1440));
        assert_eq!(YouTubeQuality::parse("4K"), Some(YouTubeQuality::P2160));
        assert_eq!(YouTubeQuality::parse("2160p"), Some(YouTubeQuality::P2160));
        assert_eq!(YouTubeQuality::parse("best"), None);
    }
}
