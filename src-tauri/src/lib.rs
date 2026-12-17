pub mod audio;
pub mod db;
pub mod library;
pub mod lyrics;
pub mod models;
pub mod online;
pub mod search;
pub mod spotify;

use crate::audio::AudioEngine;
use crate::db::Database;
use crate::models::{
    AlbumSummary, ArtistSummary, EqSettings, LibraryOverview, LyricsResult, NeuralSearchResponse,
    OnlineCapabilities, OnlineSearchResults, PlaybackState, Playlist, RepeatMode, ScanResult,
    SpotifyAuthStatus, SpotifyDevice, SpotifySearchResults, Track,
};
use crate::spotify::SpotifyClient;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub audio: AudioEngine,
    pub spotify: SpotifyClient,
    pub cache_dir: PathBuf,
}

// ---------- Local Library & Unified Likes/Playlists Commands ----------

#[tauri::command]
fn get_library_overview(state: State<'_, AppState>) -> Result<LibraryOverview, String> {
    let all_tracks = state.db.get_all_tracks()?;
    let local_only: Vec<Track> = all_tracks
        .iter()
        .filter(|t| t.source == "local")
        .cloned()
        .collect();
    let (artists, albums) = Database::derive_artists_and_albums(&local_only);
    let playlists = state.db.get_playlists()?;
    let folders = state.db.get_folders()?;
    Ok(LibraryOverview {
        tracks: all_tracks,
        artists,
        albums,
        playlists,
        folders,
    })
}

#[tauri::command]
async fn scan_music_folder(
    folder_path: String,
    state: State<'_, AppState>,
) -> Result<ScanResult, String> {
    let db = Arc::clone(&state.db);
    tokio::task::spawn_blocking(move || library::scan_folder(&db, &folder_path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn remove_music_folder(folder_path: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.remove_folder(&folder_path)
}

#[tauri::command]
fn search_local_library(query: String, state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.search_local_tracks(&query)
}

#[tauri::command]
fn get_recently_played(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_recently_played(20)
}

#[tauri::command]
fn toggle_track_like(track: Track, state: State<'_, AppState>) -> Result<bool, String> {
    state.db.toggle_like_or_insert(&track)
}

#[tauri::command]
fn create_playlist(
    name: String,
    description: String,
    state: State<'_, AppState>,
) -> Result<Playlist, String> {
    if name.trim().is_empty() {
        return Err("Playlist name cannot be empty".to_string());
    }
    state.db.create_playlist(&name, &description)
}

#[tauri::command]
fn delete_playlist(playlist_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.delete_playlist(&playlist_id)
}

#[tauri::command]
fn get_playlist_tracks(
    playlist_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<Track>, String> {
    state.db.get_playlist_tracks(&playlist_id)
}

#[tauri::command]
fn add_track_to_playlist(
    playlist_id: String,
    track: Track,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.upsert_track_by_id(&track)?;
    state.db.add_track_to_playlist(&playlist_id, &track.id)
}

#[tauri::command]
fn remove_track_from_playlist(
    playlist_id: String,
    track_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.remove_track_from_playlist(&playlist_id, &track_id)
}

// ---------- Free Online Catalog & Streaming Commands (Deezer + Audius + yt-dlp) ----------

#[tauri::command]
async fn online_get_trending() -> Result<OnlineSearchResults, String> {
    online::get_trending().await
}

#[tauri::command]
async fn online_search(query: String) -> Result<OnlineSearchResults, String> {
    online::search_online(&query).await
}

#[tauri::command]
async fn online_get_artist_details(
    artist_id: String,
) -> Result<(ArtistSummary, Vec<Track>, Vec<AlbumSummary>), String> {
    online::get_artist_details(&artist_id).await
}

#[tauri::command]
async fn online_get_album_details(
    album_id: String,
) -> Result<(AlbumSummary, Vec<Track>), String> {
    online::get_album_details(&album_id).await
}

#[tauri::command]
fn online_get_capabilities(state: State<'_, AppState>) -> OnlineCapabilities {
    online::check_capabilities(&state.cache_dir)
}

#[tauri::command]
fn online_clear_cache(state: State<'_, AppState>) -> Result<(), String> {
    online::clear_cache(&state.cache_dir)
}

#[tauri::command]
async fn import_spotify_playlist(
    url: String,
    state: State<'_, AppState>,
) -> Result<Playlist, String> {
    let imported = online::fetch_spotify_public_collection(&url).await?;
    state.db.upsert_imported_playlist(
        &imported.id,
        &imported.name,
        &imported.description,
        imported.cover_art.as_deref(),
        &imported.tracks,
    )
}

// ---------- Neural Instant Search Commands ----------

#[tauri::command]
fn neural_instant_search(
    query: String,
    state: State<'_, AppState>,
) -> Result<NeuralSearchResponse, String> {
    let all_tracks = state.db.get_all_tracks()?;
    let (artists, albums) = Database::derive_artists_and_albums(&all_tracks);
    Ok(search::rank_tracks(&query, all_tracks, artists, albums))
}

#[tauri::command]
async fn neural_full_search(
    query: String,
    include_online: bool,
    state: State<'_, AppState>,
) -> Result<NeuralSearchResponse, String> {
    let all_tracks = state.db.get_all_tracks()?;
    let (local_artists, local_albums) = Database::derive_artists_and_albums(&all_tracks);

    let online_res = if include_online && !query.trim().is_empty() {
        let analysis = search::analyze_query(&query);
        let primary = online::search_online(&analysis.online_search_query).await.ok();
        if analysis.is_mood_query {
            // Also fetch raw query if user typed e.g. "galau bernadya"
            let raw_res = online::search_online(&query).await.ok();
            match (primary, raw_res) {
                (Some(mut a), Some(b)) => {
                    a.tracks.extend(b.tracks);
                    a.artists.extend(b.artists);
                    a.albums.extend(b.albums);
                    Some(a)
                }
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            }
        } else {
            primary
        }
    } else {
        None
    };

    Ok(search::merge_and_rank(
        &query,
        all_tracks,
        local_artists,
        local_albums,
        online_res,
    ))
}

// ---------- Local & Online DSP Audio Engine & Equalizer Commands ----------

#[tauri::command]
fn audio_get_state(state: State<'_, AppState>) -> PlaybackState {
    state.audio.get_state()
}

#[tauri::command]
fn audio_play_queue(
    tracks: Vec<Track>,
    start_index: usize,
    state: State<'_, AppState>,
) -> Result<PlaybackState, String> {
    if let Some(t) = tracks.get(start_index) {
        if t.source == "local" || t.source == "online" {
            let _ = state.db.upsert_track_by_id(t);
            let _ = state.db.record_play(&t.id);
        }
    }
    state.audio.play_queue(tracks, start_index)
}

#[tauri::command]
fn audio_add_to_queue(track: Track, state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.add_to_queue(track)
}

#[tauri::command]
fn audio_toggle_play_pause(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.toggle_play_pause()
}

#[tauri::command]
fn audio_pause(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.pause()
}

#[tauri::command]
fn audio_stop(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.stop()
}

#[tauri::command]
fn audio_next(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    let next_state = state.audio.next_track()?;
    if let Some(t) = &next_state.current_track {
        if t.source == "local" || t.source == "online" {
            let _ = state.db.upsert_track_by_id(t);
            let _ = state.db.record_play(&t.id);
        }
    }
    Ok(next_state)
}

#[tauri::command]
fn audio_prev(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.prev_track()
}

#[tauri::command]
fn audio_seek(position_ms: u64, state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.seek(position_ms)
}

#[tauri::command]
fn audio_set_volume(volume: f32, state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.set_volume(volume)
}

#[tauri::command]
fn audio_toggle_mute(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.toggle_mute()
}

#[tauri::command]
fn audio_toggle_shuffle(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.toggle_shuffle()
}

#[tauri::command]
fn audio_cycle_repeat(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    state.audio.cycle_repeat()
}

#[tauri::command]
fn audio_get_eq(state: State<'_, AppState>) -> EqSettings {
    state.audio.get_eq()
}

#[tauri::command]
fn audio_set_eq(settings: EqSettings, state: State<'_, AppState>) -> Result<EqSettings, String> {
    let saved = state.audio.set_eq(settings);
    if let Ok(json) = serde_json::to_string(&saved) {
        let _ = state.db.set_setting("eq_settings", &json);
    }
    Ok(saved)
}

// ---------- Lyrics Commands ----------

#[tauri::command]
async fn get_lyrics(
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
    file_path: Option<String>,
) -> LyricsResult {
    lyrics::fetch_lyrics(&title, &artist, &album, duration_ms, file_path.as_deref()).await
}

// ---------- Spotify OAuth & Web API Commands ----------

#[tauri::command]
async fn spotify_get_status(state: State<'_, AppState>) -> Result<SpotifyAuthStatus, String> {
    state.spotify.get_auth_status().await
}

#[tauri::command]
fn spotify_save_client_id(client_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.save_client_id(&client_id)
}

#[tauri::command]
async fn spotify_login(
    client_id: String,
    state: State<'_, AppState>,
) -> Result<SpotifyAuthStatus, String> {
    state.spotify.authenticate_pkce(&client_id).await
}

#[tauri::command]
async fn spotify_disconnect(state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.disconnect().await
}

#[tauri::command]
async fn spotify_search(
    query: String,
    state: State<'_, AppState>,
) -> Result<SpotifySearchResults, String> {
    state.spotify.search(&query).await
}

#[tauri::command]
async fn spotify_get_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    state.spotify.get_user_playlists().await
}

#[tauri::command]
async fn spotify_get_saved_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.spotify.get_saved_tracks().await
}

#[tauri::command]
async fn spotify_get_playlist_tracks(
    playlist_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<Track>, String> {
    state.spotify.get_playlist_tracks(&playlist_id).await
}

#[tauri::command]
async fn spotify_get_artist_details(
    artist_id: String,
    state: State<'_, AppState>,
) -> Result<(ArtistSummary, Vec<Track>, Vec<AlbumSummary>), String> {
    state.spotify.get_artist_details(&artist_id).await
}

#[tauri::command]
async fn spotify_get_album_details(
    album_id: String,
    state: State<'_, AppState>,
) -> Result<(AlbumSummary, Vec<Track>), String> {
    state.spotify.get_album_details(&album_id).await
}

#[tauri::command]
async fn spotify_get_devices(state: State<'_, AppState>) -> Result<Vec<SpotifyDevice>, String> {
    state.spotify.get_devices().await
}

#[tauri::command]
async fn spotify_get_playback(state: State<'_, AppState>) -> Result<Option<PlaybackState>, String> {
    state.spotify.get_playback_state().await
}

#[tauri::command]
async fn spotify_play_uris(
    uris: Vec<String>,
    offset_index: usize,
    device_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let _ = state.audio.pause();
    state.spotify.play_uris(uris, offset_index, device_id).await
}

#[tauri::command]
async fn spotify_resume(state: State<'_, AppState>) -> Result<(), String> {
    let _ = state.audio.pause();
    state.spotify.resume().await
}

#[tauri::command]
async fn spotify_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.pause().await
}

#[tauri::command]
async fn spotify_next(state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.next().await
}

#[tauri::command]
async fn spotify_prev(state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.previous().await
}

#[tauri::command]
async fn spotify_seek(position_ms: u64, state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.seek(position_ms).await
}

#[tauri::command]
async fn spotify_set_volume(volume_percent: u32, state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.set_volume(volume_percent).await
}

#[tauri::command]
async fn spotify_set_shuffle(shuffle: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.set_shuffle(shuffle).await
}

#[tauri::command]
async fn spotify_set_repeat(mode: RepeatMode, state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.set_repeat(mode).await
}

#[tauri::command]
async fn spotify_add_to_queue(uri: String, state: State<'_, AppState>) -> Result<(), String> {
    state.spotify.add_to_queue(&uri).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| dirs::data_local_dir().unwrap_or_default().join("rustify"));
            let db_path = data_dir.join("rustify.db");
            let cache_dir = data_dir.join("stream_cache");
            let db =
                Arc::new(Database::open(&db_path).expect("Failed opening Rustify SQLite database"));

            let audio = AudioEngine::new(app.handle().clone(), cache_dir.clone());
            if let Ok(Some(eq_json)) = db.get_setting("eq_settings") {
                if let Ok(eq) = serde_json::from_str::<EqSettings>(&eq_json) {
                    audio.set_eq(eq);
                }
            }

            let spotify = SpotifyClient::new(Arc::clone(&db));

            app.manage(AppState {
                db,
                audio,
                spotify,
                cache_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_library_overview,
            scan_music_folder,
            remove_music_folder,
            search_local_library,
            get_recently_played,
            toggle_track_like,
            create_playlist,
            delete_playlist,
            get_playlist_tracks,
            add_track_to_playlist,
            remove_track_from_playlist,
            online_get_trending,
            online_search,
            online_get_artist_details,
            online_get_album_details,
            online_get_capabilities,
            online_clear_cache,
            import_spotify_playlist,
            neural_instant_search,
            neural_full_search,
            audio_get_state,
            audio_play_queue,
            audio_add_to_queue,
            audio_toggle_play_pause,
            audio_pause,
            audio_stop,
            audio_next,
            audio_prev,
            audio_seek,
            audio_set_volume,
            audio_toggle_mute,
            audio_toggle_shuffle,
            audio_cycle_repeat,
            audio_get_eq,
            audio_set_eq,
            get_lyrics,
            spotify_get_status,
            spotify_save_client_id,
            spotify_login,
            spotify_disconnect,
            spotify_search,
            spotify_get_playlists,
            spotify_get_saved_tracks,
            spotify_get_playlist_tracks,
            spotify_get_artist_details,
            spotify_get_album_details,
            spotify_get_devices,
            spotify_get_playback,
            spotify_play_uris,
            spotify_resume,
            spotify_pause,
            spotify_next,
            spotify_prev,
            spotify_seek,
            spotify_set_volume,
            spotify_set_shuffle,
            spotify_set_repeat,
            spotify_add_to_queue,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rustify");
}
