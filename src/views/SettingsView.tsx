import { useState } from "react";
import { FolderOpen, Globe, LogIn, LogOut, Radio, Trash2 } from "lucide-react";
import type { OnlineCapabilities, SpotifyAuthStatus } from "../types";

interface SettingsViewProps {
  spotifyStatus: SpotifyAuthStatus;
  onlineCaps: OnlineCapabilities | null;
  folders: string[];
  onSpotifyLogin: (clientId: string) => Promise<void>;
  onSpotifyDisconnect: () => Promise<void>;
  onClearStreamCache: () => Promise<void>;
  onScanFolder: () => Promise<void>;
  onRescanFolder: (folder: string) => Promise<void>;
  onRemoveFolder: (folder: string) => Promise<void>;
}

export function SettingsView({
  spotifyStatus,
  onlineCaps,
  folders,
  onSpotifyLogin,
  onSpotifyDisconnect,
  onClearStreamCache,
  onScanFolder,
  onRescanFolder,
  onRemoveFolder,
}: SettingsViewProps) {
  const [clientId, setClientId] = useState(spotifyStatus.client_id ?? "");
  const [authBusy, setAuthBusy] = useState(false);

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!clientId.trim()) return;
    setAuthBusy(true);
    try {
      await onSpotifyLogin(clientId.trim());
    } finally {
      setAuthBusy(false);
    }
  };

  return (
    <div style={{ maxWidth: 780 }}>
      <h1 className="section-title" style={{ fontSize: "1.7rem", marginBottom: 20 }}>
        Settings
      </h1>

      <section className="settings-section">
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <h3 style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Globe size={18} color="var(--brand)" />
            Free Online Streaming Engine (Deezer + Audius + Rust DSP)
          </h3>
          {onlineCaps && onlineCaps.cached_files > 0 && (
            <button type="button" className="btn-secondary" onClick={onClearStreamCache}>
              <Trash2 size={14} />
              Clear Cache ({onlineCaps.cache_size_mb} MB)
            </button>
          )}
        </div>
        <p className="settings-hint">
          Streams full-length songs from global search directly into Rustify&apos;s native
          10-Band Biquad Equalizer, FFT Visualizer, and LRCLIB Synced Lyrics — works completely
          free without Spotify Premium.
        </p>
        {onlineCaps && (
          <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
            <span className={`source-pill ${onlineCaps.yt_dlp_available ? "spotify" : "local"}`}>
              yt-dlp: {onlineCaps.yt_dlp_available ? "Ready (Full Tracks)" : "Not Found (30s Preview Fallback)"}
            </span>
            <span className={`source-pill ${onlineCaps.ffmpeg_available ? "spotify" : "local"}`}>
              ffmpeg: {onlineCaps.ffmpeg_available ? "Ready" : "Optional"}
            </span>
            <span className="source-pill local">
              Cached Streams: {onlineCaps.cached_files} ({onlineCaps.cache_size_mb} MB)
            </span>
          </div>
        )}
      </section>

      <section className="settings-section">
        <h3 style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Radio size={18} color="var(--brand)" />
          Spotify Integration (Optional • OAuth 2.0 PKCE)
        </h3>
        <p className="settings-hint">
          Optional: Connect a Spotify Developer App (requires an active Spotify Premium owner
          account under Spotify&apos;s 2026 Web API policy) with Redirect URI{" "}
          <span className="code-pill">http://127.0.0.1:8888/callback</span>.
        </p>

        {spotifyStatus.error && !spotifyStatus.connected && (
          <div
            role="alert"
            style={{
              background: "rgba(241, 94, 108, 0.14)",
              border: "1px solid rgba(241, 94, 108, 0.4)",
              color: "#ffb4bc",
              padding: "12px 14px",
              borderRadius: "var(--radius-sm)",
              fontSize: "0.84rem",
              lineHeight: 1.45,
            }}
          >
            <strong>Spotify API Error:</strong> {spotifyStatus.error}
          </div>
        )}

        {spotifyStatus.connected ? (
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 14,
              background: "rgba(29, 185, 84, 0.12)",
              border: "1px solid rgba(29, 185, 84, 0.3)",
              padding: "14px 16px",
              borderRadius: "var(--radius-sm)",
            }}
          >
            <div>
              <div style={{ fontWeight: 700 }}>
                Connected as {spotifyStatus.display_name ?? "Spotify User"}
              </div>
              <div className="settings-hint">
                {spotifyStatus.email ?? ""} • Plan:{" "}
                <strong>{spotifyStatus.product ?? "unknown"}</strong>
              </div>
            </div>
            <button type="button" className="btn-danger" onClick={onSpotifyDisconnect}>
              <LogOut size={15} />
              Disconnect
            </button>
          </div>
        ) : (
          <form onSubmit={handleLogin} style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div className="dialog-field">
              <label htmlFor="spotify-client-id">Spotify Client ID</label>
              <input
                id="spotify-client-id"
                className="dialog-input"
                type="text"
                placeholder="Paste your 32-character Spotify Client ID"
                value={clientId}
                onChange={(e) => setClientId(e.target.value)}
                required
              />
            </div>
            <div>
              <button
                type="submit"
                className="btn-primary"
                disabled={authBusy || !clientId.trim()}
              >
                <LogIn size={16} />
                {authBusy ? "Waiting for Browser Login..." : "Connect with Spotify"}
              </button>
            </div>
          </form>
        )}
      </section>

      <section className="settings-section">
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <h3 style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <FolderOpen size={18} color="var(--brand)" />
            Local Music Folders
          </h3>
          <button type="button" className="btn-primary" onClick={onScanFolder}>
            <FolderOpen size={15} />
            Add &amp; Scan Folder
          </button>
        </div>
        <p className="settings-hint">
          Supports MP3, FLAC, WAV, OGG, M4A, AAC, and OPUS with automatic ID3/Vorbis metadata
          and embedded/folder album artwork extraction.
        </p>

        {folders.length === 0 ? (
          <p className="settings-hint">No music folders scanned yet.</p>
        ) : (
          <div className="folder-list">
            {folders.map((folder) => (
              <div key={folder} className="folder-item">
                <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{folder}</span>
                <div style={{ display: "flex", gap: 8, flexShrink: 0 }}>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => onRescanFolder(folder)}
                  >
                    Rescan
                  </button>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => onRemoveFolder(folder)}
                    title="Remove folder from list"
                    aria-label="Remove folder"
                  >
                    <Trash2 size={16} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="settings-section">
        <h3>Keyboard Shortcuts</h3>
        <p className="settings-hint">
          <span className="code-pill">Space</span> Play / Pause •{" "}
          <span className="code-pill">←</span> / <span className="code-pill">→</span> Seek ±5s •{" "}
          <span className="code-pill">M</span> Mute / Unmute
        </p>
      </section>
    </div>
  );
}
