use crate::db::Database;
use crate::models::{ScanResult, Track};
use base64::Engine;
use chrono::Utc;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::path::Path;
use uuid::Uuid;
use walkdir::WalkDir;

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];

pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| AUDIO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn extract_track_metadata(path: &Path) -> Option<Track> {
    let file_stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Title")
        .to_string();

    let mut title = file_stem;
    let mut artist = "Unknown Artist".to_string();
    let mut album = "Unknown Album".to_string();
    let mut duration_ms: u64 = 0;
    let mut track_number: Option<u32> = None;
    let mut year: Option<u32> = None;
    let mut genre: Option<String> = None;
    let mut cover_art: Option<String> = None;

    if let Ok(probe) = Probe::open(path) {
        if let Ok(tagged_file) = probe.options(ParseOptions::new()).read() {
            duration_ms = tagged_file.properties().duration().as_millis() as u64;

            if let Some(tag) = tagged_file
                .primary_tag()
                .or_else(|| tagged_file.first_tag())
            {
                if let Some(t) = tag.title() {
                    if !t.trim().is_empty() {
                        title = t.into_owned();
                    }
                }
                if let Some(a) = tag.artist() {
                    if !a.trim().is_empty() {
                        artist = a.into_owned();
                    }
                }
                if let Some(alb) = tag.album() {
                    if !alb.trim().is_empty() {
                        album = alb.into_owned();
                    }
                }
                track_number = tag.track();
                year = tag.year();
                genre = tag.genre().map(|g| g.into_owned());

                if let Some(pic) = tag.pictures().first() {
                    // Limit embedded artwork size to 2MB to keep SQLite/UI snappy
                    if pic.data().len() <= 2 * 1024 * 1024 {
                        let mime = pic
                            .mime_type()
                            .map(|m| m.as_str())
                            .unwrap_or("image/jpeg");
                        let b64 = base64::engine::general_purpose::STANDARD.encode(pic.data());
                        cover_art = Some(format!("data:{};base64,{}", mime, b64));
                    }
                }
            }
        }
    }

    // Fallback: look for folder cover art (cover.jpg / folder.jpg / album.png) if no embedded picture
    if cover_art.is_none() {
        if let Some(parent) = path.parent() {
            for candidate in ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg"] {
                let art_path = parent.join(candidate);
                if art_path.is_file() {
                    if let Ok(bytes) = std::fs::read(&art_path) {
                        if bytes.len() <= 2 * 1024 * 1024 {
                            let mime = if candidate.ends_with(".png") {
                                "image/png"
                            } else {
                                "image/jpeg"
                            };
                            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                            cover_art = Some(format!("data:{};base64,{}", mime, b64));
                            break;
                        }
                    }
                }
            }
        }
    }

    Some(Track {
        id: format!("local:{}", Uuid::new_v4()),
        source: "local".to_string(),
        title,
        artist,
        album,
        duration_ms,
        track_number,
        year,
        genre,
        file_path: Some(path.to_string_lossy().to_string()),
        uri: None,
        cover_art,
        is_liked: false,
        play_count: 0,
        added_at: Utc::now().timestamp(),
    })
}

pub fn scan_folder(db: &Database, folder_path: &str) -> Result<ScanResult, String> {
    let root = Path::new(folder_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Folder does not exist: {}", folder_path));
    }

    db.add_folder(folder_path)?;

    let mut added = 0usize;
    let mut updated = 0usize;

    for entry in WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let p = entry.path();
        if p.is_file() && is_supported_audio(p) {
            if let Some(track) = extract_track_metadata(p) {
                if db.upsert_local_track(&track)? {
                    added += 1;
                } else {
                    updated += 1;
                }
            }
        }
    }

    let total_tracks = db.get_all_tracks()?.len();
    Ok(ScanResult {
        folder: folder_path.to_string(),
        added,
        updated,
        total_tracks,
    })
}
