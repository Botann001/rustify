import { useState } from "react";
import { FolderOpen, Play } from "lucide-react";
import { CoverArt } from "../components/CoverArt";
import { TrackList } from "../components/TrackList";
import type { ActiveView, AlbumSummary, ArtistSummary, Track } from "../types";

interface LibraryViewProps {
  tracks: Track[];
  artists: ArtistSummary[];
  albums: AlbumSummary[];
  currentTrackId?: string | null;
  isPlaying: boolean;
  onPlayQueue: (tracks: Track[], index: number) => void;
  onToggleLike: (track: Track) => void;
  onAddToQueue: (track: Track) => void;
  onOpenAddToPlaylist: (track: Track) => void;
  onNavigate: (view: ActiveView) => void;
  onScanFolder: () => void;
}

export function LibraryView({
  tracks,
  artists,
  albums,
  currentTrackId,
  isPlaying,
  onPlayQueue,
  onToggleLike,
  onAddToQueue,
  onOpenAddToPlaylist,
  onNavigate,
  onScanFolder,
}: LibraryViewProps) {
  const [tab, setTab] = useState<"tracks" | "albums" | "artists">("tracks");

  return (
    <div>
      <div className="hero-header amber">
        <div style={{ flex: 1 }}>
          <div className="hero-type">Local Collection</div>
          <h1 className="hero-title">Local Library</h1>
          <p className="hero-sub">
            {tracks.length} tracks • {albums.length} albums • {artists.length} artists
          </p>
        </div>
        <button type="button" className="btn-primary" onClick={onScanFolder}>
          <FolderOpen size={16} />
          Scan Folder
        </button>
      </div>

      <div className="action-bar">
        {tracks.length > 0 && (
          <button
            type="button"
            className="btn-play-circle"
            onClick={() => onPlayQueue(tracks, 0)}
            aria-label="Play all local tracks"
          >
            <Play size={22} fill="currentColor" style={{ marginLeft: 3 }} />
          </button>
        )}
        <div className="pill-tabs">
          <button
            type="button"
            className={`pill-tab${tab === "tracks" ? " active" : ""}`}
            onClick={() => setTab("tracks")}
          >
            Tracks ({tracks.length})
          </button>
          <button
            type="button"
            className={`pill-tab${tab === "albums" ? " active" : ""}`}
            onClick={() => setTab("albums")}
          >
            Albums ({albums.length})
          </button>
          <button
            type="button"
            className={`pill-tab${tab === "artists" ? " active" : ""}`}
            onClick={() => setTab("artists")}
          >
            Artists ({artists.length})
          </button>
        </div>
      </div>

      {tab === "tracks" && (
        <TrackList
          tracks={tracks}
          currentTrackId={currentTrackId}
          isPlaying={isPlaying}
          onPlayTrack={onPlayQueue}
          onToggleLike={onToggleLike}
          onAddToQueue={onAddToQueue}
          onOpenAddToPlaylist={onOpenAddToPlaylist}
          onClickArtist={(name) => {
            const found = artists.find((a) => a.name === name);
            if (found) onNavigate({ type: "artist", artist: found });
          }}
        />
      )}

      {tab === "albums" && (
        <div className="card-grid">
          {albums.map((album) => (
            <button
              key={album.id}
              type="button"
              className="media-card"
              onClick={() => onNavigate({ type: "album", album })}
            >
              <CoverArt src={album.cover_art} alt={album.title} size={140} kind="album" />
              <div className="media-card-title">{album.title}</div>
              <div className="media-card-sub">
                {album.artist} {album.year ? `• ${album.year}` : ""}
              </div>
            </button>
          ))}
        </div>
      )}

      {tab === "artists" && (
        <div className="card-grid">
          {artists.map((artist) => (
            <button
              key={artist.id}
              type="button"
              className="media-card"
              onClick={() => onNavigate({ type: "artist", artist })}
            >
              <CoverArt
                src={artist.cover_art}
                alt={artist.name}
                size={140}
                round
                kind="artist"
              />
              <div className="media-card-title">{artist.name}</div>
              <div className="media-card-sub">
                {artist.track_count} tracks • {artist.album_count} albums
              </div>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
