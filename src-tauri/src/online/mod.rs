use crate::models::{AlbumSummary, ArtistSummary, OnlineCapabilities, OnlineSearchResults, Track};
use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const AUDIUS_HOST: &str = "https://discoveryprovider.audius.co";

fn build_http() -> Client {
    Client::builder()
        .user_agent("Rustify/0.1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub fn check_capabilities(cache_dir: &Path) -> OnlineCapabilities {
    let yt_dlp_available = command_exists("yt-dlp");
    let ffmpeg_available = command_exists("ffmpeg");
    let (cached_files, cache_size_bytes) = measure_cache(cache_dir);

    OnlineCapabilities {
        yt_dlp_available,
        ffmpeg_available,
        cached_files,
        cache_size_mb: (cache_size_bytes as f64 / (1024.0 * 1024.0) * 100.0).round() / 100.0,
    }
}

pub fn clear_cache(cache_dir: &Path) -> Result<(), String> {
    if cache_dir.exists() {
        for entry in std::fs::read_dir(cache_dir).map_err(|e| e.to_string())? {
            if let Ok(ent) = entry {
                let _ = std::fs::remove_file(ent.path());
            }
        }
    }
    Ok(())
}

fn measure_cache(cache_dir: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    if let Ok(entries) = std::fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    count += 1;
                    bytes += meta.len();
                }
            }
        }
    }
    (count, bytes)
}

fn command_exists(program: &str) -> bool {
    let mut cmd = Command::new(program);
    cmd.arg("--version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

pub async fn get_trending() -> Result<OnlineSearchResults, String> {
    let http = build_http();
    let deezer_fut = fetch_json(&http, "https://api.deezer.com/chart".to_string());
    let audius_fut = fetch_json(
        &http,
        format!("{AUDIUS_HOST}/v1/tracks/trending?app_name=Rustify&limit=10"),
    );

    let (dz_res, au_res) = tokio::join!(deezer_fut, audius_fut);

    let mut tracks = Vec::new();
    let mut artists = Vec::new();
    let mut albums = Vec::new();

    if let Ok(dz) = dz_res {
        if let Some(arr) = dz["tracks"]["data"].as_array() {
            tracks.extend(arr.iter().filter_map(parse_deezer_track));
        }
        if let Some(arr) = dz["artists"]["data"].as_array() {
            artists.extend(arr.iter().filter_map(parse_deezer_artist));
        }
        if let Some(arr) = dz["albums"]["data"].as_array() {
            albums.extend(arr.iter().filter_map(parse_deezer_album));
        }
    }

    if let Ok(au) = au_res {
        if let Some(arr) = au["data"].as_array() {
            tracks.extend(arr.iter().filter_map(parse_audius_track));
        }
    }

    Ok(OnlineSearchResults {
        tracks,
        artists,
        albums,
    })
}

pub async fn search_online(query: &str) -> Result<OnlineSearchResults, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(OnlineSearchResults::default());
    }
    let encoded = urlencoding::encode(q);
    let http = build_http();

    let dz_tracks_fut = fetch_json(
        &http,
        format!("https://api.deezer.com/search/track?q={encoded}&limit=20"),
    );
    let dz_artists_fut = fetch_json(
        &http,
        format!("https://api.deezer.com/search/artist?q={encoded}&limit=10"),
    );
    let dz_albums_fut = fetch_json(
        &http,
        format!("https://api.deezer.com/search/album?q={encoded}&limit=10"),
    );
    let au_tracks_fut = fetch_json(
        &http,
        format!("{AUDIUS_HOST}/v1/tracks/search?query={encoded}&app_name=Rustify&limit=6"),
    );

    let (dz_t, dz_a, dz_al, au_t) =
        tokio::join!(dz_tracks_fut, dz_artists_fut, dz_albums_fut, au_tracks_fut);

    let mut tracks = Vec::new();
    if let Ok(val) = dz_t {
        if let Some(arr) = val["data"].as_array() {
            tracks.extend(arr.iter().filter_map(parse_deezer_track));
        }
    }
    if let Ok(val) = au_t {
        if let Some(arr) = val["data"].as_array() {
            tracks.extend(arr.iter().filter_map(parse_audius_track));
        }
    }

    let artists = dz_a
        .ok()
        .and_then(|v| v["data"].as_array().cloned())
        .map(|arr| arr.iter().filter_map(parse_deezer_artist).collect())
        .unwrap_or_default();

    let albums = dz_al
        .ok()
        .and_then(|v| v["data"].as_array().cloned())
        .map(|arr| arr.iter().filter_map(parse_deezer_album).collect())
        .unwrap_or_default();

    Ok(OnlineSearchResults {
        tracks,
        artists,
        albums,
    })
}

pub async fn get_artist_details(
    artist_id: &str,
) -> Result<(ArtistSummary, Vec<Track>, Vec<AlbumSummary>), String> {
    let raw_id = artist_id
        .strip_prefix("deezer-artist:")
        .unwrap_or(artist_id);
    let http = build_http();

    let profile_fut = fetch_json(&http, format!("https://api.deezer.com/artist/{raw_id}"));
    let top_fut = fetch_json(
        &http,
        format!("https://api.deezer.com/artist/{raw_id}/top?limit=25"),
    );
    let albums_fut = fetch_json(
        &http,
        format!("https://api.deezer.com/artist/{raw_id}/albums?limit=20"),
    );

    let (profile_val, top_val, albums_val) = tokio::join!(profile_fut, top_fut, albums_fut);
    let profile_json = profile_val?;
    let artist =
        parse_deezer_artist(&profile_json).ok_or_else(|| "Invalid online artist payload".to_string())?;

    let top_tracks = top_val
        .ok()
        .and_then(|v| v["data"].as_array().cloned())
        .map(|arr| arr.iter().filter_map(parse_deezer_track).collect())
        .unwrap_or_default();

    let albums = albums_val
        .ok()
        .and_then(|v| v["data"].as_array().cloned())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let mut al = parse_deezer_album(item)?;
                    if al.artist == "Unknown Artist" {
                        al.artist = artist.name.clone();
                    }
                    Some(al)
                })
                .collect()
        })
        .unwrap_or_default();

    Ok((artist, top_tracks, albums))
}

pub async fn get_album_details(album_id: &str) -> Result<(AlbumSummary, Vec<Track>), String> {
    let raw_id = album_id.strip_prefix("deezer-album:").unwrap_or(album_id);
    let http = build_http();
    let val = fetch_json(&http, format!("https://api.deezer.com/album/{raw_id}")).await?;

    let album =
        parse_deezer_album(&val).ok_or_else(|| "Invalid online album payload".to_string())?;

    let tracks = val["tracks"]["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(i, item)| {
                    let mut t = parse_deezer_track(item)?;
                    if t.album == "Unknown Album" {
                        t.album = album.title.clone();
                    }
                    if t.cover_art.is_none() {
                        t.cover_art = album.cover_art.clone();
                    }
                    if t.track_number.is_none() {
                        t.track_number = Some((i + 1) as u32);
                    }
                    Some(t)
                })
                .collect()
        })
        .unwrap_or_default();

    Ok((album, tracks))
}

/// Resolves an online track into a local cached audio file playable by Rodio/Symphonia (full 10-band EQ + FFT).
pub fn resolve_track_to_local_file(track: &Track, cache_dir: &Path) -> Result<String, String> {
    if let Some(existing) = &track.file_path {
        if Path::new(existing).is_file() {
            return Ok(existing.clone());
        }
    }

    std::fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed creating stream cache dir: {e}"))?;

    let safe_id = sanitize_cache_key(&track.id);

    // 1. Check already-cached full stream files first (0ms instant replay)
    for ext in ["m4a", "mp3", "ogg", "flac", "wav"] {
        let candidate = cache_dir.join(format!("{safe_id}.{ext}"));
        if candidate.is_file() && std::fs::metadata(&candidate).map(|m| m.len() > 8192).unwrap_or(false) {
            return Ok(candidate.to_string_lossy().to_string());
        }
    }

    // 2. Audius tracks provide direct full-length MP3 streaming URLs without yt-dlp
    if track.id.starts_with("audius:") {
        if let Some(url) = &track.uri {
            let dest = cache_dir.join(format!("{safe_id}.mp3"));
            if download_url_blocking(url, &dest).is_ok() {
                return Ok(dest.to_string_lossy().to_string());
            }
        }
    }

    // 3. Full-track resolution via yt-dlp (prefers native m4a/mp3 so Symphonia decodes with zero transcoding)
    if let Ok(path) = download_via_yt_dlp(track, cache_dir, &safe_id) {
        return Ok(path.to_string_lossy().to_string());
    }

    // 4. Graceful fallback to Deezer HQ 30s MP3 preview URL if yt-dlp fails/unavailable
    if let Some(preview_url) = &track.uri {
        if preview_url.starts_with("http") {
            let dest = cache_dir.join(format!("{safe_id}_preview.mp3"));
            if dest.is_file() || download_url_blocking(preview_url, &dest).is_ok() {
                return Ok(dest.to_string_lossy().to_string());
            }
        }
    }

    Err(format!(
        "Unable to stream '{}' — check your internet connection or yt-dlp installation.",
        track.title
    ))
}

fn download_via_yt_dlp(track: &Track, cache_dir: &Path, safe_id: &str) -> Result<PathBuf, String> {
    let query = format!("ytsearch1:{} - {} official audio", track.artist, track.title);
    let out_template = cache_dir.join(format!("{safe_id}.%(ext)s"));

    let mut cmd = Command::new("yt-dlp");
    cmd.args([
        "--no-playlist",
        "--quiet",
        "--no-warnings",
        "--max-filesize",
        "40m",
        "-f",
        "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio",
        "-o",
        &out_template.to_string_lossy(),
        &query,
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed spawning yt-dlp: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp error: {stderr}"));
    }

    // Prefer directly Symphonia-playable formats
    for ext in ["m4a", "mp3", "ogg", "wav", "flac"] {
        let p = cache_dir.join(format!("{safe_id}.{ext}"));
        if p.is_file() {
            return Ok(p);
        }
    }

    // If yt-dlp downloaded webm/opus, transcode quickly to mp3 via ffmpeg so Symphonia decodes cleanly
    for raw_ext in ["webm", "opus", "mkv"] {
        let raw_path = cache_dir.join(format!("{safe_id}.{raw_ext}"));
        if raw_path.is_file() {
            let mp3_path = cache_dir.join(format!("{safe_id}.mp3"));
            let mut ff = Command::new("ffmpeg");
            ff.args([
                "-y",
                "-i",
                &raw_path.to_string_lossy(),
                "-vn",
                "-ab",
                "192k",
                &mp3_path.to_string_lossy(),
            ]);
            #[cfg(target_os = "windows")]
            ff.creation_flags(CREATE_NO_WINDOW);

            if ff.output().map(|o| o.status.success()).unwrap_or(false) && mp3_path.is_file() {
                let _ = std::fs::remove_file(&raw_path);
                return Ok(mp3_path);
            }
        }
    }

    Err("yt-dlp finished but produced no compatible audio file".to_string())
}

fn download_url_blocking(url: &str, dest: &Path) -> Result<(), String> {
    let handle = tokio::runtime::Handle::try_current();
    let bytes = match handle {
        Ok(h) => tokio::task::block_in_place(|| {
            h.block_on(async {
                let resp = build_http()
                    .get(url)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("HTTP {}", resp.status()));
                }
                resp.bytes().await.map_err(|e| e.to_string())
            })
        })?,
        Err(_) => {
            let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
            rt.block_on(async {
                let resp = build_http()
                    .get(url)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("HTTP {}", resp.status()));
                }
                resp.bytes().await.map_err(|e| e.to_string())
            })?
        }
    };

    if bytes.len() < 1024 {
        return Err("Downloaded audio payload too small".to_string());
    }
    std::fs::write(dest, &bytes).map_err(|e| e.to_string())
}

async fn fetch_json(http: &Client, url: String) -> Result<Value, String> {
    let resp = http
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.json::<Value>().await.map_err(|e| e.to_string())
}

fn parse_deezer_track(v: &Value) -> Option<Track> {
    let id_num = v["id"].as_u64()?;
    let title = v["title"].as_str()?.to_string();
    let artist = v["artist"]["name"]
        .as_str()
        .unwrap_or("Unknown Artist")
        .to_string();
    let album = v["album"]["title"]
        .as_str()
        .unwrap_or("Unknown Album")
        .to_string();
    let duration_sec = v["duration"].as_u64().unwrap_or(0);
    let cover_art = v["album"]["cover_xl"]
        .as_str()
        .or_else(|| v["album"]["cover_big"].as_str())
        .or_else(|| v["album"]["cover_medium"].as_str())
        .map(String::from);
    let preview = v["preview"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from);

    Some(Track {
        id: format!("deezer:{id_num}"),
        source: "online".to_string(),
        title,
        artist,
        album,
        duration_ms: duration_sec * 1000,
        track_number: v["track_position"].as_u64().map(|n| n as u32),
        year: None,
        genre: None,
        file_path: None,
        uri: preview,
        cover_art,
        is_liked: false,
        play_count: 0,
        added_at: Utc::now().timestamp(),
    })
}

fn parse_audius_track(v: &Value) -> Option<Track> {
    let id = v["id"].as_str()?;
    let title = v["title"].as_str()?.to_string();
    let artist = v["user"]["name"]
        .as_str()
        .unwrap_or("Audius Artist")
        .to_string();
    let duration_sec = v["duration"].as_u64().unwrap_or(0);
    let cover_art = v["artwork"]["480x480"]
        .as_str()
        .or_else(|| v["artwork"]["150x150"].as_str())
        .map(String::from);

    Some(Track {
        id: format!("audius:{id}"),
        source: "online".to_string(),
        title,
        artist,
        album: v["genre"].as_str().unwrap_or("Audius").to_string(),
        duration_ms: duration_sec * 1000,
        track_number: None,
        year: None,
        genre: v["genre"].as_str().map(String::from),
        file_path: None,
        uri: Some(format!("{AUDIUS_HOST}/v1/tracks/{id}/stream?app_name=Rustify")),
        cover_art,
        is_liked: false,
        play_count: 0,
        added_at: Utc::now().timestamp(),
    })
}

fn parse_deezer_artist(v: &Value) -> Option<ArtistSummary> {
    let id_num = v["id"].as_u64()?;
    let name = v["name"].as_str()?.to_string();
    let cover_art = v["picture_xl"]
        .as_str()
        .or_else(|| v["picture_big"].as_str())
        .or_else(|| v["picture_medium"].as_str())
        .map(String::from);
    Some(ArtistSummary {
        id: format!("deezer-artist:{id_num}"),
        name,
        source: "online".to_string(),
        cover_art,
        track_count: 0,
        album_count: v["nb_album"].as_u64().unwrap_or(0) as usize,
        followers: v["nb_fan"].as_u64(),
        genres: Vec::new(),
    })
}

fn parse_deezer_album(v: &Value) -> Option<AlbumSummary> {
    let id_num = v["id"].as_u64()?;
    let title = v["title"].as_str()?.to_string();
    let artist = v["artist"]["name"]
        .as_str()
        .unwrap_or("Unknown Artist")
        .to_string();
    let cover_art = v["cover_xl"]
        .as_str()
        .or_else(|| v["cover_big"].as_str())
        .or_else(|| v["cover_medium"].as_str())
        .map(String::from);
    let year = v["release_date"]
        .as_str()
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<u32>().ok());

    Some(AlbumSummary {
        id: format!("deezer-album:{id_num}"),
        title,
        artist,
        source: "online".to_string(),
        cover_art,
        year,
        track_count: v["nb_tracks"].as_u64().unwrap_or(0) as usize,
    })
}

pub fn sanitize_cache_key(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Parses a Spotify playlist or album URL / URI into `("playlist" | "album", spotify_id)`.
pub fn parse_spotify_link(input: &str) -> Option<(&'static str, String)> {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix("spotify:playlist:") {
        let id = rest.split(':').next()?.trim();
        if !id.is_empty() {
            return Some(("playlist", id.to_string()));
        }
    }
    if let Some(rest) = trimmed.strip_prefix("spotify:album:") {
        let id = rest.split(':').next()?.trim();
        if !id.is_empty() {
            return Some(("album", id.to_string()));
        }
    }

    if let Ok(parsed) = url::Url::parse(trimmed) {
        let segs: Vec<&str> = parsed
            .path_segments()
            .map(|s| s.filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        for (i, seg) in segs.iter().enumerate() {
            if (*seg == "playlist" || *seg == "album") && i + 1 < segs.len() {
                let kind = if *seg == "playlist" { "playlist" } else { "album" };
                let id = segs[i + 1].trim();
                if !id.is_empty() {
                    return Some((kind, id.to_string()));
                }
            }
        }
    }
    None
}

pub struct ImportedSpotifyCollection {
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_art: Option<String>,
    pub tracks: Vec<Track>,
}

/// Imports any public Spotify playlist or album via Spotify's public embed payload
/// (no Spotify Premium or Developer API key required).
pub async fn fetch_spotify_public_collection(
    input: &str,
) -> Result<ImportedSpotifyCollection, String> {
    let (kind, raw_id) = parse_spotify_link(input).ok_or_else(|| {
        "Link tidak valid. Gunakan link playlist/album Spotify seperti https://open.spotify.com/playlist/..."
            .to_string()
    })?;

    let embed_url = format!("https://open.spotify.com/embed/{kind}/{raw_id}");
    let http = Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = http
        .get(&embed_url)
        .send()
        .await
        .map_err(|e| format!("Gagal mengakses Spotify: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Spotify mengembalikan status {}. Pastikan playlist bersifat Public (bukan Private).",
            resp.status()
        ));
    }

    let html = resp.text().await.map_err(|e| e.to_string())?;
    parse_spotify_embed_html(&html, kind, &raw_id)
}

pub fn parse_spotify_embed_html(
    html: &str,
    kind: &str,
    raw_id: &str,
) -> Result<ImportedSpotifyCollection, String> {
    let marker = html
        .find("id=\"__NEXT_DATA__\"")
        .ok_or_else(|| "Data playlist Spotify tidak ditemukan (pastikan playlist bersifat Public).".to_string())?;
    let json_start = html[marker..]
        .find('>')
        .map(|i| marker + i + 1)
        .ok_or_else(|| "Format HTML Spotify tidak dikenali.".to_string())?;
    let json_end = html[json_start..]
        .find("</script>")
        .map(|i| json_start + i)
        .ok_or_else(|| "Format script JSON Spotify tidak lengkap.".to_string())?;

    let root: Value = serde_json::from_str(&html[json_start..json_end])
        .map_err(|e| format!("Gagal parsing data Spotify: {e}"))?;
    let entity = &root["props"]["pageProps"]["state"]["data"]["entity"];
    if entity.is_null() {
        return Err("Playlist tidak dapat dibaca. Pastikan playlist Spotify kamu sudah diset Public.".to_string());
    }

    let name = entity["name"]
        .as_str()
        .or_else(|| entity["title"].as_str())
        .unwrap_or("Imported Spotify Playlist")
        .to_string();

    let cover_art = entity["coverArt"]["sources"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|s| s["url"].as_str())
        .or_else(|| {
            entity["visualIdentity"]["image"]
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|s| s["url"].as_str())
        })
        .map(String::from);

    let track_list = entity["trackList"]
        .as_array()
        .ok_or_else(|| "Playlist ini kosong atau tidak memiliki daftar lagu.".to_string())?;

    let now = Utc::now().timestamp();
    let mut tracks = Vec::new();
    for (idx, item) in track_list.iter().enumerate() {
        let title = match item["title"].as_str() {
            Some(t) if !t.trim().is_empty() => t.replace('\u{00a0}', " "),
            _ => continue,
        };
        let artist = item["subtitle"]
            .as_str()
            .unwrap_or("Unknown Artist")
            .replace('\u{00a0}', " ");
        let duration_ms = item["duration"].as_u64().unwrap_or(0);
        let uri_str = item["uri"].as_str().unwrap_or("");
        let track_suffix = uri_str
            .rsplit(':')
            .next()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("{raw_id}_{idx}"));
        let preview_url = item["audioPreview"]["url"].as_str().map(String::from);

        tracks.push(Track {
            id: format!("spimp:{track_suffix}"),
            source: "online".to_string(),
            title,
            artist,
            album: name.clone(),
            duration_ms,
            track_number: Some((idx + 1) as u32),
            year: None,
            genre: None,
            file_path: None,
            uri: preview_url,
            cover_art: cover_art.clone(),
            is_liked: false,
            play_count: 0,
            added_at: now,
        });
    }

    if tracks.is_empty() {
        return Err("Tidak ada lagu yang dapat diimpor dari link Spotify tersebut.".to_string());
    }

    Ok(ImportedSpotifyCollection {
        id: format!("sp-import:{kind}:{raw_id}"),
        name,
        description: format!("Synced from Spotify ({kind}) • https://open.spotify.com/{kind}/{raw_id}"),
        cover_art,
        tracks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_cache_key() {
        assert_eq!(sanitize_cache_key("deezer:123456"), "deezer_123456");
        assert_eq!(sanitize_cache_key("audius:a/b:c"), "audius_a_b_c");
    }

    #[test]
    fn test_parse_spotify_link_variants() {
        assert_eq!(
            parse_spotify_link("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc123"),
            Some(("playlist", "37i9dQZF1DXcBWIGoYBM5M".to_string()))
        );
        assert_eq!(
            parse_spotify_link("https://open.spotify.com/intl-id/album/4yP0hdKOZPNshxUOjY0cZj"),
            Some(("album", "4yP0hdKOZPNshxUOjY0cZj".to_string()))
        );
        assert_eq!(
            parse_spotify_link("spotify:playlist:12345XYZ"),
            Some(("playlist", "12345XYZ".to_string()))
        );
        assert_eq!(parse_spotify_link("not a url"), None);
    }

    #[test]
    fn test_parse_deezer_and_audius_track() {
        let dz = serde_json::json!({
            "id": 999,
            "title": "Kill Bill",
            "duration": 153,
            "preview": "https://cdn.example/preview.mp3",
            "artist": { "name": "SZA" },
            "album": { "title": "SOS", "cover_big": "https://cdn.example/sos.jpg" }
        });
        let t = parse_deezer_track(&dz).expect("deezer track");
        assert_eq!(t.id, "deezer:999");
        assert_eq!(t.source, "online");
        assert_eq!(t.artist, "SZA");
        assert_eq!(t.duration_ms, 153_000);

        let au = serde_json::json!({
            "id": "abc123",
            "title": "Lo-Fi Sunset",
            "duration": 210,
            "genre": "Electronic",
            "user": { "name": "BeatMaker" },
            "artwork": { "480x480": "https://audius.example/art.jpg" }
        });
        let at = parse_audius_track(&au).expect("audius track");
        assert_eq!(at.id, "audius:abc123");
        assert_eq!(at.source, "online");
        assert!(at.uri.unwrap().contains("/v1/tracks/abc123/stream"));
    }
}
