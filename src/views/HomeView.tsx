import { Disc3, FolderOpen, Globe, Play, Search } from "lucide-react";
import type {
  ActiveView,
  AlbumSummary,
  ArtistSummary,
  OnlineSearchResults,
  Playlist,
  Track,
} from "../types";
import { CoverArt } from "../components/CoverArt";

interface HomeViewProps {
  localTracks: Track[];
  recentlyPlayed: Track[];
  albums: AlbumSummary[];
  artists: ArtistSummary[];
  playlists: Playlist[];
  trending: OnlineSearchResults | null;
  trendingLoading: boolean;
  onPlayQueue: (tracks: Track[], index: number) => void;
  onNavigate: (view: ActiveView) => void;
  onScanFolder: () => void;
}

export function HomeView({
  localTracks,
  recentlyPlayed,
  albums,
  artists,
  playlists,
  trending,
  trendingLoading,
  onPlayQueue,
  onNavigate,
  onScanFolder,
}: HomeViewProps) {
  const hour = new Date().getHours();
  const greeting =
    hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";

  const quickPicks = playlists.slice(0, 6);

  return (
    <div>
      <div className="hero-header">
        <div style={{ flex: 1 }}>
          <div className="hero-type">Rustify Desktop • Free Online Stream + Rust DSP</div>
          <h1 className="hero-title">{greeting}</h1>
          <p className="hero-sub">
            Global Online Catalog (Deezer + Audius) • {localTracks.length} local tracks •{" "}
            {playlists.length} playlists
          </p>
        </div>
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
          <button
            type="button"
            className="btn-primary"
            onClick={() => onNavigate({ type: "search" })}
          >
            <Search size={16} />
            Search Online Songs
          </button>
          <button type="button" className="btn-secondary" onClick={onScanFolder}>
            <FolderOpen size={16} />
            Scan Local Folder
          </button>
        </div>
      </div>

      {quickPicks.length > 0 && (
        <>
          <div className="section-header">
            <h2 className="section-title">Your Playlists</h2>
          </div>
          <div className="quick-grid">
            {quickPicks.map((pl) => (
              <button
                key={pl.id}
                type="button"
                className="quick-tile"
                onClick={() => onNavigate({ type: "playlist", playlist: pl })}
              >
                <CoverArt src={pl.cover_art} alt={pl.name} size={56} kind="playlist" />
                <span className="quick-tile-title">{pl.name}</span>
              </button>
            ))}
          </div>
        </>
      )}

      {recentlyPlayed.length > 0 && (
        <>
          <div className="section-header">
            <h2 className="section-title">Recently Played</h2>
          </div>
          <div className="card-grid">
            {recentlyPlayed.slice(0, 8).map((track, idx) => (
              <button
                key={track.id}
                type="button"
                className="media-card"
                onClick={() => onPlayQueue(recentlyPlayed, idx)}
              >
                <CoverArt src={track.cover_art} alt={track.title} size={140} />
                <div className="media-card-title">{track.title}</div>
                <div className="media-card-sub">{track.artist}</div>
              </button>
            ))}
          </div>
        </>
      )}

      <div className="section-header">
        <h2 className="section-title" style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Globe size={18} color="var(--brand)" />
          Global Trending Now
        </h2>
        {trending && trending.tracks.length > 0 && (
          <button
            type="button"
            className="btn-primary"
            onClick={() => onPlayQueue(trending.tracks, 0)}
          >
            <Play size={15} fill="currentColor" />
            Play Chart
          </button>
        )}
      </div>

      {trendingLoading ? (
        <p className="settings-hint">Loading global charts from Deezer &amp; Audius...</p>
      ) : trending && trending.tracks.length > 0 ? (
        <>
          <div className="card-grid">
            {trending.tracks.slice(0, 12).map((track, idx) => (
              <button
                key={track.id}
                type="button"
                className="media-card"
                onClick={() => onPlayQueue(trending.tracks, idx)}
              >
                <CoverArt src={track.cover_art} alt={track.title} size={140} />
                <div className="media-card-title">{track.title}</div>
                <div className="media-card-sub">{track.artist}</div>
              </button>
            ))}
          </div>

          {trending.artists.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">Popular Artists</h2>
              </div>
              <div className="card-grid">
                {trending.artists.slice(0, 8).map((artist) => (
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
                    <div className="media-card-sub">Online Artist</div>
                  </button>
                ))}
              </div>
            </>
          )}

          {trending.albums.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">Trending Albums</h2>
              </div>
              <div className="card-grid">
                {trending.albums.slice(0, 8).map((album) => (
                  <button
                    key={album.id}
                    type="button"
                    className="media-card"
                    onClick={() => onNavigate({ type: "album", album })}
                  >
                    <CoverArt src={album.cover_art} alt={album.title} size={140} kind="album" />
                    <div className="media-card-title">{album.title}</div>
                    <div className="media-card-sub">{album.artist}</div>
                  </button>
                ))}
              </div>
            </>
          )}
        </>
      ) : (
        <p className="settings-hint">
          Could not load online charts (offline?). You can still scan &amp; play local music!
        </p>
      )}

      {albums.length > 0 && (
        <>
          <div className="section-header">
            <h2 className="section-title">Local Albums</h2>
            <button
              type="button"
              className="btn-secondary"
              onClick={() => onNavigate({ type: "library" })}
            >
              <Disc3 size={15} />
              View Local Library
            </button>
          </div>
          <div className="card-grid">
            {albums.slice(0, 8).map((album) => (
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
        </>
      )}

      {artists.length > 0 && (
        <>
          <div className="section-header">
            <h2 className="section-title">Local Artists</h2>
          </div>
          <div className="card-grid">
            {artists.slice(0, 8).map((artist) => (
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
                <div className="media-card-sub">{artist.track_count} tracks</div>
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
