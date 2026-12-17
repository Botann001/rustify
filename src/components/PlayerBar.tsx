import { useState } from "react";
import {
  AudioWaveform,
  Heart,
  ListMusic,
  Maximize2,
  Mic2,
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
import type { PlaybackState, RightPanelTab } from "../types";
import { CoverArt } from "./CoverArt";

interface PlayerBarProps {
  state: PlaybackState;
  buffering: boolean;
  isCurrentLiked: boolean;
  rightPanel: RightPanelTab;
  onToggleRightPanel: (tab: Exclude<RightPanelTab, null>) => void;
  onTogglePlay: () => void;
  onNext: () => void;
  onPrev: () => void;
  onSeek: (ms: number) => void;
  onVolume: (vol: number) => void;
  onToggleMute: () => void;
  onToggleShuffle: () => void;
  onCycleRepeat: () => void;
  onToggleLikeCurrent: () => void;
  onOpenFullScreen: () => void;
}

export function PlayerBar({
  state,
  buffering,
  isCurrentLiked,
  rightPanel,
  onToggleRightPanel,
  onTogglePlay,
  onNext,
  onPrev,
  onSeek,
  onVolume,
  onToggleMute,
  onToggleShuffle,
  onCycleRepeat,
  onToggleLikeCurrent,
  onOpenFullScreen,
}: PlayerBarProps) {
  const [draggingSeek, setDraggingSeek] = useState<number | null>(null);
  const track = state.current_track;
  const duration = Math.max(state.duration_ms, 1);
  const displayPos = draggingSeek !== null ? draggingSeek : state.position_ms;

  return (
    <footer className="player-bar">
      <div className="player-now">
        <button
          type="button"
          onClick={onOpenFullScreen}
          title="Open Full Screen Player (F)"
          aria-label="Open full screen player"
          style={{ borderRadius: "var(--radius-sm)", overflow: "hidden", flexShrink: 0 }}
        >
          <CoverArt
            src={track?.cover_art}
            alt={track?.title ?? "No track"}
            size={54}
          />
        </button>
        <div className="player-track-meta">
          <div className="player-track-title" title={track?.title ?? "Nothing playing"}>
            {track ? track.title : "Nothing playing"}
          </div>
          <div className="player-track-artist">
            {buffering
              ? "Loading full audio stream..."
              : track
                ? track.artist
                : "Search online or scan local music"}
          </div>
        </div>
        {track && (track.source === "local" || track.source === "online") && (
          <button
            type="button"
            className={`icon-btn${isCurrentLiked ? " active" : ""}`}
            onClick={onToggleLikeCurrent}
            title="Like track"
            aria-label="Like current track"
          >
            <Heart size={18} fill={isCurrentLiked ? "currentColor" : "none"} />
          </button>
        )}
      </div>

      <div className="player-center">
        <div className="player-controls">
          <button
            type="button"
            className={`icon-btn${state.shuffle ? " active" : ""}`}
            onClick={onToggleShuffle}
            title="Shuffle"
            aria-label="Toggle shuffle"
          >
            <Shuffle size={17} />
          </button>

          <button
            type="button"
            className="icon-btn"
            onClick={onPrev}
            title="Previous"
            aria-label="Previous track"
          >
            <SkipBack size={19} fill="currentColor" />
          </button>

          <button
            type="button"
            className="play-btn"
            onClick={onTogglePlay}
            title={state.is_playing ? "Pause" : "Play"}
            aria-label={state.is_playing ? "Pause" : "Play"}
          >
            {state.is_playing ? (
              <Pause size={18} fill="currentColor" />
            ) : (
              <Play size={18} fill="currentColor" style={{ marginLeft: 2 }} />
            )}
          </button>

          <button
            type="button"
            className="icon-btn"
            onClick={onNext}
            title="Next"
            aria-label="Next track"
          >
            <SkipForward size={19} fill="currentColor" />
          </button>

          <button
            type="button"
            className={`icon-btn${state.repeat_mode !== "off" ? " active" : ""}`}
            onClick={onCycleRepeat}
            title={`Repeat: ${state.repeat_mode}`}
            aria-label={`Repeat mode ${state.repeat_mode}`}
          >
            {state.repeat_mode === "one" ? <Repeat1 size={17} /> : <Repeat size={17} />}
          </button>
        </div>

        <div className="seek-row">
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
          <span className="time-label">{formatDuration(state.duration_ms)}</span>
        </div>
      </div>

      <div className="player-right">
        <span className={`source-pill ${state.backend === "online" ? "spotify" : state.backend}`}>
          {buffering
            ? "Buffering..."
            : state.backend === "spotify"
              ? "Spotify"
              : state.backend === "online"
                ? "Online DSP"
                : "Rust DSP"}
        </span>

        <button
          type="button"
          className={`icon-btn${rightPanel === "lyrics" ? " active" : ""}`}
          onClick={() => onToggleRightPanel("lyrics")}
          title="Lyrics"
          aria-label="Toggle lyrics panel"
        >
          <Mic2 size={17} />
        </button>

        <button
          type="button"
          className={`icon-btn${rightPanel === "queue" ? " active" : ""}`}
          onClick={() => onToggleRightPanel("queue")}
          title="Queue"
          aria-label="Toggle queue panel"
        >
          <ListMusic size={17} />
        </button>

        <button
          type="button"
          className={`icon-btn${rightPanel === "visualizer" ? " active" : ""}`}
          onClick={() => onToggleRightPanel("visualizer")}
          title="Visualizer & 10-Band Equalizer"
          aria-label="Toggle visualizer and equalizer panel"
        >
          <AudioWaveform size={17} />
        </button>

        <div className="volume-wrap">
          <button
            type="button"
            className="icon-btn"
            onClick={onToggleMute}
            title={state.muted ? "Unmute" : "Mute"}
            aria-label={state.muted ? "Unmute" : "Mute"}
          >
            {state.muted || state.volume <= 0.01 ? <VolumeX size={17} /> : <Volume2 size={17} />}
          </button>
          <input
            type="range"
            className="volume-slider"
            min={0}
            max={100}
            value={state.muted ? 0 : Math.round(state.volume * 100)}
            aria-label="Volume"
            onChange={(e) => onVolume(Number(e.target.value) / 100)}
          />
        </div>

        <button
          type="button"
          className="icon-btn"
          onClick={onOpenFullScreen}
          title="Full Screen Mode (F)"
          aria-label="Enter full screen mode"
        >
          <Maximize2 size={16} />
        </button>
      </div>
    </footer>
  );
}
