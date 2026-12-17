import { invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AlbumSummary,
  ArtistSummary,
  EqSettings,
  LibraryOverview,
  LyricsResult,
  NeuralSearchResponse,
  OnlineCapabilities,
  OnlineSearchResults,
  PlaybackState,
  Playlist,
  RepeatMode,
  ScanResult,
  SpotifyAuthStatus,
  SpotifyDevice,
  SpotifySearchResults,
  Track,
} from "../types";

export const IS_TAURI_RUNTIME = isTauri();

function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    return Promise.reject(
      new Error(
        "Jalankan lewat jendela desktop Tauri (`npm run tauri dev`), bukan di browser localhost:1420."
      )
    );
  }
  return tauriInvoke<T>(cmd, args);
}

export const api = {
  // Library & Unified Likes/Playlists
  getLibraryOverview: () => invoke<LibraryOverview>("get_library_overview"),
  pickFolder: async (): Promise<string | null> => {
    if (!isTauri()) {
      throw new Error("Folder picker requires the Tauri desktop app.");
    }
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select Music Folder",
    });
    return typeof selected === "string" ? selected : null;
  },
  scanMusicFolder: (folderPath: string) =>
    invoke<ScanResult>("scan_music_folder", { folderPath }),
  removeMusicFolder: (folderPath: string) =>
    invoke<void>("remove_music_folder", { folderPath }),
  searchLocalLibrary: (query: string) =>
    invoke<Track[]>("search_local_library", { query }),
  getRecentlyPlayed: () => invoke<Track[]>("get_recently_played"),
  toggleTrackLike: (track: Track) =>
    invoke<boolean>("toggle_track_like", { track }),
  createPlaylist: (name: string, description: string) =>
    invoke<Playlist>("create_playlist", { name, description }),
  deletePlaylist: (playlistId: string) =>
    invoke<void>("delete_playlist", { playlistId }),
  getPlaylistTracks: (playlistId: string) =>
    invoke<Track[]>("get_playlist_tracks", { playlistId }),
  addTrackToPlaylist: (playlistId: string, track: Track) =>
    invoke<void>("add_track_to_playlist", { playlistId, track }),
  removeTrackFromPlaylist: (playlistId: string, trackId: string) =>
    invoke<void>("remove_track_from_playlist", { playlistId, trackId }),

  // Free Online Catalog & Full Streaming (Deezer + Audius + yt-dlp)
  onlineGetTrending: () => invoke<OnlineSearchResults>("online_get_trending"),
  onlineSearch: (query: string) =>
    invoke<OnlineSearchResults>("online_search", { query }),
  onlineGetArtistDetails: (artistId: string) =>
    invoke<[ArtistSummary, Track[], AlbumSummary[]]>("online_get_artist_details", {
      artistId,
    }),
  onlineGetAlbumDetails: (albumId: string) =>
    invoke<[AlbumSummary, Track[]]>("online_get_album_details", { albumId }),
  onlineGetCapabilities: () =>
    invoke<OnlineCapabilities>("online_get_capabilities"),
  onlineClearCache: () => invoke<void>("online_clear_cache"),
  importSpotifyPlaylist: (url: string) =>
    invoke<Playlist>("import_spotify_playlist", { url }),

  // Neural Instant Search (Rust Trigram Vector + Fuzzy + Mood/Vibe Expansion)
  neuralInstantSearch: (query: string) =>
    invoke<NeuralSearchResponse>("neural_instant_search", { query }),
  neuralFullSearch: (query: string, includeOnline: boolean) =>
    invoke<NeuralSearchResponse>("neural_full_search", { query, includeOnline }),

  // Local & Online DSP Audio Engine + Equalizer
  audioGetState: () => invoke<PlaybackState>("audio_get_state"),
  audioPlayQueue: (tracks: Track[], startIndex: number) =>
    invoke<PlaybackState>("audio_play_queue", { tracks, startIndex }),
  audioAddToQueue: (track: Track) =>
    invoke<PlaybackState>("audio_add_to_queue", { track }),
  audioTogglePlayPause: () => invoke<PlaybackState>("audio_toggle_play_pause"),
  audioPause: () => invoke<PlaybackState>("audio_pause"),
  audioStop: () => invoke<PlaybackState>("audio_stop"),
  audioNext: () => invoke<PlaybackState>("audio_next"),
  audioPrev: () => invoke<PlaybackState>("audio_prev"),
  audioSeek: (positionMs: number) =>
    invoke<PlaybackState>("audio_seek", { positionMs }),
  audioSetVolume: (volume: number) =>
    invoke<PlaybackState>("audio_set_volume", { volume }),
  audioToggleMute: () => invoke<PlaybackState>("audio_toggle_mute"),
  audioToggleShuffle: () => invoke<PlaybackState>("audio_toggle_shuffle"),
  audioCycleRepeat: () => invoke<PlaybackState>("audio_cycle_repeat"),
  audioGetEq: () => invoke<EqSettings>("audio_get_eq"),
  audioSetEq: (settings: EqSettings) =>
    invoke<EqSettings>("audio_set_eq", { settings }),

  // Lyrics
  getLyrics: (track: Track) =>
    invoke<LyricsResult>("get_lyrics", {
      title: track.title,
      artist: track.artist,
      album: track.album,
      durationMs: track.duration_ms,
      filePath: track.file_path,
    }),

  // Spotify PKCE & Web API
  spotifyGetStatus: () => invoke<SpotifyAuthStatus>("spotify_get_status"),
  spotifySaveClientId: (clientId: string) =>
    invoke<void>("spotify_save_client_id", { clientId }),
  spotifyLogin: (clientId: string) =>
    invoke<SpotifyAuthStatus>("spotify_login", { clientId }),
  spotifyDisconnect: () => invoke<void>("spotify_disconnect"),
  spotifySearch: (query: string) =>
    invoke<SpotifySearchResults>("spotify_search", { query }),
  spotifyGetPlaylists: () => invoke<Playlist[]>("spotify_get_playlists"),
  spotifyGetSavedTracks: () => invoke<Track[]>("spotify_get_saved_tracks"),
  spotifyGetPlaylistTracks: (playlistId: string) =>
    invoke<Track[]>("spotify_get_playlist_tracks", { playlistId }),
  spotifyGetArtistDetails: (artistId: string) =>
    invoke<[ArtistSummary, Track[], AlbumSummary[]]>("spotify_get_artist_details", {
      artistId,
    }),
  spotifyGetAlbumDetails: (albumId: string) =>
    invoke<[AlbumSummary, Track[]]>("spotify_get_album_details", { albumId }),
  spotifyGetDevices: () => invoke<SpotifyDevice[]>("spotify_get_devices"),
  spotifyGetPlayback: () => invoke<PlaybackState | null>("spotify_get_playback"),
  spotifyPlayUris: (uris: string[], offsetIndex: number, deviceId?: string) =>
    invoke<void>("spotify_play_uris", {
      uris,
      offsetIndex,
      deviceId: deviceId ?? null,
    }),
  spotifyResume: () => invoke<void>("spotify_resume"),
  spotifyPause: () => invoke<void>("spotify_pause"),
  spotifyNext: () => invoke<void>("spotify_next"),
  spotifyPrev: () => invoke<void>("spotify_prev"),
  spotifySeek: (positionMs: number) =>
    invoke<void>("spotify_seek", { positionMs }),
  spotifySetVolume: (volumePercent: number) =>
    invoke<void>("spotify_set_volume", { volumePercent }),
  spotifySetShuffle: (shuffle: boolean) =>
    invoke<void>("spotify_set_shuffle", { shuffle }),
  spotifySetRepeat: (mode: RepeatMode) =>
    invoke<void>("spotify_set_repeat", { mode }),
  spotifyAddToQueue: (uri: string) =>
    invoke<void>("spotify_add_to_queue", { uri }),

  // Events
  onAudioState: (cb: (state: PlaybackState) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return Promise.resolve(() => {});
    return listen<PlaybackState>("audio:state", (ev) => cb(ev.payload));
  },
  onAudioSpectrum: (cb: (bars: number[]) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return Promise.resolve(() => {});
    return listen<number[]>("audio:spectrum", (ev) => cb(ev.payload));
  },
  onAudioBuffering: (cb: (buffering: boolean) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return Promise.resolve(() => {});
    return listen<boolean>("audio:buffering", (ev) => cb(ev.payload));
  },
  onAudioError: (cb: (message: string) => void): Promise<UnlistenFn> => {
    if (!isTauri()) return Promise.resolve(() => {});
    return listen<string>("audio:error", (ev) => cb(ev.payload));
  },
};

export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "0:00";
  const totalSec = Math.floor(ms / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

export const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "Bass Boost": [6, 5.5, 4, 2, 0.5, 0, 0, 0.5, 1, 1.5],
  Vocal: [-2, -1.5, 0, 2, 4, 4.5, 3.5, 2, 0, -1],
  Rock: [4.5, 3.5, 1.5, -1, -1.5, 0.5, 2.5, 3.5, 4, 4.5],
  Electronic: [5, 4.5, 2, 0, -2, 0.5, 2, 4, 5, 5.5],
  Jazz: [2.5, 2, 1, 2, -1, -1, 0.5, 1.5, 2.5, 3],
  Pop: [-1, 1.5, 3.5, 4, 2.5, 0, -1, -0.5, 1.5, 2.5],
  Acoustic: [2, 1.5, 1, 0.5, 2, 2, 2.5, 3, 2.5, 1.5],
};

export const EQ_LABELS = ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
