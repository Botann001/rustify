export type MediaSource = "local" | "online" | "spotify";

export interface Track {
  id: string;
  source: MediaSource;
  title: string;
  artist: string;
  album: string;
  duration_ms: number;
  track_number: number | null;
  year: number | null;
  genre: string | null;
  file_path: string | null;
  uri: string | null;
  cover_art: string | null;
  is_liked: boolean;
  play_count: number;
  added_at: number;
}

export interface Playlist {
  id: string;
  name: string;
  description: string;
  source: "local" | "spotify";
  cover_art: string | null;
  track_count: number;
  created_at: number;
}

export interface ArtistSummary {
  id: string;
  name: string;
  source: MediaSource;
  cover_art: string | null;
  track_count: number;
  album_count: number;
  followers: number | null;
  genres: string[];
}

export interface AlbumSummary {
  id: string;
  title: string;
  artist: string;
  source: MediaSource;
  cover_art: string | null;
  year: number | null;
  track_count: number;
}

export type RepeatMode = "off" | "all" | "one";

export interface PlaybackState {
  is_playing: boolean;
  current_track: Track | null;
  position_ms: number;
  duration_ms: number;
  volume: number;
  muted: boolean;
  shuffle: boolean;
  repeat_mode: RepeatMode;
  queue: Track[];
  queue_index: number;
  backend: MediaSource;
}

export interface EqSettings {
  enabled: boolean;
  preset: string;
  bands: number[];
}

export interface LyricLine {
  time_ms: number;
  text: string;
}

export interface LyricsResult {
  synced: LyricLine[];
  plain: string | null;
  source: "local_lrc" | "lrclib" | "none";
}

export interface SpotifyAuthStatus {
  connected: boolean;
  client_id: string | null;
  display_name: string | null;
  email: string | null;
  product: string | null;
  avatar_url: string | null;
  error?: string | null;
}

export interface SpotifyDevice {
  id: string;
  name: string;
  device_type: string;
  is_active: boolean;
  volume_percent: number | null;
}

export interface SpotifySearchResults {
  tracks: Track[];
  artists: ArtistSummary[];
  albums: AlbumSummary[];
  playlists: Playlist[];
}

export interface OnlineSearchResults {
  tracks: Track[];
  artists: ArtistSummary[];
  albums: AlbumSummary[];
}

export interface OnlineCapabilities {
  yt_dlp_available: boolean;
  ffmpeg_available: boolean;
  cached_files: number;
  cache_size_mb: number;
}

export interface NeuralTrackHit {
  track: Track;
  score: number;
  match_reason: string;
}

export interface NeuralSearchResponse {
  query: string;
  intent_label: string;
  expanded_terms: string[];
  suggestions: string[];
  top_hit: NeuralTrackHit | null;
  tracks: NeuralTrackHit[];
  artists: ArtistSummary[];
  albums: AlbumSummary[];
}

export interface ScanResult {
  folder: string;
  added: number;
  updated: number;
  total_tracks: number;
}

export interface LibraryOverview {
  tracks: Track[];
  artists: ArtistSummary[];
  albums: AlbumSummary[];
  playlists: Playlist[];
  folders: string[];
}

export type ActiveView =
  | { type: "home" }
  | { type: "search" }
  | { type: "library" }
  | { type: "liked" }
  | { type: "spotify" }
  | { type: "settings" }
  | { type: "playlist"; playlist: Playlist }
  | { type: "artist"; artist: ArtistSummary }
  | { type: "album"; album: AlbumSummary };

export type RightPanelTab = "queue" | "lyrics" | "visualizer" | null;
