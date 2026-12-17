import {
  FolderPlus,
  Heart,
  Home,
  Library,
  Link2,
  Plus,
  Radio,
  Search,
  Settings,
} from "lucide-react";
import type { ActiveView, Playlist, SpotifyAuthStatus } from "../types";
import { CoverArt } from "./CoverArt";

interface SidebarProps {
  activeView: ActiveView;
  onNavigate: (view: ActiveView) => void;
  localPlaylists: Playlist[];
  spotifyPlaylists: Playlist[];
  likedCount: number;
  spotifyStatus: SpotifyAuthStatus;
  onCreatePlaylist: () => void;
  onImportSpotifyPlaylist: () => void;
  onScanFolder: () => void;
}

export function Sidebar({
  activeView,
  onNavigate,
  localPlaylists,
  spotifyPlaylists,
  likedCount,
  spotifyStatus,
  onCreatePlaylist,
  onImportSpotifyPlaylist,
  onScanFolder,
}: SidebarProps) {
  const isNav = (t: ActiveView["type"]) => activeView.type === t;

  return (
    <aside className="sidebar">
      <div className="sidebar-card">
        <div className="brand-row">
          <div className="brand-logo" aria-hidden="true">
            R
          </div>
          <span className="brand-title">Rustify</span>
          <span className="brand-badge">Rust</span>
        </div>

        <nav className="nav-list" aria-label="Main navigation">
          <button
            type="button"
            className={`nav-item${isNav("home") ? " active" : ""}`}
            onClick={() => onNavigate({ type: "home" })}
          >
            <Home size={20} />
            <span>Home</span>
          </button>
          <button
            type="button"
            className={`nav-item${isNav("search") ? " active" : ""}`}
            onClick={() => onNavigate({ type: "search" })}
          >
            <Search size={20} />
            <span>Search</span>
          </button>
          <button
            type="button"
            className={`nav-item${isNav("library") ? " active" : ""}`}
            onClick={() => onNavigate({ type: "library" })}
          >
            <Library size={20} />
            <span>Local Library</span>
          </button>
          <button
            type="button"
            className={`nav-item${isNav("spotify") ? " active" : ""}`}
            onClick={() => onNavigate({ type: "spotify" })}
          >
            <Radio size={20} />
            <span>Spotify</span>
            {spotifyStatus.connected && (
              <span
                style={{
                  marginLeft: "auto",
                  width: 8,
                  height: 8,
                  borderRadius: "50%",
                  background: "var(--brand)",
                }}
                title="Connected to Spotify"
              />
            )}
          </button>
          <button
            type="button"
            className={`nav-item${isNav("settings") ? " active" : ""}`}
            onClick={() => onNavigate({ type: "settings" })}
          >
            <Settings size={20} />
            <span>Settings</span>
          </button>
        </nav>
      </div>

      <div className="sidebar-card sidebar-library">
        <div className="sidebar-lib-header">
          <span>Your Playlists</span>
          <div className="sidebar-lib-actions">
            <button
              type="button"
              className="icon-btn"
              onClick={onImportSpotifyPlaylist}
              title="Import Spotify Playlist Link"
              aria-label="Import Spotify playlist link"
            >
              <Link2 size={16} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onScanFolder}
              title="Scan Local Music Folder"
              aria-label="Scan local music folder"
            >
              <FolderPlus size={17} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onCreatePlaylist}
              title="Create Local Playlist"
              aria-label="Create local playlist"
            >
              <Plus size={18} />
            </button>
          </div>
        </div>

        <div className="playlist-scroll scroller">
          <button
            type="button"
            className={`playlist-item${isNav("liked") ? " active" : ""}`}
            onClick={() => onNavigate({ type: "liked" })}
          >
            <div
              className="cover-art"
              style={{
                width: 40,
                height: 40,
                background: "linear-gradient(135deg, #450af5, #c4efd9)",
                color: "#fff",
              }}
            >
              <Heart size={18} fill="currentColor" />
            </div>
            <div className="playlist-item-meta">
              <div className="playlist-item-name">Liked Songs</div>
              <div className="playlist-item-sub">Local • {likedCount} tracks</div>
            </div>
          </button>

          {localPlaylists.map((pl) => {
            const active = activeView.type === "playlist" && activeView.playlist.id === pl.id;
            return (
              <button
                key={pl.id}
                type="button"
                className={`playlist-item${active ? " active" : ""}`}
                onClick={() => onNavigate({ type: "playlist", playlist: pl })}
              >
                <CoverArt src={pl.cover_art} alt={pl.name} size={40} kind="playlist" />
                <div className="playlist-item-meta">
                  <div className="playlist-item-name">{pl.name}</div>
                  <div className="playlist-item-sub">Local • {pl.track_count} tracks</div>
                </div>
              </button>
            );
          })}

          {spotifyPlaylists.length > 0 && (
            <div
              style={{
                padding: "10px 8px 4px",
                fontSize: "0.72rem",
                fontWeight: 700,
                textTransform: "uppercase",
                letterSpacing: "0.06em",
                color: "var(--brand)",
              }}
            >
              Spotify Playlists
            </div>
          )}

          {spotifyPlaylists.map((pl) => {
            const active = activeView.type === "playlist" && activeView.playlist.id === pl.id;
            return (
              <button
                key={pl.id}
                type="button"
                className={`playlist-item${active ? " active" : ""}`}
                onClick={() => onNavigate({ type: "playlist", playlist: pl })}
              >
                <CoverArt src={pl.cover_art} alt={pl.name} size={40} kind="playlist" />
                <div className="playlist-item-meta">
                  <div className="playlist-item-name">{pl.name}</div>
                  <div className="playlist-item-sub">Spotify • {pl.track_count} tracks</div>
                </div>
              </button>
            );
          })}
        </div>
      </div>
    </aside>
  );
}
