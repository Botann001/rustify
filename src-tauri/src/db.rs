use crate::models::{AlbumSummary, ArtistSummary, Playlist, Track};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Failed creating db dir: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("SQLite open error: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("SQLite memory error: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS folders (
                path TEXT PRIMARY KEY,
                added_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                track_number INTEGER,
                year INTEGER,
                genre TEXT,
                file_path TEXT UNIQUE,
                uri TEXT,
                cover_art TEXT,
                is_liked INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL,
                last_played_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                source TEXT NOT NULL DEFAULT 'local',
                cover_art TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL,
                track_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                added_at INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id),
                FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
            ",
        )
        .map_err(|e| format!("Schema init error: {e}"))?;
        Ok(())
    }

    pub fn add_folder(&self, folder_path: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO folders (path, added_at) VALUES (?1, ?2)",
            params![folder_path, Utc::now().timestamp()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn remove_folder(&self, folder_path: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM folders WHERE path = ?1", params![folder_path])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_folders(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT path FROM folders ORDER BY added_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(|e| e.to_string())?);
        }
        Ok(result)
    }

    /// Upserts a local track by its unique `file_path`. Returns true if newly inserted, false if updated.
    pub fn upsert_local_track(&self, track: &Track) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM tracks WHERE file_path = ?1",
                params![track.file_path],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        if let Some(id) = existing_id {
            conn.execute(
                "UPDATE tracks
                 SET title = ?1, artist = ?2, album = ?3, duration_ms = ?4,
                     track_number = ?5, year = ?6, genre = ?7, cover_art = ?8
                 WHERE id = ?9",
                params![
                    track.title,
                    track.artist,
                    track.album,
                    track.duration_ms as i64,
                    track.track_number,
                    track.year,
                    track.genre,
                    track.cover_art,
                    id,
                ],
            )
            .map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO tracks (
                    id, source, title, artist, album, duration_ms, track_number,
                    year, genre, file_path, uri, cover_art, is_liked, play_count, added_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    track.id,
                    track.source,
                    track.title,
                    track.artist,
                    track.album,
                    track.duration_ms as i64,
                    track.track_number,
                    track.year,
                    track.genre,
                    track.file_path,
                    track.uri,
                    track.cover_art,
                    if track.is_liked { 1 } else { 0 },
                    track.play_count as i64,
                    track.added_at,
                ],
            )
            .map_err(|e| e.to_string())?;
            Ok(true)
        }
    }

    fn row_to_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
        Ok(Track {
            id: row.get(0)?,
            source: row.get(1)?,
            title: row.get(2)?,
            artist: row.get(3)?,
            album: row.get(4)?,
            duration_ms: row.get::<_, i64>(5)? as u64,
            track_number: row.get(6)?,
            year: row.get(7)?,
            genre: row.get(8)?,
            file_path: row.get(9)?,
            uri: row.get(10)?,
            cover_art: row.get(11)?,
            is_liked: row.get::<_, i64>(12)? != 0,
            play_count: row.get::<_, i64>(13)? as u64,
            added_at: row.get(14)?,
        })
    }

    pub fn upsert_track_by_id(&self, track: &Track) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO tracks (
                id, source, title, artist, album, duration_ms, track_number,
                year, genre, file_path, uri, cover_art, is_liked, play_count, added_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                artist = excluded.artist,
                album = excluded.album,
                duration_ms = excluded.duration_ms,
                uri = COALESCE(excluded.uri, tracks.uri),
                cover_art = COALESCE(excluded.cover_art, tracks.cover_art)",
            params![
                track.id,
                track.source,
                track.title,
                track.artist,
                track.album,
                track.duration_ms as i64,
                track.track_number,
                track.year,
                track.genre,
                track.file_path,
                track.uri,
                track.cover_art,
                if track.is_liked { 1 } else { 0 },
                track.play_count as i64,
                track.added_at,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_all_tracks(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, source, title, artist, album, duration_ms, track_number,
                        year, genre, file_path, uri, cover_art, is_liked, play_count, added_at
                 FROM tracks
                 ORDER BY added_at DESC, artist ASC, album ASC, track_number ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], Self::row_to_track)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn get_recently_played(&self, limit: usize) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, source, title, artist, album, duration_ms, track_number,
                        year, genre, file_path, uri, cover_art, is_liked, play_count, added_at
                 FROM tracks
                 WHERE last_played_at IS NOT NULL
                 ORDER BY last_played_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64], Self::row_to_track)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn record_play(&self, track_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played_at = ?1 WHERE id = ?2",
            params![Utc::now().timestamp(), track_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_like_or_insert(&self, track: &Track) -> Result<bool, String> {
        self.upsert_track_by_id(track)?;
        self.toggle_like(&track.id)
    }

    pub fn toggle_like(&self, track_id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let current: i64 = conn
            .query_row(
                "SELECT is_liked FROM tracks WHERE id = ?1",
                params![track_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("Track not found: {e}"))?;
        let next = if current == 0 { 1 } else { 0 };
        conn.execute(
            "UPDATE tracks SET is_liked = ?1 WHERE id = ?2",
            params![next, track_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(next == 1)
    }

    pub fn search_local_tracks(&self, query: &str) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let pattern = format!("%{}%", query.trim());
        let mut stmt = conn
            .prepare(
                "SELECT id, source, title, artist, album, duration_ms, track_number,
                        year, genre, file_path, uri, cover_art, is_liked, play_count, added_at
                 FROM tracks
                 WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1 OR COALESCE(genre, '') LIKE ?1
                 ORDER BY play_count DESC, title ASC
                 LIMIT 200",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![pattern], Self::row_to_track)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn create_playlist(&self, name: &str, description: &str) -> Result<Playlist, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = format!("local-pl:{}", Uuid::new_v4());
        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO playlists (id, name, description, source, created_at) VALUES (?1, ?2, ?3, 'local', ?4)",
            params![id, name.trim(), description.trim(), now],
        )
        .map_err(|e| e.to_string())?;
        Ok(Playlist {
            id,
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            source: "local".to_string(),
            cover_art: None,
            track_count: 0,
            created_at: now,
        })
    }

    pub fn upsert_imported_playlist(
        &self,
        id: &str,
        name: &str,
        description: &str,
        cover_art: Option<&str>,
        tracks: &[Track],
    ) -> Result<Playlist, String> {
        for track in tracks {
            self.upsert_track_by_id(track)?;
        }

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO playlists (id, name, description, source, cover_art, created_at)
             VALUES (?1, ?2, ?3, 'local', ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                cover_art = COALESCE(excluded.cover_art, playlists.cover_art)",
            params![id, name.trim(), description.trim(), cover_art, now],
        )
        .map_err(|e| e.to_string())?;

        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;

        for (pos, track) in tracks.iter().enumerate() {
            conn.execute(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, added_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, track.id, pos as i64, now],
            )
            .map_err(|e| e.to_string())?;
        }

        Ok(Playlist {
            id: id.to_string(),
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            source: "local".to_string(),
            cover_art: cover_art.map(String::from),
            track_count: tracks.len(),
            created_at: now,
        })
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_playlists(&self) -> Result<Vec<Playlist>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.name, p.description, p.source,
                        COALESCE(p.cover_art, (
                            SELECT t.cover_art FROM playlist_tracks pt
                            JOIN tracks t ON t.id = pt.track_id
                            WHERE pt.playlist_id = p.id AND t.cover_art IS NOT NULL
                            ORDER BY pt.position ASC LIMIT 1
                        )) AS cover_art,
                        (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id) AS track_count,
                        p.created_at
                 FROM playlists p
                 ORDER BY p.created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    source: row.get(3)?,
                    cover_art: row.get(4)?,
                    track_count: row.get::<_, i64>(5)? as usize,
                    created_at: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn add_track_to_playlist(&self, playlist_id: &str, track_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let next_pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, added_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![playlist_id, track_id, next_pos, Utc::now().timestamp()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist_id, track_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT t.id, t.source, t.title, t.artist, t.album, t.duration_ms, t.track_number,
                        t.year, t.genre, t.file_path, t.uri, t.cover_art, t.is_liked, t.play_count, t.added_at
                 FROM playlist_tracks pt
                 JOIN tracks t ON t.id = pt.track_id
                 WHERE pt.playlist_id = ?1
                 ORDER BY pt.position ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![playlist_id], Self::row_to_track)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn delete_setting(&self, key: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM settings WHERE key = ?1", params![key])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn derive_artists_and_albums(tracks: &[Track]) -> (Vec<ArtistSummary>, Vec<AlbumSummary>) {
        let mut artist_map: HashMap<String, (usize, HashSet<String>, Option<String>, HashSet<String>)> =
            HashMap::new();
        let mut album_map: HashMap<(String, String), (usize, Option<String>, Option<u32>)> =
            HashMap::new();

        for t in tracks {
            let entry = artist_map
                .entry(t.artist.clone())
                .or_insert_with(|| (0, HashSet::new(), None, HashSet::new()));
            entry.0 += 1;
            entry.1.insert(t.album.clone());
            if entry.2.is_none() && t.cover_art.is_some() {
                entry.2 = t.cover_art.clone();
            }
            if let Some(g) = &t.genre {
                if !g.trim().is_empty() {
                    entry.3.insert(g.clone());
                }
            }

            let alb = album_map
                .entry((t.album.clone(), t.artist.clone()))
                .or_insert_with(|| (0, None, None));
            alb.0 += 1;
            if alb.1.is_none() && t.cover_art.is_some() {
                alb.1 = t.cover_art.clone();
            }
            if alb.2.is_none() && t.year.is_some() {
                alb.2 = t.year;
            }
        }

        let mut artists: Vec<ArtistSummary> = artist_map
            .into_iter()
            .map(|(name, (track_count, albums, cover_art, genres))| ArtistSummary {
                id: format!("local-artist:{}", name),
                name,
                source: "local".to_string(),
                cover_art,
                track_count,
                album_count: albums.len(),
                followers: None,
                genres: genres.into_iter().collect(),
            })
            .collect();
        artists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

        let mut albums: Vec<AlbumSummary> = album_map
            .into_iter()
            .map(|((title, artist), (track_count, cover_art, year))| AlbumSummary {
                id: format!("local-album:{}::{}", artist, title),
                title,
                artist,
                source: "local".to_string(),
                cover_art,
                year,
                track_count,
            })
            .collect();
        albums.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

        (artists, albums)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str, title: &str, artist: &str, album: &str, path: &str) -> Track {
        Track {
            id: id.to_string(),
            source: "local".to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            duration_ms: 180_000,
            track_number: Some(1),
            year: Some(2024),
            genre: Some("Electronic".to_string()),
            file_path: Some(path.to_string()),
            uri: None,
            cover_art: None,
            is_liked: false,
            play_count: 0,
            added_at: Utc::now().timestamp(),
        }
    }

    #[test]
    fn test_track_upsert_like_search_and_playlists() {
        let db = Database::open_in_memory().expect("in-memory db");
        let t1 = sample_track("local:1", "Midnight Rust", "Ferris", "Cargo Beats", "/music/a.mp3");
        let t2 = sample_track("local:2", "Borrow Checker Blues", "Ferris", "Cargo Beats", "/music/b.flac");

        assert!(db.upsert_local_track(&t1).unwrap());
        assert!(!db.upsert_local_track(&t1).unwrap()); // update existing by path
        assert!(db.upsert_local_track(&t2).unwrap());

        assert_eq!(db.get_all_tracks().unwrap().len(), 2);

        let liked = db.toggle_like("local:1").unwrap();
        assert!(liked);
        let found = db.search_local_tracks("Borrow").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "local:2");

        let pl = db.create_playlist("Coding Focus", "Rust vibes").unwrap();
        db.add_track_to_playlist(&pl.id, "local:1").unwrap();
        db.add_track_to_playlist(&pl.id, "local:2").unwrap();
        let pl_tracks = db.get_playlist_tracks(&pl.id).unwrap();
        assert_eq!(pl_tracks.len(), 2);

        db.remove_track_from_playlist(&pl.id, "local:1").unwrap();
        assert_eq!(db.get_playlist_tracks(&pl.id).unwrap().len(), 1);

        let (artists, albums) = Database::derive_artists_and_albums(&db.get_all_tracks().unwrap());
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].track_count, 2);
        assert_eq!(albums.len(), 1);
    }
}
