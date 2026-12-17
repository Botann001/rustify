import { useEffect, useState } from "react";
import { Laptop2, Link2, Play, Radio, RefreshCw, Settings } from "lucide-react";
import { api } from "../api";
import { CoverArt } from "../components/CoverArt";
import { TrackList } from "../components/TrackList";
import type {
  ActiveView,
  Playlist,
  SpotifyAuthStatus,
  SpotifyDevice,
  Track,
} from "../types";

interface SpotifyViewProps {
  status: SpotifyAuthStatus;
  playlists: Playlist[];
  importedPlaylists: Playlist[];
  devices: SpotifyDevice[];
  selectedDeviceId: string;
  onSelectDevice: (id: string) => void;
  onRefreshSpotify: () => Promise<void>;
  onImportSpotifyPlaylist: (url: string) => Promise<void>;
  currentTrackId?: string | null;
  isPlaying: boolean;
  onPlayQueue: (tracks: Track[], index: number) => void;
  onAddToQueue: (track: Track) => void;
  onNavigate: (view: ActiveView) => void;
}

export function SpotifyView({
  status,
  playlists,
  importedPlaylists,
  devices,
  selectedDeviceId,
  onSelectDevice,
  onRefreshSpotify,
  onImportSpotifyPlaylist,
  currentTrackId,
  isPlaying,
  onPlayQueue,
  onAddToQueue,
  onNavigate,
}: SpotifyViewProps) {
  const [savedTracks, setSavedTracks] = useState<Track[]>([]);
  const [loading, setLoading] = useState(false);
  const [importUrl, setImportUrl] = useState("");
  const [importing, setImporting] = useState(false);

  useEffect(() => {
    if (!status.connected) return;
    setLoading(true);
    api
      .spotifyGetSavedTracks()
      .then(setSavedTracks)
      .catch(() => setSavedTracks([]))
      .finally(() => setLoading(false));
  }, [status.connected]);

  const handleImportSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!importUrl.trim()) return;
    setImporting(true);
    try {
      await onImportSpotifyPlaylist(importUrl.trim());
      setImportUrl("");
    } finally {
      setImporting(false);
    }
  };

  return (
    <div>
      <div className="hero-header">
        <CoverArt
          src={status.avatar_url}
          alt={status.display_name ?? "Spotify Hub"}
          size={140}
          round={status.connected}
          kind={status.connected ? "artist" : "playlist"}
        />
        <div style={{ flex: 1 }}>
          <div className="hero-type">
            Spotify Hub • {status.connected ? `Connected (${status.product?.toUpperCase() ?? "API"})` : "Public Playlist Sync (Free)"}
          </div>
          <h1 className="hero-title">
            {status.connected ? (status.display_name ?? "Spotify Account") : "Connect Spotify Playlists"}
          </h1>
          <p className="hero-sub">
            Impor playlist atau album Spotify kamu langsung via link (gratis, tanpa Premium!) —
            atau hubungkan Spotify Connect di Settings.
          </p>
        </div>
        {status.connected ? (
          <button type="button" className="btn-secondary" onClick={onRefreshSpotify}>
            <RefreshCw size={15} />
            Sync API
          </button>
        ) : (
          <button
            type="button"
            className="btn-secondary"
            onClick={() => onNavigate({ type: "settings" })}
          >
            <Settings size={15} />
            OAuth Settings
          </button>
        )}
      </div>

      <section className="settings-section">
        <h3 style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Link2 size={18} color="var(--brand)" />
          Connect / Import Playlist dari Link Spotify (Gratis • Tanpa Premium)
        </h3>
        <p className="settings-hint">
          Di Spotify, buka playlist atau album kamu (pastikan diset <strong>Public</strong>) → klik{" "}
          <strong>Share → Copy link to playlist</strong> → tempel di sini. Semua lagu akan masuk ke
          sidebar <strong>Your Playlists</strong> dan langsung bisa diputar penuh dengan 10-Band EQ,
          FFT Visualizer, dan Lirik Sinkron!
        </p>
        <form
          onSubmit={handleImportSubmit}
          style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}
        >
          <input
            type="text"
            className="dialog-input"
            style={{ flex: 1, minWidth: 260 }}
            placeholder="https://open.spotify.com/playlist/..."
            value={importUrl}
            onChange={(e) => setImportUrl(e.target.value)}
            required
          />
          <button
            type="submit"
            className="btn-primary"
            disabled={importing || !importUrl.trim()}
          >
            <Link2 size={15} />
            {importing ? "Mengimpor..." : "Import Playlist"}
          </button>
        </form>
      </section>

      {importedPlaylists.length > 0 && (
        <>
          <div className="section-header">
            <h2 className="section-title">
              Imported Spotify Playlists ({importedPlaylists.length})
            </h2>
          </div>
          <div className="card-grid" style={{ marginBottom: 24 }}>
            {importedPlaylists.map((pl) => (
              <button
                key={pl.id}
                type="button"
                className="media-card"
                onClick={() => onNavigate({ type: "playlist", playlist: pl })}
              >
                <CoverArt src={pl.cover_art} alt={pl.name} size={140} kind="playlist" />
                <div className="media-card-title">{pl.name}</div>
                <div className="media-card-sub">Spotify Sync • {pl.track_count} tracks</div>
              </button>
            ))}
          </div>
        </>
      )}

      {status.connected && (
        <>
          <div className="settings-section">
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
              <h3 style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <Laptop2 size={18} color="var(--brand)" />
                Spotify Connect Playback Devices
              </h3>
              <button type="button" className="btn-secondary" onClick={onRefreshSpotify}>
                Refresh Devices
              </button>
            </div>
            {devices.length === 0 ? (
              <p className="settings-hint">
                No active Spotify Connect device detected. Open Spotify on your PC, phone, or
                speaker to control playback from Rustify (requires Spotify Premium).
              </p>
            ) : (
              <div className="pill-tabs">
                {devices.map((dev) => (
                  <button
                    key={dev.id}
                    type="button"
                    className={`pill-tab${
                      (selectedDeviceId || devices.find((d) => d.is_active)?.id) === dev.id
                        ? " active"
                        : ""
                    }`}
                    onClick={() => onSelectDevice(dev.id)}
                  >
                    {dev.name} ({dev.device_type}){dev.is_active ? " • Active" : ""}
                  </button>
                ))}
              </div>
            )}
          </div>

          {playlists.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">Spotify API Playlists</h2>
              </div>
              <div className="card-grid">
                {playlists.map((pl) => (
                  <button
                    key={pl.id}
                    type="button"
                    className="media-card"
                    onClick={() => onNavigate({ type: "playlist", playlist: pl })}
                  >
                    <CoverArt src={pl.cover_art} alt={pl.name} size={140} kind="playlist" />
                    <div className="media-card-title">{pl.name}</div>
                    <div className="media-card-sub">{pl.track_count} tracks</div>
                  </button>
                ))}
              </div>
            </>
          )}

          <div className="section-header">
            <h2 className="section-title">Spotify Saved Tracks ({savedTracks.length})</h2>
            {savedTracks.length > 0 && (
              <button
                type="button"
                className="btn-primary"
                onClick={() => onPlayQueue(savedTracks, 0)}
              >
                <Play size={15} fill="currentColor" />
                Play on Spotify
              </button>
            )}
          </div>

          {loading ? (
            <p className="settings-hint">Loading Spotify saved tracks...</p>
          ) : (
            <TrackList
              tracks={savedTracks}
              currentTrackId={currentTrackId}
              isPlaying={isPlaying}
              onPlayTrack={onPlayQueue}
              onAddToQueue={onAddToQueue}
            />
          )}
        </>
      )}

      {!status.connected && importedPlaylists.length === 0 && (
        <div className="empty-state">
          <Radio size={38} color="var(--text-muted)" />
          <h3>Belum Ada Playlist Spotify yang Diimpor</h3>
          <p style={{ maxWidth: 460 }}>
            Tempel link playlist Spotify di kotak atas (misalnya playlist favoritmu sendiri atau{" "}
            <span className="code-pill">Today&apos;s Top Hits</span>) untuk langsung menyinkronkan
            semua lagunya ke Rustify!
          </p>
        </div>
      )}
    </div>
  );
}
