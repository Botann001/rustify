use crate::models::{LyricLine, LyricsResult};
use serde::Deserialize;
use std::path::Path;

pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in content.lines() {
        let mut rest = raw_line.trim();
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    timestamps.push(ms);
                    rest = &rest[end + 1..];
                } else {
                    rest = "";
                    break;
                }
            } else {
                break;
            }
        }

        let text = rest.trim().to_string();
        if !timestamps.is_empty() && !text.is_empty() {
            for ts in timestamps {
                lines.push(LyricLine {
                    time_ms: ts,
                    text: text.clone(),
                });
            }
        }
    }

    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let mut parts = tag.split(':');
    let mins: u64 = parts.next()?.trim().parse().ok()?;
    let sec_part = parts.next()?.trim();
    if parts.next().is_some() {
        return None;
    }

    let (secs, millis) = if let Some((s, frac)) = sec_part.split_once('.') {
        let s_val: u64 = s.parse().ok()?;
        let frac_trimmed = frac.trim();
        let ms_val = match frac_trimmed.len() {
            0 => 0,
            1 => frac_trimmed.parse::<u64>().ok()? * 100,
            2 => frac_trimmed.parse::<u64>().ok()? * 10,
            _ => frac_trimmed[..3].parse::<u64>().ok()?,
        };
        (s_val, ms_val)
    } else {
        (sec_part.parse::<u64>().ok()?, 0)
    };

    Some(mins * 60_000 + secs * 1_000 + millis)
}

/// Strips parenthetical/bracketed suffixes like "(with Kendrick Lamar)" or "[Remastered]".
pub fn clean_track_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut depth_paren = 0usize;
    let mut depth_brack = 0usize;
    for ch in title.chars() {
        match ch {
            '(' => depth_paren += 1,
            ')' => depth_paren = depth_paren.saturating_sub(1),
            '[' => depth_brack += 1,
            ']' => depth_brack = depth_brack.saturating_sub(1),
            _ if depth_paren == 0 && depth_brack == 0 => out.push(ch),
            _ => {}
        }
    }
    let cleaned = out.split(" - ").next().unwrap_or(&out).trim();
    if cleaned.is_empty() {
        title.trim().to_string()
    } else {
        cleaned.to_string()
    }
}

#[derive(Debug, Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

fn to_lyrics_result(item: LrcLibResponse) -> Option<LyricsResult> {
    let synced = item
        .synced_lyrics
        .as_deref()
        .map(parse_lrc)
        .unwrap_or_default();
    let plain = item.plain_lyrics.filter(|p| !p.trim().is_empty());
    if !synced.is_empty() || plain.is_some() {
        Some(LyricsResult {
            synced,
            plain,
            source: "lrclib".to_string(),
        })
    } else {
        None
    }
}

async fn search_lrclib(client: &reqwest::Client, query: &str) -> Option<LyricsResult> {
    let resp = client
        .get("https://lrclib.net/api/search")
        .query(&[("q", query)])
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let list = resp.json::<Vec<LrcLibResponse>>().await.ok()?;
    let mut plain_fallback: Option<LyricsResult> = None;
    for item in list {
        if let Some(res) = to_lyrics_result(item) {
            if !res.synced.is_empty() {
                return Some(res);
            }
            if plain_fallback.is_none() {
                plain_fallback = Some(res);
            }
        }
    }
    plain_fallback
}

pub async fn fetch_lyrics(
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
    file_path: Option<&str>,
) -> LyricsResult {
    // 1. Check for sibling .lrc file next to local audio file
    if let Some(fp) = file_path {
        let lrc_path = Path::new(fp).with_extension("lrc");
        if lrc_path.is_file() {
            if let Ok(content) = std::fs::read_to_string(&lrc_path) {
                let synced = parse_lrc(&content);
                if !synced.is_empty() {
                    return LyricsResult {
                        synced,
                        plain: Some(content),
                        source: "local_lrc".to_string(),
                    };
                }
            }
        }
    }

    // 2. Fetch from LRCLIB public API (exact -> raw search -> cleaned title search)
    let client = reqwest::Client::builder()
        .user_agent("Rustify/0.1.0 (https://github.com/rustify)")
        .timeout(std::time::Duration::from_secs(10))
        .build();

    if let Ok(client) = client {
        let duration_sec = (duration_ms / 1000).to_string();
        let mut params = vec![("track_name", title), ("artist_name", artist)];
        if !album.is_empty() && album != "Unknown Album" {
            params.push(("album_name", album));
        }
        if duration_ms > 0 {
            params.push(("duration", duration_sec.as_str()));
        }

        if let Ok(resp) = client
            .get("https://lrclib.net/api/get")
            .query(&params)
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<LrcLibResponse>().await {
                    if let Some(res) = to_lyrics_result(data) {
                        if !res.synced.is_empty() {
                            return res;
                        }
                    }
                }
            }
        }

        // Raw search preferring synced lyrics
        let raw_query = format!("{} {}", title, artist);
        let raw_hit = search_lrclib(&client, &raw_query).await;
        if let Some(res) = &raw_hit {
            if !res.synced.is_empty() {
                return res.clone();
            }
        }

        // Cleaned title search (strips "(with ...)", "(feat. ...)", "[Remastered]")
        let cleaned = clean_track_title(title);
        if cleaned.to_lowercase() != title.trim().to_lowercase() {
            let clean_query = format!("{} {}", cleaned, artist);
            if let Some(res) = search_lrclib(&client, &clean_query).await {
                if !res.synced.is_empty() || raw_hit.is_none() {
                    return res;
                }
            }
        }

        if let Some(fallback) = raw_hit {
            return fallback;
        }
    }

    LyricsResult {
        synced: Vec::new(),
        plain: None,
        source: "none".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_lrc_multi_timestamp_and_ordering() {
        let sample = r#"
[ar:Ferris]
[ti:Rust Song]
[00:12.50]Second line
[00:05.10][01:02.005]Chorus line
[00:08.00]First verse
"#;
        let parsed = parse_lrc(sample);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].time_ms, 5_100);
        assert_eq!(parsed[0].text, "Chorus line");
        assert_eq!(parsed[1].time_ms, 8_000);
        assert_eq!(parsed[2].time_ms, 12_500);
        assert_eq!(parsed[3].time_ms, 62_005);
        assert_eq!(parsed[3].text, "Chorus line");
    }

    #[test]
    fn test_clean_track_title() {
        assert_eq!(
            clean_track_title("30 For 30 (with Kendrick Lamar)"),
            "30 For 30"
        );
        assert_eq!(
            clean_track_title("Flower In A Hurricane (feat. Tame Impala) [From GTAVI]"),
            "Flower In A Hurricane"
        );
    }
}
