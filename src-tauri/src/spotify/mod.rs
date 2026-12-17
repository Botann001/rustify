use crate::db::Database;
use crate::models::{
    AlbumSummary, ArtistSummary, PlaybackState, Playlist, RepeatMode, SpotifyAuthStatus,
    SpotifyDevice, SpotifySearchResults, Track,
};
use base64::Engine;
use chrono::Utc;
use rand::Rng;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

pub const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";
const SPOTIFY_SCOPES: &str = "user-read-private user-read-email user-library-read user-library-modify playlist-read-private playlist-read-collaborative playlist-modify-public playlist-modify-private user-read-playback-state user-modify-playback-state user-read-currently-playing user-read-recently-played";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredToken {
    client_id: String,
    access_token: String,
    refresh_token: String,
    expires_at: i64,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
}

pub struct SpotifyClient {
    http: Client,
    db: Arc<Database>,
    token: Mutex<Option<StoredToken>>,
}

impl SpotifyClient {
    pub fn new(db: Arc<Database>) -> Self {
        let saved = db
            .get_setting("spotify_token")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<StoredToken>(&raw).ok());

        Self {
            http: Client::new(),
            db,
            token: Mutex::new(saved),
        }
    }

    pub fn save_client_id(&self, client_id: &str) -> Result<(), String> {
        let trimmed = client_id.trim();
        if trimmed.is_empty() {
            return Err("Client ID cannot be empty".to_string());
        }
        self.db.set_setting("spotify_client_id", trimmed)
    }

    pub fn get_client_id(&self) -> Option<String> {
        self.db.get_setting("spotify_client_id").ok().flatten()
    }

    pub async fn disconnect(&self) -> Result<(), String> {
        let mut guard = self.token.lock().await;
        *guard = None;
        self.db.delete_setting("spotify_token")?;
        Ok(())
    }

    /// Starts the OAuth 2.0 PKCE flow: binds 127.0.0.1:8888, opens browser URL via return value or spawns waiter.
    pub async fn authenticate_pkce(&self, client_id: &str) -> Result<SpotifyAuthStatus, String> {
        let cid = client_id.trim().to_string();
        if cid.is_empty() {
            return Err("Spotify Client ID is required".to_string());
        }
        self.save_client_id(&cid)?;

        let verifier = generate_code_verifier();
        let challenge = compute_code_challenge(&verifier);
        let state_nonce = generate_code_verifier()[..24].to_string();

        let auth_url = format!(
            "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}",
            urlencoding::encode(&cid),
            urlencoding::encode(SPOTIFY_SCOPES),
            urlencoding::encode(SPOTIFY_REDIRECT_URI),
            urlencoding::encode(&challenge),
            urlencoding::encode(&state_nonce),
        );

        let listener = TcpListener::bind("127.0.0.1:8888")
            .await
            .map_err(|e| format!("Failed to bind local OAuth callback port 8888: {e}"))?;

        // Open default system browser on Windows/macOS/Linux
        open_browser_url(&auth_url)?;

        // Wait up to 3 minutes for the OAuth redirect callback
        let code = tokio::time::timeout(
            std::time::Duration::from_secs(180),
            wait_for_oauth_code(listener, &state_nonce),
        )
        .await
        .map_err(|_| "Spotify login timed out (3 minutes)".to_string())??;

        // Exchange authorization code for access + refresh token
        let resp = self
            .http
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code.as_str()),
                ("redirect_uri", SPOTIFY_REDIRECT_URI),
                ("client_id", cid.as_str()),
                ("code_verifier", verifier.as_str()),
            ])
            .send()
            .await
            .map_err(|e| format!("Token request failed: {e}"))?;

        if !resp.status().is_success() {
            let err_txt = resp.text().await.unwrap_or_default();
            return Err(format!("Spotify token exchange failed: {err_txt}"));
        }

        let tok: TokenResponse = resp
            .json()
            .await
            .map_err(|e| format!("Invalid token JSON: {e}"))?;

        let stored = StoredToken {
            client_id: cid,
            access_token: tok.access_token,
            refresh_token: tok.refresh_token.unwrap_or_default(),
            expires_at: Utc::now().timestamp() + tok.expires_in - 60,
        };

        let serialized = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
        self.db.set_setting("spotify_token", &serialized)?;
        {
            let mut guard = self.token.lock().await;
            *guard = Some(stored);
        }

        self.get_auth_status().await
    }

    async fn ensure_access_token(&self) -> Result<String, String> {
        let maybe_token = { self.token.lock().await.clone() };
        let current = maybe_token.ok_or_else(|| "Not connected to Spotify".to_string())?;

        if Utc::now().timestamp() < current.expires_at {
            return Ok(current.access_token);
        }

        if current.refresh_token.is_empty() {
            return Err("Spotify session expired. Please reconnect.".to_string());
        }

        let resp = self
            .http
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", current.refresh_token.as_str()),
                ("client_id", current.client_id.as_str()),
            ])
            .send()
            .await
            .map_err(|e| format!("Token refresh failed: {e}"))?;

        if !resp.status().is_success() {
            return Err("Spotify token refresh rejected. Please log in again.".to_string());
        }

        let tok: TokenResponse = resp.json().await.map_err(|e| e.to_string())?;
        let updated = StoredToken {
            client_id: current.client_id,
            access_token: tok.access_token.clone(),
            refresh_token: tok.refresh_token.unwrap_or(current.refresh_token),
            expires_at: Utc::now().timestamp() + tok.expires_in - 60,
        };
        let serialized = serde_json::to_string(&updated).map_err(|e| e.to_string())?;
        self.db.set_setting("spotify_token", &serialized)?;
        {
            let mut guard = self.token.lock().await;
            *guard = Some(updated);
        }
        Ok(tok.access_token)
    }

    async fn api_get(&self, path: &str) -> Result<Value, String> {
        let token = self.ensure_access_token().await?;
        let url = format!("https://api.spotify.com/v1{}", path);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("Spotify API error: {e}"))?;

        if resp.status().as_u16() == 204 {
            return Ok(Value::Null);
        }
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("Spotify API {status}: {text}"));
        }
        resp.json::<Value>().await.map_err(|e| e.to_string())
    }

    async fn api_send(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<(), String> {
        let token = self.ensure_access_token().await?;
        let url = format!("https://api.spotify.com/v1{}", path);
        let mut req = self.http.request(method, &url).bearer_auth(&token);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Spotify request failed: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("Spotify API {status}: {text}"));
        }
        Ok(())
    }

    pub async fn get_auth_status(&self) -> Result<SpotifyAuthStatus, String> {
        let cid = self.get_client_id();
        let has_token = self.token.lock().await.is_some();
        if !has_token {
            return Ok(SpotifyAuthStatus {
                connected: false,
                client_id: cid,
                ..Default::default()
            });
        }

        match self.api_get("/me").await {
            Ok(me) => Ok(SpotifyAuthStatus {
                connected: true,
                client_id: cid,
                display_name: me["display_name"].as_str().map(String::from),
                email: me["email"].as_str().map(String::from),
                product: me["product"].as_str().map(String::from),
                avatar_url: me["images"]
                    .as_array()
                    .and_then(|arr| arr.first())
                    .and_then(|img| img["url"].as_str())
                    .map(String::from),
                error: None,
            }),
            Err(err) => Ok(SpotifyAuthStatus {
                connected: false,
                client_id: cid,
                error: Some(err),
                ..Default::default()
            }),
        }
    }

    pub async fn search(&self, query: &str) -> Result<SpotifySearchResults, String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SpotifySearchResults::default());
        }
        let path = format!(
            "/search?q={}&type=track,artist,album,playlist&limit=15",
            urlencoding::encode(q)
        );
        let data = self.api_get(&path).await?;

        let tracks = data["tracks"]["items"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_track).collect())
            .unwrap_or_default();

        let artists = data["artists"]["items"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_artist).collect())
            .unwrap_or_default();

        let albums = data["albums"]["items"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_album).collect())
            .unwrap_or_default();

        let playlists = data["playlists"]["items"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_playlist).collect())
            .unwrap_or_default();

        Ok(SpotifySearchResults {
            tracks,
            artists,
            albums,
            playlists,
        })
    }

    pub async fn get_user_playlists(&self) -> Result<Vec<Playlist>, String> {
        let data = self.api_get("/me/playlists?limit=50").await?;
        let playlists = data["items"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_playlist).collect())
            .unwrap_or_default();
        Ok(playlists)
    }

    pub async fn get_saved_tracks(&self) -> Result<Vec<Track>, String> {
        let data = self.api_get("/me/tracks?limit=50").await?;
        let tracks = data["items"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let mut t = parse_spotify_track(&item["track"])?;
                        t.is_liked = true;
                        Some(t)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(tracks)
    }

    pub async fn get_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>, String> {
        let raw_id = playlist_id.strip_prefix("spotify-pl:").unwrap_or(playlist_id);
        let data = self
            .api_get(&format!("/playlists/{}/tracks?limit=100", raw_id))
            .await?;
        let tracks = data["items"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| parse_spotify_track(&item["track"]))
                    .collect()
            })
            .unwrap_or_default();
        Ok(tracks)
    }

    pub async fn get_artist_details(
        &self,
        artist_id: &str,
    ) -> Result<(ArtistSummary, Vec<Track>, Vec<AlbumSummary>), String> {
        let raw_id = artist_id
            .strip_prefix("spotify-artist:")
            .unwrap_or(artist_id);
        let artist_val = self.api_get(&format!("/artists/{}", raw_id)).await?;
        let artist = parse_spotify_artist(&artist_val)
            .ok_or_else(|| "Invalid artist payload".to_string())?;

        let top_val = self
            .api_get(&format!("/artists/{}/top-tracks", raw_id))
            .await?;
        let top_tracks = top_val["tracks"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_track).collect())
            .unwrap_or_default();

        let albums_val = self
            .api_get(&format!(
                "/artists/{}/albums?include_groups=album,single&limit=20",
                raw_id
            ))
            .await?;
        let albums = albums_val["items"]
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_spotify_album).collect())
            .unwrap_or_default();

        Ok((artist, top_tracks, albums))
    }

    pub async fn get_album_details(
        &self,
        album_id: &str,
    ) -> Result<(AlbumSummary, Vec<Track>), String> {
        let raw_id = album_id.strip_prefix("spotify-album:").unwrap_or(album_id);
        let val = self.api_get(&format!("/albums/{}", raw_id)).await?;
        let album =
            parse_spotify_album(&val).ok_or_else(|| "Invalid album payload".to_string())?;

        let tracks = val["tracks"]["items"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let id = item["id"].as_str()?;
                        let title = item["name"].as_str()?.to_string();
                        let artist = item["artists"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|x| x["name"].as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                            .unwrap_or_else(|| album.artist.clone());
                        Some(Track {
                            id: format!("spotify:{}", id),
                            source: "spotify".to_string(),
                            title,
                            artist,
                            album: album.title.clone(),
                            duration_ms: item["duration_ms"].as_u64().unwrap_or(0),
                            track_number: item["track_number"].as_u64().map(|n| n as u32),
                            year: album.year,
                            genre: None,
                            file_path: None,
                            uri: item["uri"].as_str().map(String::from),
                            cover_art: album.cover_art.clone(),
                            is_liked: false,
                            play_count: 0,
                            added_at: 0,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok((album, tracks))
    }

    pub async fn get_devices(&self) -> Result<Vec<SpotifyDevice>, String> {
        let val = self.api_get("/me/player/devices").await?;
        let devices = val["devices"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|d| {
                        Some(SpotifyDevice {
                            id: d["id"].as_str()?.to_string(),
                            name: d["name"].as_str()?.to_string(),
                            device_type: d["type"].as_str().unwrap_or("Computer").to_string(),
                            is_active: d["is_active"].as_bool().unwrap_or(false),
                            volume_percent: d["volume_percent"].as_u64().map(|v| v as u32),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(devices)
    }

    pub async fn get_playback_state(&self) -> Result<Option<PlaybackState>, String> {
        let val = self.api_get("/me/player").await?;
        if val.is_null() {
            return Ok(None);
        }
        let current_track = parse_spotify_track(&val["item"]);
        let duration_ms = current_track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        let repeat_mode = match val["repeat_state"].as_str().unwrap_or("off") {
            "track" => RepeatMode::One,
            "context" => RepeatMode::All,
            _ => RepeatMode::Off,
        };
        let vol_pct = val["device"]["volume_percent"].as_u64().unwrap_or(80) as f32 / 100.0;

        Ok(Some(PlaybackState {
            is_playing: val["is_playing"].as_bool().unwrap_or(false),
            current_track,
            position_ms: val["progress_ms"].as_u64().unwrap_or(0),
            duration_ms,
            volume: vol_pct,
            muted: vol_pct <= 0.001,
            shuffle: val["shuffle_state"].as_bool().unwrap_or(false),
            repeat_mode,
            queue: Vec::new(),
            queue_index: 0,
            backend: "spotify".to_string(),
        }))
    }

    pub async fn play_uris(
        &self,
        uris: Vec<String>,
        offset_index: usize,
        device_id: Option<String>,
    ) -> Result<(), String> {
        let mut path = "/me/player/play".to_string();
        if let Some(dev) = device_id {
            if !dev.is_empty() {
                path.push_str(&format!("?device_id={}", urlencoding::encode(&dev)));
            }
        }
        let body = serde_json::json!({
            "uris": uris,
            "offset": { "position": offset_index }
        });
        self.api_send(reqwest::Method::PUT, &path, Some(body)).await
    }

    pub async fn resume(&self) -> Result<(), String> {
        self.api_send(reqwest::Method::PUT, "/me/player/play", None)
            .await
    }

    pub async fn pause(&self) -> Result<(), String> {
        self.api_send(reqwest::Method::PUT, "/me/player/pause", None)
            .await
    }

    pub async fn next(&self) -> Result<(), String> {
        self.api_send(reqwest::Method::POST, "/me/player/next", None)
            .await
    }

    pub async fn previous(&self) -> Result<(), String> {
        self.api_send(reqwest::Method::POST, "/me/player/previous", None)
            .await
    }

    pub async fn seek(&self, position_ms: u64) -> Result<(), String> {
        self.api_send(
            reqwest::Method::PUT,
            &format!("/me/player/seek?position_ms={}", position_ms),
            None,
        )
        .await
    }

    pub async fn set_volume(&self, volume_percent: u32) -> Result<(), String> {
        let clamped = volume_percent.min(100);
        self.api_send(
            reqwest::Method::PUT,
            &format!("/me/player/volume?volume_percent={}", clamped),
            None,
        )
        .await
    }

    pub async fn set_shuffle(&self, shuffle: bool) -> Result<(), String> {
        self.api_send(
            reqwest::Method::PUT,
            &format!("/me/player/shuffle?state={}", shuffle),
            None,
        )
        .await
    }

    pub async fn set_repeat(&self, mode: RepeatMode) -> Result<(), String> {
        let state = match mode {
            RepeatMode::Off => "off",
            RepeatMode::All => "context",
            RepeatMode::One => "track",
        };
        self.api_send(
            reqwest::Method::PUT,
            &format!("/me/player/repeat?state={}", state),
            None,
        )
        .await
    }

    pub async fn add_to_queue(&self, uri: &str) -> Result<(), String> {
        self.api_send(
            reqwest::Method::POST,
            &format!("/me/player/queue?uri={}", urlencoding::encode(uri)),
            None,
        )
        .await
    }
}

fn parse_spotify_track(v: &Value) -> Option<Track> {
    let id = v["id"].as_str()?;
    let title = v["name"].as_str()?.to_string();
    let artist = v["artists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album = v["album"]["name"]
        .as_str()
        .unwrap_or("Unknown Album")
        .to_string();
    let cover_art = v["album"]["images"]
        .as_array()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img["url"].as_str())
        .map(String::from);
    let year = v["album"]["release_date"]
        .as_str()
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<u32>().ok());

    Some(Track {
        id: format!("spotify:{}", id),
        source: "spotify".to_string(),
        title,
        artist,
        album,
        duration_ms: v["duration_ms"].as_u64().unwrap_or(0),
        track_number: v["track_number"].as_u64().map(|n| n as u32),
        year,
        genre: None,
        file_path: None,
        uri: v["uri"].as_str().map(String::from),
        cover_art,
        is_liked: false,
        play_count: 0,
        added_at: 0,
    })
}

fn parse_spotify_artist(v: &Value) -> Option<ArtistSummary> {
    let id = v["id"].as_str()?;
    let name = v["name"].as_str()?.to_string();
    let cover_art = v["images"]
        .as_array()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img["url"].as_str())
        .map(String::from);
    let genres = v["genres"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    Some(ArtistSummary {
        id: format!("spotify-artist:{}", id),
        name,
        source: "spotify".to_string(),
        cover_art,
        track_count: 0,
        album_count: 0,
        followers: v["followers"]["total"].as_u64(),
        genres,
    })
}

fn parse_spotify_album(v: &Value) -> Option<AlbumSummary> {
    let id = v["id"].as_str()?;
    let title = v["name"].as_str()?.to_string();
    let artist = v["artists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let cover_art = v["images"]
        .as_array()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img["url"].as_str())
        .map(String::from);
    let year = v["release_date"]
        .as_str()
        .and_then(|d| d.get(0..4))
        .and_then(|y| y.parse::<u32>().ok());

    Some(AlbumSummary {
        id: format!("spotify-album:{}", id),
        title,
        artist,
        source: "spotify".to_string(),
        cover_art,
        year,
        track_count: v["total_tracks"].as_u64().unwrap_or(0) as usize,
    })
}

fn parse_spotify_playlist(v: &Value) -> Option<Playlist> {
    if v.is_null() {
        return None;
    }
    let id = v["id"].as_str()?;
    let name = v["name"].as_str()?.to_string();
    let description = v["description"].as_str().unwrap_or("").to_string();
    let cover_art = v["images"]
        .as_array()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img["url"].as_str())
        .map(String::from);
    let track_count = v["tracks"]["total"].as_u64().unwrap_or(0) as usize;
    Some(Playlist {
        id: format!("spotify-pl:{}", id),
        name,
        description,
        source: "spotify".to_string(),
        cover_art,
        track_count,
        created_at: 0,
    })
}

pub fn generate_code_verifier() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut rng = rand::thread_rng();
    (0..64)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

pub fn compute_code_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let digest = hasher.finalize();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

async fn wait_for_oauth_code(listener: TcpListener, expected_state: &str) -> Result<String, String> {
    let (mut socket, _) = listener
        .accept()
        .await
        .map_err(|e| format!("OAuth callback accept error: {e}"))?;
    let mut buf = vec![0u8; 4096];
    let n = socket
        .read(&mut buf)
        .await
        .map_err(|e| format!("OAuth callback read error: {e}"))?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let first_line = request.lines().next().unwrap_or("");
    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("/");
    let full_url = format!("http://127.0.0.1:8888{}", path_and_query);
    let parsed = url::Url::parse(&full_url).map_err(|e| format!("Callback URL parse error: {e}"))?;

    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;

    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }

    let (status_line, html_body) = if let Some(err) = error {
        (
            "HTTP/1.1 400 Bad Request",
            format!("<html><body style='background:#121212;color:#fff;font-family:sans-serif;text-align:center;padding:48px'><h2>Spotify Authorization Cancelled</h2><p>{err}</p><p>You can close this tab.</p></body></html>"),
        )
    } else if state.as_deref() != Some(expected_state) || code.is_none() {
        (
            "HTTP/1.1 400 Bad Request",
            "<html><body style='background:#121212;color:#fff;font-family:sans-serif;text-align:center;padding:48px'><h2>Invalid OAuth State</h2><p>Please try logging in again from Rustify.</p></body></html>".to_string(),
        )
    } else {
        (
            "HTTP/1.1 200 OK",
            "<html><body style='background:#121212;color:#1DB954;font-family:sans-serif;text-align:center;padding:48px'><h1>Connected to Rustify!</h1><p style='color:#ccc'>You can close this window and return to Rustify.</p></body></html>".to_string(),
        )
    };

    let response = format!(
        "{}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status_line,
        html_body.len(),
        html_body
    );
    let _ = socket.write_all(response.as_bytes()).await;

    if state.as_deref() != Some(expected_state) {
        return Err("OAuth state mismatch".to_string());
    }
    code.ok_or_else(|| "No authorization code received from Spotify".to_string())
}

fn open_browser_url(url: &str) -> Result<(), String> {
    tauri_plugin_opener::open_url(url, None::<&str>)
        .map_err(|e| format!("Failed opening browser: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pkce_verifier_and_challenge() {
        let verifier = generate_code_verifier();
        assert_eq!(verifier.len(), 64);
        // RFC 7636 Appendix B known vector
        let known_verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = compute_code_challenge(known_verifier);
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
