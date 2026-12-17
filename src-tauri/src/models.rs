use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub source: String, // "local" | "spotify"
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub track_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub file_path: Option<String>,
    pub uri: Option<String>,
    pub cover_art: Option<String>,
    pub is_liked: bool,
    pub play_count: u64,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: String, // "local" | "spotify"
    pub cover_art: Option<String>,
    pub track_count: usize,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistSummary {
    pub id: String,
    pub name: String,
    pub source: String,
    pub cover_art: Option<String>,
    pub track_count: usize,
    pub album_count: usize,
    pub followers: Option<u64>,
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source: String,
    pub cover_art: Option<String>,
    pub year: Option<u32>,
    pub track_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl Default for RepeatMode {
    fn default() -> Self {
        Self::Off
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackState {
    pub is_playing: bool,
    pub current_track: Option<Track>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub queue: Vec<Track>,
    pub queue_index: usize,
    pub backend: String, // "local" | "spotify"
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            is_playing: false,
            current_track: None,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.8,
            muted: false,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            queue: Vec::new(),
            queue_index: 0,
            backend: "local".to_string(),
        }
    }
}

pub const EQ_FREQUENCIES: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqSettings {
    pub enabled: bool,
    pub preset: String,
    pub bands: [f32; 10],
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            preset: "Flat".to_string(),
            bands: [0.0; 10],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResult {
    pub synced: Vec<LyricLine>,
    pub plain: Option<String>,
    pub source: String, // "local_lrc" | "lrclib" | "none"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpotifyAuthStatus {
    pub connected: bool,
    pub client_id: Option<String>,
    pub display_name: Option<String>,
    pub email: Option<String>,
    pub product: Option<String>,
    pub avatar_url: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyDevice {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub is_active: bool,
    pub volume_percent: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpotifySearchResults {
    pub tracks: Vec<Track>,
    pub artists: Vec<ArtistSummary>,
    pub albums: Vec<AlbumSummary>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OnlineSearchResults {
    pub tracks: Vec<Track>,
    pub artists: Vec<ArtistSummary>,
    pub albums: Vec<AlbumSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineCapabilities {
    pub yt_dlp_available: bool,
    pub ffmpeg_available: bool,
    pub cached_files: usize,
    pub cache_size_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeuralTrackHit {
    pub track: Track,
    pub score: f32,
    pub match_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NeuralSearchResponse {
    pub query: String,
    pub intent_label: String,
    pub expanded_terms: Vec<String>,
    pub suggestions: Vec<String>,
    pub top_hit: Option<NeuralTrackHit>,
    pub tracks: Vec<NeuralTrackHit>,
    pub artists: Vec<ArtistSummary>,
    pub albums: Vec<AlbumSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub folder: String,
    pub added: usize,
    pub updated: usize,
    pub total_tracks: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryOverview {
    pub tracks: Vec<Track>,
    pub artists: Vec<ArtistSummary>,
    pub albums: Vec<AlbumSummary>,
    pub playlists: Vec<Playlist>,
    pub folders: Vec<String>,
}
