use crate::models::{
    AlbumSummary, ArtistSummary, NeuralSearchResponse, NeuralTrackHit, OnlineSearchResults, Track,
};
use std::collections::{HashMap, HashSet};

struct MoodProfile {
    label: &'static str,
    triggers: &'static [&'static str],
    semantic_terms: &'static [&'static str],
    online_query: &'static str,
}

const MOOD_PROFILES: &[MoodProfile] = &[
    MoodProfile {
        label: "Mood: Galau & Melancholy",
        triggers: &["galau", "sedih", "sad", "cry", "heartbreak", "patah hati", "rindu", "kangen", "broken"],
        semantic_terms: &["sad", "ballad", "acoustic", "r&b", "soul", "indie", "slow", "joji", "sza", "clairo", "bernadya"],
        online_query: "sad r&b indie ballad",
    },
    MoodProfile {
        label: "Mood: Focus, Coding & Lo-Fi",
        triggers: &["coding", "fokus", "focus", "study", "belajar", "kerja", "work", "lofi", "lo-fi", "chill", "santai", "tenang"],
        semantic_terms: &["lofi", "chill", "ambient", "instrumental", "jazz", "beats", "study", "bedroom pop"],
        online_query: "lofi chill beats study",
    },
    MoodProfile {
        label: "Mood: Late Night Drive",
        triggers: &["malam", "night", "drive", "nyetir", "midnight", "begadang", "neon", "synth"],
        semantic_terms: &["night", "midnight", "synthwave", "r&b", "weeknd", "sza", "frank ocean", "dream pop", "after hours"],
        online_query: "late night drive r&b synthwave",
    },
    MoodProfile {
        label: "Mood: High Energy & Workout",
        triggers: &["semangat", "gym", "workout", "lari", "olahraga", "hype", "energi", "energy", "party", "bakar", "pump"],
        semantic_terms: &["workout", "phonk", "edm", "electronic", "rap", "hip hop", "rock", "dance", "trap", "kendrick"],
        online_query: "high energy workout electronic hip hop",
    },
    MoodProfile {
        label: "Vibe: Anime & J-Pop",
        triggers: &["anime", "jepang", "jpop", "j-pop", "jrock", "wibu", "otaku", "ost"],
        semantic_terms: &["anime", "j-pop", "j-rock", "sid", "yoasobi", "kenshi yonezu", "ado", "lisa", "radwimps", "official hige"],
        online_query: "j-pop anime opening hits",
    },
    MoodProfile {
        label: "Vibe: Pop Indonesia & Indie Lokal",
        triggers: &["indo", "indonesia", "lokal", "pop indo", "indie indo", "senja"],
        semantic_terms: &["indonesia", "tulus", "hindia", "nadin amizah", "bernadya", "feast", "sheila on 7", "pamungkas", "fiersa"],
        online_query: "indonesian indie pop hits",
    },
    MoodProfile {
        label: "Mood: Romantic & Warm",
        triggers: &["romantis", "romantic", "cinta", "love", "bucin", "date", "sweet"],
        semantic_terms: &["love", "romantic", "r&b", "soul", "laufey", "daniel caesar", "keshi", "acoustic", "jazz"],
        online_query: "romantic r&b acoustic soul",
    },
];

pub struct QueryAnalysis {
    pub normalized: String,
    pub intent_label: String,
    pub expanded_terms: Vec<String>,
    pub online_search_query: String,
    pub is_mood_query: bool,
}

pub fn analyze_query(raw_query: &str) -> QueryAnalysis {
    let normalized = normalize_text(raw_query);
    if normalized.is_empty() {
        return QueryAnalysis {
            normalized,
            intent_label: "Idle".to_string(),
            expanded_terms: Vec::new(),
            online_search_query: String::new(),
            is_mood_query: false,
        };
    }

    for profile in MOOD_PROFILES {
        if profile
            .triggers
            .iter()
            .any(|trig| normalized.contains(trig))
        {
            return QueryAnalysis {
                normalized,
                intent_label: profile.label.to_string(),
                expanded_terms: profile.semantic_terms.iter().map(|s| s.to_string()).collect(),
                online_search_query: profile.online_query.to_string(),
                is_mood_query: true,
            };
        }
    }

    QueryAnalysis {
        normalized: normalized.clone(),
        intent_label: "Neural Fuzzy & Semantic Match".to_string(),
        expanded_terms: Vec::new(),
        online_search_query: raw_query.trim().to_string(),
        is_mood_query: false,
    }
}

/// Runs instant neural vector + fuzzy scoring across candidate tracks and returns ranked hits.
pub fn rank_tracks(
    raw_query: &str,
    candidates: Vec<Track>,
    artists: Vec<ArtistSummary>,
    albums: Vec<AlbumSummary>,
) -> NeuralSearchResponse {
    let analysis = analyze_query(raw_query);
    if analysis.normalized.is_empty() {
        return NeuralSearchResponse::default();
    }

    let query_vec = build_trigram_vector(&analysis.normalized);
    let query_tokens: Vec<&str> = analysis.normalized.split_whitespace().collect();

    // Deduplicate tracks by id while preserving order
    let mut seen = HashSet::new();
    let mut scored: Vec<NeuralTrackHit> = Vec::new();

    for track in candidates {
        if !seen.insert(track.id.clone()) {
            continue;
        }

        let (score, reason) = score_track(
            &track,
            &analysis.normalized,
            &query_tokens,
            &query_vec,
            &analysis.expanded_terms,
            analysis.is_mood_query,
        );

        if score >= 0.16 {
            scored.push(NeuralTrackHit {
                track,
                score,
                match_reason: reason,
            });
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.track.play_count.cmp(&a.track.play_count))
    });
    scored.truncate(40);

    // Rank artists & albums too
    let mut scored_artists: Vec<(f32, ArtistSummary)> = artists
        .into_iter()
        .filter_map(|a| {
            let norm = normalize_text(&a.name);
            let s = text_similarity(&analysis.normalized, &query_tokens, &query_vec, &norm)
                .max(if analysis.is_mood_query { 0.45 } else { 0.0 });
            if s >= 0.22 {
                Some((s, a))
            } else {
                None
            }
        })
        .collect();
    scored_artists.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen_a = HashSet::new();
    let ranked_artists: Vec<ArtistSummary> = scored_artists
        .into_iter()
        .filter(|(_, a)| seen_a.insert(a.id.clone()))
        .map(|(_, a)| a)
        .take(12)
        .collect();

    let mut scored_albums: Vec<(f32, AlbumSummary)> = albums
        .into_iter()
        .filter_map(|al| {
            let norm = normalize_text(&format!("{} {}", al.title, al.artist));
            let s = text_similarity(&analysis.normalized, &query_tokens, &query_vec, &norm)
                .max(if analysis.is_mood_query { 0.4 } else { 0.0 });
            if s >= 0.22 {
                Some((s, al))
            } else {
                None
            }
        })
        .collect();
    scored_albums.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen_al = HashSet::new();
    let ranked_albums: Vec<AlbumSummary> = scored_albums
        .into_iter()
        .filter(|(_, al)| seen_al.insert(al.id.clone()))
        .map(|(_, al)| al)
        .take(12)
        .collect();

    // Generate smart autocomplete suggestions
    let mut suggestions = Vec::new();
    let mut sug_seen = HashSet::new();
    for hit in scored.iter().take(5) {
        if sug_seen.insert(hit.track.artist.to_lowercase()) {
            suggestions.push(hit.track.artist.clone());
        }
        if sug_seen.insert(hit.track.title.to_lowercase()) {
            suggestions.push(hit.track.title.clone());
        }
    }
    for term in analysis.expanded_terms.iter().take(4) {
        if sug_seen.insert(term.to_lowercase()) {
            suggestions.push(term.clone());
        }
    }
    suggestions.truncate(8);

    NeuralSearchResponse {
        query: raw_query.trim().to_string(),
        intent_label: analysis.intent_label,
        expanded_terms: analysis.expanded_terms,
        suggestions,
        top_hit: scored.first().cloned(),
        tracks: scored,
        artists: ranked_artists,
        albums: ranked_albums,
    }
}

pub fn merge_and_rank(
    raw_query: &str,
    local_tracks: Vec<Track>,
    local_artists: Vec<ArtistSummary>,
    local_albums: Vec<AlbumSummary>,
    online: Option<OnlineSearchResults>,
) -> NeuralSearchResponse {
    let mut tracks = local_tracks;
    let mut artists = local_artists;
    let mut albums = local_albums;

    if let Some(on) = online {
        tracks.extend(on.tracks);
        artists.extend(on.artists);
        albums.extend(on.albums);
    }

    rank_tracks(raw_query, tracks, artists, albums)
}

fn score_track(
    track: &Track,
    norm_query: &str,
    query_tokens: &[&str],
    query_vec: &HashMap<String, f32>,
    expanded_terms: &[String],
    is_mood_query: bool,
) -> (f32, String) {
    let title_n = normalize_text(&track.title);
    let artist_n = normalize_text(&track.artist);
    let album_n = normalize_text(&track.album);
    let genre_n = track
        .genre
        .as_deref()
        .map(normalize_text)
        .unwrap_or_default();
    let combined = format!("{title_n} {artist_n} {album_n} {genre_n}");

    // 1. Direct / Exact / Prefix Match
    if title_n == norm_query || artist_n == norm_query {
        return (1.0, "Exact Match".to_string());
    }
    if title_n.starts_with(norm_query) || artist_n.starts_with(norm_query) {
        return (0.95, "Instant Match".to_string());
    }

    // 2. Substring + Multi-field Neural Vector & Fuzzy similarity
    let title_sim = text_similarity(norm_query, query_tokens, query_vec, &title_n);
    let artist_sim = text_similarity(norm_query, query_tokens, query_vec, &artist_n);
    let combined_sim = text_similarity(norm_query, query_tokens, query_vec, &combined);

    let mut best_score = (title_sim * 1.0)
        .max(artist_sim * 0.98)
        .max(combined_sim * 0.92);
    let mut reason = if title_n.contains(norm_query) || artist_n.contains(norm_query) {
        "Direct Match".to_string()
    } else if best_score >= 0.52 {
        "Neural Fuzzy".to_string()
    } else {
        "Semantic Match".to_string()
    };

    // 3. Semantic / Mood Vector Expansion Boost
    if is_mood_query {
        let mut mood_hits = 0usize;
        for term in expanded_terms {
            if combined.contains(term.as_str()) {
                mood_hits += 1;
            }
        }
        // Online tracks returned from mood-expanded online query still get a strong vibe floor
        let base_vibe = if track.source == "online" { 0.72 } else { 0.0 };
        let vibe_score = (base_vibe + (mood_hits as f32 * 0.14)).min(0.96);
        if vibe_score > best_score {
            best_score = vibe_score;
            reason = "Vibe Match".to_string();
        }
    }

    // Gentle preference boost for user's liked / frequently played tracks
    if track.is_liked {
        best_score = (best_score + 0.03).min(0.99);
    }

    (best_score, reason)
}

fn text_similarity(
    norm_query: &str,
    query_tokens: &[&str],
    query_vec: &HashMap<String, f32>,
    target: &str,
) -> f32 {
    if target.is_empty() || norm_query.is_empty() {
        return 0.0;
    }
    if target.contains(norm_query) {
        return 0.88;
    }

    // Character trigram cosine similarity (embedded n-gram vector space)
    let target_vec = build_trigram_vector(target);
    let cosine = cosine_similarity(query_vec, &target_vec);

    // Token-level fuzzy matching (handles typos like "kil bil" -> "kill bill", "szaa" -> "sza")
    let target_tokens: Vec<&str> = target.split_whitespace().collect();
    let mut token_score_sum = 0.0f32;
    for qt in query_tokens {
        let mut best_t = 0.0f32;
        for tt in &target_tokens {
            if tt == qt {
                best_t = 1.0;
                break;
            } else if tt.starts_with(qt) {
                best_t = best_t.max(0.9);
            } else if tt.contains(qt) {
                best_t = best_t.max(0.8);
            } else {
                let dist = levenshtein(qt, tt);
                let max_len = qt.len().max(tt.len()).max(1);
                let ratio = 1.0 - (dist as f32 / max_len as f32);
                if ratio >= 0.55 {
                    best_t = best_t.max(ratio * 0.86);
                }
            }
        }
        token_score_sum += best_t;
    }
    let token_avg = if query_tokens.is_empty() {
        0.0
    } else {
        token_score_sum / query_tokens.len() as f32
    };

    // Subsequence match bonus (e.g., "kdot" or "sza")
    let subseq = if is_subsequence(norm_query, target) {
        0.48
    } else {
        0.0
    };

    (cosine * 0.45 + token_avg * 0.55).max(token_avg * 0.92).max(subseq)
}

fn build_trigram_vector(text: &str) -> HashMap<String, f32> {
    let padded = format!("  {text}  ");
    let chars: Vec<char> = padded.chars().collect();
    let mut counts: HashMap<String, f32> = HashMap::new();
    if chars.len() < 3 {
        return counts;
    }
    for win in chars.windows(3) {
        let gram: String = win.iter().collect();
        *counts.entry(gram).or_insert(0.0) += 1.0;
    }
    counts
}

fn cosine_similarity(a: &HashMap<String, f32>, b: &HashMap<String, f32>) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut norm_a = 0.0f32;
    let mut norm_b = 0.0f32;
    for (k, &va) in a {
        norm_a += va * va;
        if let Some(&vb) = b.get(k) {
            dot += va * vb;
        }
    }
    for &vb in b.values() {
        norm_b += vb * vb;
    }
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= 1e-6 {
        0.0
    } else {
        dot / denom
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let m = av.len();
    let n = bv.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if av[i - 1] == bv[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1)
                .min(curr[j - 1] + 1)
                .min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut h_iter = haystack.chars();
    for nc in needle.chars().filter(|c| !c.is_whitespace()) {
        if !h_iter.any(|hc| hc == nc) {
            return false;
        }
    }
    true
}

fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(id: &str, title: &str, artist: &str, album: &str) -> Track {
        Track {
            id: id.to_string(),
            source: "online".to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            duration_ms: 180_000,
            track_number: None,
            year: None,
            genre: None,
            file_path: None,
            uri: None,
            cover_art: None,
            is_liked: false,
            play_count: 0,
            added_at: 0,
        }
    }

    #[test]
    fn test_neural_fuzzy_typo_matching() {
        let tracks = vec![
            mk_track("1", "Kill Bill", "SZA", "SOS"),
            mk_track("2", "Pretty Girl", "Clairo", "Diary 001"),
            mk_track("3", "Bohemian Rhapsody", "Queen", "A Night at the Opera"),
        ];
        // Deliberate typo "kil bil szaa"
        let res = rank_tracks("kil bil szaa", tracks, vec![], vec![]);
        assert!(res.top_hit.is_some());
        assert_eq!(res.top_hit.unwrap().track.title, "Kill Bill");
    }

    #[test]
    fn test_mood_intent_detection_indonesian() {
        let analysis = analyze_query("lagu galau malam");
        assert!(analysis.is_mood_query);
        assert!(analysis.intent_label.contains("Galau"));
        assert!(!analysis.expanded_terms.is_empty());
    }
}
