import { useEffect, useRef } from "react";
import { RotateCcw, X } from "lucide-react";
import { EQ_LABELS, EQ_PRESETS, formatDuration } from "../api";
import type { EqSettings, LyricsResult, PlaybackState, RightPanelTab, Track } from "../types";
import { CoverArt } from "./CoverArt";

interface RightPanelProps {
  tab: Exclude<RightPanelTab, null>;
  onSelectTab: (tab: Exclude<RightPanelTab, null>) => void;
  onClose: () => void;
  playback: PlaybackState;
  spectrum: number[];
  eq: EqSettings;
  onUpdateEq: (next: EqSettings) => void;
  lyrics: LyricsResult | null;
  lyricsLoading: boolean;
  onPlayFromQueue: (tracks: Track[], index: number) => void;
  onSeek: (ms: number) => void;
}

export function RightPanel({
  tab,
  onSelectTab,
  onClose,
  playback,
  spectrum,
  eq,
  onUpdateEq,
  lyrics,
  lyricsLoading,
  onPlayFromQueue,
  onSeek,
}: RightPanelProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const smoothedRef = useRef<number[]>(new Array(32).fill(0));
  const panelBodyRef = useRef<HTMLDivElement>(null);
  const activeLyricRef = useRef<HTMLButtonElement>(null);

  // Determine active synced lyric index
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
    if (tab !== "lyrics") return;
    const container = panelBodyRef.current;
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
  }, [activeLyricIdx, tab]);

  // Draw real-time FFT spectrum bars on Canvas
  useEffect(() => {
    if (tab !== "visualizer") return;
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
    const gap = 3;
    const barWidth = Math.max(2, (width - gap * (bars.length - 1)) / bars.length);

    const grad = ctx.createLinearGradient(0, height, 0, 0);
    grad.addColorStop(0, "#1db954");
    grad.addColorStop(0.65, "#1ed760");
    grad.addColorStop(1, "#a7f3d0");

    for (let i = 0; i < bars.length; i++) {
      const target = playback.is_playing ? bars[i] : 0.03;
      smoothed[i] = target > smoothed[i] ? smoothed[i] * 0.4 + target * 0.6 : smoothed[i] * 0.82 + target * 0.18;
      const barH = Math.max(4, smoothed[i] * (height - 10));
      const x = i * (barWidth + gap);
      const y = height - barH;

      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.roundRect(x, y, barWidth, barH, [3, 3, 0, 0]);
      ctx.fill();
    }
  }, [spectrum, playback.is_playing, tab]);

  const applyPreset = (presetName: string) => {
    const bands = EQ_PRESETS[presetName];
    if (!bands) return;
    onUpdateEq({ ...eq, preset: presetName, bands: [...bands] });
  };

  const updateBand = (index: number, db: number) => {
    const nextBands = [...eq.bands];
    nextBands[index] = db;
    onUpdateEq({ ...eq, preset: "Custom", bands: nextBands });
  };

  return (
    <aside className="right-panel">
      <div className="right-panel-header">
        <div className="right-panel-tabs">
          <button
            type="button"
            className={`right-panel-tab${tab === "queue" ? " active" : ""}`}
            onClick={() => onSelectTab("queue")}
          >
            Queue
          </button>
          <button
            type="button"
            className={`right-panel-tab${tab === "lyrics" ? " active" : ""}`}
            onClick={() => onSelectTab("lyrics")}
          >
            Lyrics
          </button>
          <button
            type="button"
            className={`right-panel-tab${tab === "visualizer" ? " active" : ""}`}
            onClick={() => onSelectTab("visualizer")}
          >
            EQ & Viz
          </button>
        </div>
        <button
          type="button"
          className="icon-btn"
          onClick={onClose}
          title="Close panel"
          aria-label="Close panel"
        >
          <X size={17} />
        </button>
      </div>

      <div ref={panelBodyRef} className="right-panel-body scroller">
        {tab === "queue" && (
          <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
            <div>
              <div className="hero-type" style={{ marginBottom: 8 }}>
                Now Playing
              </div>
              {playback.current_track ? (
                <div className="playlist-item active">
                  <CoverArt
                    src={playback.current_track.cover_art}
                    alt={playback.current_track.title}
                    size={44}
                  />
                  <div className="playlist-item-meta">
                    <div className="playlist-item-name" style={{ color: "var(--brand)" }}>
                      {playback.current_track.title}
                    </div>
                    <div className="playlist-item-sub">{playback.current_track.artist}</div>
                  </div>
                </div>
              ) : (
                <p className="settings-hint">No track currently playing.</p>
              )}
            </div>

            <div>
              <div className="hero-type" style={{ marginBottom: 8 }}>
                Queue ({playback.queue.length})
              </div>
              {playback.queue.length === 0 ? (
                <p className="settings-hint">Add tracks to your queue to see them here.</p>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  {playback.queue.map((t, idx) => (
                    <button
                      key={`${t.id}-${idx}`}
                      type="button"
                      className={`playlist-item${idx === playback.queue_index ? " active" : ""}`}
                      onClick={() => onPlayFromQueue(playback.queue, idx)}
                    >
                      <CoverArt src={t.cover_art} alt={t.title} size={36} />
                      <div className="playlist-item-meta">
                        <div className="playlist-item-name">{t.title}</div>
                        <div className="playlist-item-sub">
                          {t.artist} • {formatDuration(t.duration_ms)}
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        {tab === "lyrics" && (
          <div>
            {!playback.current_track ? (
              <div className="empty-state">
                <p>Play a track to fetch synchronized lyrics automatically.</p>
              </div>
            ) : lyricsLoading ? (
              <div className="empty-state">
                <p>Searching lyrics for "{playback.current_track.title}"...</p>
              </div>
            ) : lyrics && lyrics.synced.length > 0 ? (
              <>
                <div className="hero-type" style={{ marginBottom: 10 }}>
                  Synced Lyrics ({lyrics.source === "local_lrc" ? "Local .lrc" : "LRCLIB"})
                </div>
                <div className="lyrics-list">
                  {lyrics.synced.map((line, i) => {
                    const isActive = i === activeLyricIdx;
                    const isPast = i < activeLyricIdx;
                    return (
                      <button
                        key={`${line.time_ms}-${i}`}
                        ref={isActive ? activeLyricRef : undefined}
                        type="button"
                        className={`lyric-line${isActive ? " active" : isPast ? " past" : ""}`}
                        onClick={() => onSeek(line.time_ms)}
                        title={`Jump to ${formatDuration(line.time_ms)}`}
                      >
                        {line.text}
                      </button>
                    );
                  })}
                </div>
              </>
            ) : lyrics?.plain ? (
              <>
                <div className="hero-type" style={{ marginBottom: 10 }}>
                  Lyrics ({lyrics.source})
                </div>
                <div className="lyrics-plain">{lyrics.plain}</div>
              </>
            ) : (
              <div className="empty-state">
                <h3>No Lyrics Found</h3>
                <p>
                  Tip: You can also place a matching <code>.lrc</code> file next to any local
                  audio track for instant offline synced lyrics.
                </p>
              </div>
            )}
          </div>
        )}

        {tab === "visualizer" && (
          <div>
            <div className="hero-type" style={{ marginBottom: 8 }}>
              Real-Time Rust FFT Spectrum
            </div>
            <div className="visualizer-canvas-wrap">
              <canvas ref={canvasRef} className="visualizer-canvas" />
            </div>

            <div className="eq-card">
              <div className="eq-top-row">
                <label style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 700, fontSize: "0.9rem" }}>
                  <input
                    type="checkbox"
                    checked={eq.enabled}
                    onChange={(e) => onUpdateEq({ ...eq, enabled: e.target.checked })}
                  />
                  10-Band DSP Equalizer
                </label>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => applyPreset("Flat")}
                  title="Reset EQ to Flat"
                  aria-label="Reset equalizer to flat"
                >
                  <RotateCcw size={15} />
                </button>
              </div>

              <div className="eq-presets">
                {Object.keys(EQ_PRESETS).map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    className={`eq-preset-chip${eq.preset === preset ? " active" : ""}`}
                    onClick={() => applyPreset(preset)}
                  >
                    {preset}
                  </button>
                ))}
              </div>

              <div className="eq-sliders" style={{ opacity: eq.enabled ? 1 : 0.45 }}>
                {EQ_LABELS.map((label, i) => {
                  const val = eq.bands[i] ?? 0;
                  return (
                    <div key={label} className="eq-band">
                      <span className="eq-db">
                        {val > 0 ? `+${val.toFixed(0)}` : val.toFixed(0)}
                      </span>
                      <div className="eq-slider-wrap">
                        <input
                          type="range"
                          className="eq-slider"
                          min={-12}
                          max={12}
                          step={0.5}
                          value={val}
                          disabled={!eq.enabled}
                          aria-label={`${label} Hz gain`}
                          onChange={(e) => updateBand(i, Number(e.target.value))}
                        />
                      </div>
                      <span className="eq-freq">{label}</span>
                    </div>
                  );
                })}
              </div>
            </div>
            <p className="settings-hint" style={{ marginTop: 12 }}>
              Biquad EQ & FFT spectrum run natively on the Rust audio pipeline for local playback.
            </p>
          </div>
        )}
      </div>
    </aside>
  );
}
