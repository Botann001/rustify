import { useEffect, useState } from "react";
import { Heart, Play, Trash2 } from "lucide-react";
import { api } from "../api";
import { CoverArt } from "../components/CoverArt";
import { TrackList } from "../components/TrackList";
import type { ActiveView, AlbumSummary, ArtistSummary, Playlist, Track } from "../types";

interface DetailCommonProps {
  likedIds: Set<string>;
  currentTrackId?: string | null;
  isPlaying: boolean;
  onPlayQueue: (tracks: Track[], index: number) => void;
  onToggleLike: (track: Track) => void;
  onAddToQueue: (track: Track) => void;
  onOpenAddToPlaylist: (track: Track) => void;
  onNavigate: (view: ActiveView) => void;
}

export function ArtistDetailView({
  artist,
  localTracks,
  localAlbums,
  ...common
}: {
  artist: ArtistSummary;
  localTracks: Track[];
  localAlbums: AlbumSummary[];
} & DetailCommonProps) {
  const [info, setInfo] = useState<ArtistSummary>(artist);
  const [tracks, setTracks] = useState<Track[]>([]);
  const [albums, setAlbums] = useState<AlbumSummary[]>([]);
  const [loading, setLoading] = useState(artist.source !== "local");

  useEffect(() => {
    let active = true;
    if (artist.source === "online") {
      setLoading(true);
      api
        .onlineGetArtistDetails(artist.id)
        .then(([a, t, al]) => {
          if (!active) return;
          setInfo(a);
          setTracks(t);
          setAlbums(al);
        })
        .catch(() => {})
        .finally(() => active && setLoading(false));
    } else if (artist.source === "spotify") {
      setLoading(true);
      api
        .spotifyGetArtistDetails(artist.id)
        .then(([a, t, al]) => {
          if (!active) return;
          setInfo(a);
          setTracks(t);
          setAlbums(al);
        })
        .catch(() => {})
        .finally(() => active && setLoading(false));
    } else {
      setInfo(artist);
      setTracks(localTracks.filter((t) => t.artist === artist.name));
      setAlbums(localAlbums.filter((a) => a.artist === artist.name));
      setLoading(false);
    }
    return () => {
      active = false;
    };
  }, [artist, localTracks, localAlbums]);

  return (
    <div>
      <div className="hero-header">
        <CoverArt src={info.cover_art} alt={info.name} size={180} round kind="artist" />
        <div>
          <div className="hero-type">
            {info.source === "online"
              ? "Online Artist"
              : info.source === "spotify"
                ? "Spotify Artist"
                : "Local Artist"}
          </div>
          <h1 className="hero-title">{info.name}</h1>
          <p className="hero-sub">
            {info.followers
              ? `${info.followers.toLocaleString()} fans`
              : `${tracks.length} tracks`}
            {info.genres.length > 0 ? ` • ${info.genres.slice(0, 3).join(", ")}` : ""}
          </p>
        </div>
      </div>

      <div className="action-bar">
        {tracks.length > 0 && (
          <button
            type="button"
            className="btn-play-circle"
            onClick={() => common.onPlayQueue(tracks, 0)}
            aria-label={`Play ${info.name}`}
          >
            <Play size={22} fill="currentColor" style={{ marginLeft: 3 }} />
          </button>
        )}
      </div>

      {loading ? (
        <p className="settings-hint">Loading artist catalog...</p>
      ) : (
        <>
          <div className="section-header">
            <h2 className="section-title">Popular Tracks</h2>
          </div>
          <TrackList
            tracks={tracks}
            likedIds={common.likedIds}
            currentTrackId={common.currentTrackId}
            isPlaying={common.isPlaying}
            onPlayTrack={common.onPlayQueue}
            onToggleLike={common.onToggleLike}
            onAddToQueue={common.onAddToQueue}
            onOpenAddToPlaylist={common.onOpenAddToPlaylist}
          />

          {albums.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">Discography</h2>
              </div>
              <div className="card-grid">
                {albums.map((album) => (
                  <button
                    key={album.id}
                    type="button"
                    className="media-card"
                    onClick={() => common.onNavigate({ type: "album", album })}
                  >
                    <CoverArt src={album.cover_art} alt={album.title} size={140} kind="album" />
                    <div className="media-card-title">{album.title}</div>
                    <div className="media-card-sub">
                      {album.year ?? "Album"} {album.track_count ? `• ${album.track_count} tracks` : ""}
                    </div>
                  </button>
                ))}
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}

export function AlbumDetailView({
  album,
  localTracks,
  ...common
}: {
  album: AlbumSummary;
  localTracks: Track[];
} & DetailCommonProps) {
  const [info, setInfo] = useState<AlbumSummary>(album);
  const [tracks, setTracks] = useState<Track[]>([]);
  const [loading, setLoading] = useState(album.source !== "local");

  useEffect(() => {
    let active = true;
    if (album.source === "online") {
      setLoading(true);
      api
        .onlineGetAlbumDetails(album.id)
        .then(([a, t]) => {
          if (!active) return;
          setInfo(a);
          setTracks(t);
        })
        .catch(() => {})
        .finally(() => active && setLoading(false));
    } else if (album.source === "spotify") {
      setLoading(true);
      api
        .spotifyGetAlbumDetails(album.id)
        .then(([a, t]) => {
          if (!active) return;
          setInfo(a);
          setTracks(t);
        })
        .catch(() => {})
        .finally(() => active && setLoading(false));
    } else {
      setInfo(album);
      const filtered = localTracks
        .filter((t) => t.album === album.title && t.artist === album.artist)
        .sort((a, b) => (a.track_number ?? 999) - (b.track_number ?? 999));
      setTracks(filtered);
      setLoading(false);
    }
    return () => {
      active = false;
    };
  }, [album, localTracks]);

  return (
    <div>
      <div className="hero-header amber">
        <CoverArt src={info.cover_art} alt={info.title} size={180} kind="album" />
        <div>
          <div className="hero-type">
            {info.source === "online"
              ? "Online Album"
              : info.source === "spotify"
                ? "Spotify Album"
                : "Local Album"}
          </div>
          <h1 className="hero-title">{info.title}</h1>
          <p className="hero-sub">
            {info.artist} {info.year ? `• ${info.year}` : ""} • {tracks.length} tracks
          </p>
        </div>
      </div>

      <div className="action-bar">
        {tracks.length > 0 && (
          <button
            type="button"
            className="btn-play-circle"
            onClick={() => common.onPlayQueue(tracks, 0)}
            aria-label={`Play ${info.title}`}
          >
            <Play size={22} fill="currentColor" style={{ marginLeft: 3 }} />
          </button>
        )}
      </div>

      {loading ? (
        <p className="settings-hint">Loading album tracks...</p>
      ) : (
        <TrackList
          tracks={tracks}
          likedIds={common.likedIds}
          currentTrackId={common.currentTrackId}
          isPlaying={common.isPlaying}
          onPlayTrack={common.onPlayQueue}
          onToggleLike={common.onToggleLike}
          onAddToQueue={common.onAddToQueue}
          onOpenAddToPlaylist={common.onOpenAddToPlaylist}
        />
      )}
    </div>
  );
}

export function PlaylistDetailView({
  playlist,
  onDeletePlaylist,
  onRefreshLibrary,
  ...common
}: {
  playlist: Playlist;
  onDeletePlaylist: (playlistId: string) => Promise<void>;
  onRefreshLibrary: () => Promise<void>;
} & DetailCommonProps) {
  const [tracks, setTracks] = useState<Track[]>([]);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const list =
        playlist.source === "spotify"
          ? await api.spotifyGetPlaylistTracks(playlist.id)
          : await api.getPlaylistTracks(playlist.id);
      setTracks(list);
    } catch {
      setTracks([]);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, [playlist.id]);

  return (
    <div>
      <div className="hero-header purple">
        <CoverArt src={playlist.cover_art} alt={playlist.name} size={180} kind="playlist" />
        <div>
          <div className="hero-type">
            {playlist.source === "spotify" ? "Spotify Playlist" : "Playlist"}
          </div>
          <h1 className="hero-title">{playlist.name}</h1>
          <p className="hero-sub">
            {playlist.description ? `${playlist.description} • ` : ""}
            {tracks.length} tracks
          </p>
        </div>
      </div>

      <div className="action-bar">
        {tracks.length > 0 && (
          <button
            type="button"
            className="btn-play-circle"
            onClick={() => common.onPlayQueue(tracks, 0)}
            aria-label={`Play ${playlist.name}`}
          >
            <Play size={22} fill="currentColor" style={{ marginLeft: 3 }} />
          </button>
        )}
        {playlist.source === "local" && (
          <button
            type="button"
            className="btn-danger"
            onClick={() => onDeletePlaylist(playlist.id)}
          >
            <Trash2 size={15} />
            Delete Playlist
          </button>
        )}
      </div>

      {loading ? (
        <p className="settings-hint">Loading playlist tracks...</p>
      ) : (
        <TrackList
          tracks={tracks}
          likedIds={common.likedIds}
          currentTrackId={common.currentTrackId}
          isPlaying={common.isPlaying}
          onPlayTrack={common.onPlayQueue}
          onToggleLike={common.onToggleLike}
          onAddToQueue={common.onAddToQueue}
          onOpenAddToPlaylist={common.onOpenAddToPlaylist}
          onRemoveFromPlaylist={
            playlist.source === "local"
              ? async (track) => {
                  await api.removeTrackFromPlaylist(playlist.id, track.id);
                  await load();
                  await onRefreshLibrary();
                }
              : undefined
          }
        />
      )}
    </div>
  );
}

export function LikedSongsView({
  tracks,
  ...common
}: { tracks: Track[] } & DetailCommonProps) {
  return (
    <div>
      <div className="hero-header purple">
        <div
          className="cover-art"
          style={{
            width: 180,
            height: 180,
            background: "linear-gradient(135deg, #450af5, #c4efd9)",
            color: "#fff",
          }}
        >
          <Heart size={70} fill="currentColor" />
        </div>
        <div>
          <div className="hero-type">Playlist</div>
          <h1 className="hero-title">Liked Songs</h1>
          <p className="hero-sub">{tracks.length} favorite tracks (Online &amp; Local)</p>
        </div>
      </div>

      <div className="action-bar">
        {tracks.length > 0 && (
          <button
            type="button"
            className="btn-play-circle"
            onClick={() => common.onPlayQueue(tracks, 0)}
            aria-label="Play liked songs"
          >
            <Play size={22} fill="currentColor" style={{ marginLeft: 3 }} />
          </button>
        )}
      </div>

      <TrackList
        tracks={tracks}
        likedIds={common.likedIds}
        currentTrackId={common.currentTrackId}
        isPlaying={common.isPlaying}
        onPlayTrack={common.onPlayQueue}
        onToggleLike={common.onToggleLike}
        onAddToQueue={common.onAddToQueue}
        onOpenAddToPlaylist={common.onOpenAddToPlaylist}
      />
    </div>
  );
}
