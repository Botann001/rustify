import { useEffect, useRef, useState } from "react";
import {
  Heart,
  Mic2,
  Minimize2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import { formatDuration } from "../api";
import type { LyricsResult, PlaybackState } from "../types";
import { CoverArt } from "./CoverArt";

interface FullScreenPlayerProps {
  playback: PlaybackState;
  buffering: boolean;
  isCurrentLiked: boolean;
  lyrics: LyricsResult | null;
  lyricsLoading: boolean;
  spectrum: number[];
  onClose: () => void;
  onTogglePlay: () => void;
  onNext: () => void;
  onPrev: () => void;
  onSeek: (ms: number) => void;
  onVolume: (vol: number) => void;
  onToggleMute: () => void;
  onToggleShuffle: () => void;
  onCycleRepeat: () => void;
  onToggleLikeCurrent: () => void;
}

export function FullScreenPlayer({
  playback,
  buffering,
  isCurrentLiked,
  lyrics,
  lyricsLoading,
  spectrum,
  onClose,
  onTogglePlay,
  onNext,
  onPrev,
  onSeek,
  onVolume,
  onToggleMute,
  onToggleShuffle,
  onCycleRepeat,
  onToggleLikeCurrent,
}: FullScreenPlayerProps) {
  const [showLyrics, setShowLyrics] = useState(true);
  const [draggingSeek, setDraggingSeek] = useState<number | null>(null);
  const lyricsScrollRef = useRef<HTMLDivElement>(null);
  const activeLyricRef = useRef<HTMLButtonElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const smoothedRef = useRef<number[]>(new Array(32).fill(0));

  const track = playback.current_track;
  const duration = Math.max(playback.duration_ms, 1);
  const displayPos = draggingSeek !== null ? draggingSeek : playback.position_ms;

  // Determine active synced lyric line
  let activeLyricIdx = -1;
  if (lyrics && lyrics.synced.length > 0) {
    for (let i = 0; i < lyrics.synced.length; i++) {
      if (playback.position_ms >= lyrics.synced[i].time_ms) {
        activeLyricIdx = i;
      } else {
        break;
      }
    }
  }

  useEffect(() => {
    if (!showLyrics) return;
    const container = lyricsScrollRef.current;
    const el = activeLyricRef.current;
    if (!container || !el) return;
    const containerRect = container.getBoundingClientRect();
    const elRect = el.getBoundingClientRect();
    const offsetWithinContainer = elRect.top - containerRect.top + container.scrollTop;
    const targetTop = Math.max(
      0,
      offsetWithinContainer - container.clientHeight * 0.42 + el.clientHeight / 2
    );
    container.scrollTo({ top: targetTop, behavior: "smooth" });
  }, [activeLyricIdx, showLyrics]);

  // Ambient FFT Visualizer canvas
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
    }

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);

    const bars = spectrum.length === 32 ? spectrum : new Array(32).fill(0);
    const smoothed = smoothedRef.current;
    const gap = 4;
    const barWidth = Math.max(3, (width - gap * (bars.length - 1)) / bars.length);

    const grad = ctx.createLinearGradient(0, height, 0, 0);
    grad.addColorStop(0, "rgba(29, 185, 84, 0.85)");
    grad.addColorStop(1, "rgba(167, 243, 208, 0.95)");

    for (let i = 0; i < bars.length; i++) {
      const target = playback.is_playing ? bars[i] : 0.04;
      smoothed[i] =
        target > smoothed[i]
          ? smoothed[i] * 0.38 + target * 0.62
          : smoothed[i] * 0.84 + target * 0.16;
      const barH = Math.max(4, smoothed[i] * (height - 4));
      const x = i * (barWidth + gap);
      const y = height - barH;
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.roundRect(x, y, barWidth, barH, [3, 3, 0, 0]);
      ctx.fill();
    }
  }, [spectrum, playback.is_playing]);

  const hasLyricsContent =
    lyricsLoading || (lyrics !== null && (lyrics.synced.length > 0 || Boolean(lyrics.plain)));

  return (
    <div className="fs-overlay" role="region" aria-label="Full-screen player">
      {track?.cover_art && (
        <div
          className="fs-backdrop"
          style={{ backgroundImage: `url(${track.cover_art})` }}
          aria-hidden="true"
        />
      )}
      <div className="fs-scrim" aria-hidden="true" />

      <header className="fs-topbar">
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <div className="brand-logo" style={{ width: 28, height: 28, fontSize: "0.85rem" }}>
            R
          </div>
          <div>
            <div className="hero-type" style={{ fontSize: "0.7rem" }}>
              Now Playing • {playback.backend === "online" ? "Online Rust DSP" : playback.backend === "spotify" ? "Spotify Connect" : "Local Rust DSP"}
            </div>
            <div style={{ fontSize: "0.86rem", fontWeight: 700, color: "var(--text-secondary)" }}>
              {track?.album ?? "Rustify"}
            </div>
          </div>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <button
            type="button"
            className={`btn-secondary${showLyrics ? "" : ""}`}
            style={{
              background: showLyrics ? "rgba(29, 185, 84, 0.22)" : "rgba(255, 255, 255, 0.1)",
              color: showLyrics ? "#6ee7b7" : "#fff",
            }}
            onClick={() => setShowLyrics((v) => !v)}
          >
            <Mic2 size={15} />
            Lyrics
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={onClose}
            title="Exit Full Screen (Esc)"
            aria-label="Exit Full Screen"
          >
            <Minimize2 size={15} />
            Exit Full Screen
          </button>
        </div>
      </header>

      <div className={`fs-stage${showLyrics && hasLyricsContent ? " with-lyrics" : ""}`}>
        <div className="fs-artwork-col">
          <div className="fs-cover-shadow">
            <CoverArt
              src={track?.cover_art}
              alt={track?.title ?? "No track"}
              size={showLyrics && hasLyricsContent ? 300 : 340}
            />
          </div>
          <div className="fs-track-info">
            <h1 className="fs-title">{track ? track.title : "Nothing playing"}</h1>
            <p className="fs-artist">
              {buffering ? "Loading full audio stream..." : track ? track.artist : "Select a song to play"}
            </p>
          </div>
          <div className="fs-viz-wrap">
            <canvas ref={canvasRef} className="fs-viz-canvas" />
          </div>
        </div>

        {showLyrics && hasLyricsContent && (
          <div ref={lyricsScrollRef} className="fs-lyrics-col scroller">
            {lyricsLoading ? (
              <p className="fs-lyrics-status">Searching synchronized lyrics...</p>
            ) : lyrics && lyrics.synced.length > 0 ? (
              <div className="fs-lyrics-list">
                {lyrics.synced.map((line, i) => {
                  const isActive = i === activeLyricIdx;
                  const isPast = i < activeLyricIdx;
                  return (
                    <button
                      key={`${line.time_ms}-${i}`}
                      ref={isActive ? activeLyricRef : undefined}
                      type="button"
                      className={`fs-lyric-line${isActive ? " active" : isPast ? " past" : ""}`}
                      onClick={() => onSeek(line.time_ms)}
                    >
                      {line.text}
                    </button>
                  );
                })}
              </div>
            ) : lyrics?.plain ? (
              <div className="fs-lyrics-plain">{lyrics.plain}</div>
            ) : null}
          </div>
        )}
      </div>

      <footer className="fs-controls">
        <div className="fs-seek-row">
          <span className="time-label right">{formatDuration(displayPos)}</span>
          <input
            type="range"
            className="seek-slider"
            min={0}
            max={duration}
            value={Math.min(displayPos, duration)}
            aria-label="Seek position"
            onChange={(e) => setDraggingSeek(Number(e.target.value))}
            onMouseUp={(e) => {
              const target = Number((e.target as HTMLInputElement).value);
              setDraggingSeek(null);
              onSeek(target);
            }}
            onTouchEnd={() => {
              if (draggingSeek !== null) {
                const target = draggingSeek;
                setDraggingSeek(null);
                onSeek(target);
              }
            }}
            onKeyUp={(e) => {
              const target = Number((e.target as HTMLInputElement).value);
              setDraggingSeek(null);
              onSeek(target);
            }}
          />
          <span className="time-label">{formatDuration(playback.duration_ms)}</span>
        </div>

        <div className="fs-btn-row">
          <div className="fs-side-left">
            {track && (track.source === "local" || track.source === "online") && (
              <button
                type="button"
                className={`icon-btn${isCurrentLiked ? " active" : ""}`}
                onClick={onToggleLikeCurrent}
                aria-label="Like current track"
              >
                <Heart size={20} fill={isCurrentLiked ? "currentColor" : "none"} />
              </button>
            )}
          </div>

          <div className="player-controls" style={{ gap: 20 }}>
            <button
              type="button"
              className={`icon-btn${playback.shuffle ? " active" : ""}`}
              onClick={onToggleShuffle}
              aria-label="Toggle shuffle"
            >
              <Shuffle size={19} />
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onPrev}
              aria-label="Previous track"
            >
              <SkipBack size={23} fill="currentColor" />
            </button>
            <button
              type="button"
              className="play-btn"
              style={{ width: 52, height: 52 }}
              onClick={onTogglePlay}
              aria-label={playback.is_playing ? "Pause" : "Play"}
            >
              {playback.is_playing ? (
                <Pause size={24} fill="currentColor" />
              ) : (
                <Play size={24} fill="currentColor" style={{ marginLeft: 3 }} />
              )}
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={onNext}
              aria-label="Next track"
            >
              <SkipForward size={23} fill="currentColor" />
            </button>
            <button
              type="button"
              className={`icon-btn${playback.repeat_mode !== "off" ? " active" : ""}`}
              onClick={onCycleRepeat}
              aria-label="Toggle repeat"
            >
              {playback.repeat_mode === "one" ? <Repeat1 size={19} /> : <Repeat size={19} />}
            </button>
          </div>

          <div className="fs-side-right">
            <div className="volume-wrap">
              <button
                type="button"
                className="icon-btn"
                onClick={onToggleMute}
                aria-label="Toggle mute"
              >
                {playback.muted || playback.volume <= 0.01 ? (
                  <VolumeX size={18} />
                ) : (
                  <Volume2 size={18} />
                )}
              </button>
              <input
                type="range"
                className="volume-slider"
                min={0}
                max={100}
                value={playback.muted ? 0 : Math.round(playback.volume * 100)}
                aria-label="Volume"
                onChange={(e) => onVolume(Number(e.target.value) / 100)}
              />
            </div>
          </div>
        </div>
      </footer>
    </div>
  );
}
