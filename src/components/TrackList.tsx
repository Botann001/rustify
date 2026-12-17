import { Heart, ListPlus, Play, Plus, Trash2 } from "lucide-react";
import { formatDuration } from "../api";
import type { Track } from "../types";
import { CoverArt } from "./CoverArt";

interface TrackListProps {
  tracks: Track[];
  currentTrackId?: string | null;
  isPlaying: boolean;
  likedIds?: Set<string>;
  onPlayTrack: (tracks: Track[], index: number) => void;
  onToggleLike?: (track: Track) => void;
  onAddToQueue: (track: Track) => void;
  onOpenAddToPlaylist?: (track: Track) => void;
  onRemoveFromPlaylist?: (track: Track) => void;
  onClickArtist?: (artistName: string, source: Track["source"]) => void;
}

export function TrackList({
  tracks,
  currentTrackId,
  isPlaying,
  likedIds,
  onPlayTrack,
  onToggleLike,
  onAddToQueue,
  onOpenAddToPlaylist,
  onRemoveFromPlaylist,
  onClickArtist,
}: TrackListProps) {
  if (tracks.length === 0) {
    return (
      <div className="empty-state">
        <p>No tracks found in this list yet.</p>
      </div>
    );
  }

  return (
    <div className="track-table">
      <div className="track-header">
        <span>#</span>
        <span>Title</span>
        <span>Album</span>
        <span style={{ textAlign: "right" }}>Actions</span>
        <span style={{ textAlign: "right" }}>Time</span>
      </div>
      {tracks.map((track, idx) => {
        const isCurrent = currentTrackId === track.id;
        return (
          <div
            key={`${track.id}-${idx}`}
            className={`track-row${isCurrent ? " active" : ""}`}
            onDoubleClick={() => onPlayTrack(tracks, idx)}
          >
            <div className="track-idx">
              {isCurrent && isPlaying ? (
                <div className="playing-bars" aria-label="Playing">
                  <span />
                  <span />
                  <span />
                </div>
              ) : (
                <button
                  type="button"
                  className="icon-btn"
                  style={{ width: 28, height: 28 }}
                  onClick={() => onPlayTrack(tracks, idx)}
                  title={`Play ${track.title}`}
                  aria-label={`Play ${track.title}`}
                >
                  <Play size={14} fill="currentColor" />
                </button>
              )}
            </div>

            <div className="track-main">
              <CoverArt src={track.cover_art} alt={track.title} size={40} />
              <div className="track-info">
                <div className="track-title" title={track.title}>
                  {track.title}
                </div>
                <div className="track-artist">
                  {onClickArtist ? (
                    <button
                      type="button"
                      onClick={() => onClickArtist(track.artist, track.source)}
                      style={{ color: "inherit", textDecoration: "none" }}
                    >
                      {track.artist}
                    </button>
                  ) : (
                    track.artist
                  )}
                </div>
              </div>
            </div>

            <div className="track-album" title={track.album}>
              {track.album}
            </div>

            <div className="track-actions">
              {onToggleLike && (track.source === "local" || track.source === "online") && (() => {
                const liked = track.is_liked || (likedIds?.has(track.id) ?? false);
                return (
                  <button
                    type="button"
                    className={`icon-btn${liked ? " active" : ""}`}
                    style={{ width: 28, height: 28 }}
                    onClick={() => onToggleLike(track)}
                    title={liked ? "Remove from Liked Songs" : "Add to Liked Songs"}
                    aria-label="Toggle like"
                  >
                    <Heart size={15} fill={liked ? "currentColor" : "none"} />
                  </button>
                );
              })()}
              <button
                type="button"
                className="icon-btn"
                style={{ width: 28, height: 28 }}
                onClick={() => onAddToQueue(track)}
                title="Add to Queue"
                aria-label="Add to queue"
              >
                <ListPlus size={15} />
              </button>
              {onOpenAddToPlaylist && (track.source === "local" || track.source === "online") && (
                <button
                  type="button"
                  className="icon-btn"
                  style={{ width: 28, height: 28 }}
                  onClick={() => onOpenAddToPlaylist(track)}
                  title="Add to Playlist"
                  aria-label="Add to playlist"
                >
                  <Plus size={15} />
                </button>
              )}
              {onRemoveFromPlaylist && (
                <button
                  type="button"
                  className="icon-btn"
                  style={{ width: 28, height: 28 }}
                  onClick={() => onRemoveFromPlaylist(track)}
                  title="Remove from Playlist"
                  aria-label="Remove from playlist"
                >
                  <Trash2 size={15} />
                </button>
              )}
            </div>

            <div className="track-duration">{formatDuration(track.duration_ms)}</div>
          </div>
        );
      })}
    </div>
  );
}
