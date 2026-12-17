import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, IS_TAURI_RUNTIME } from "./api";
import { FullScreenPlayer } from "./components/FullScreenPlayer";
import { PlayerBar } from "./components/PlayerBar";
import {
  AddToPlaylistModal,
  CreatePlaylistModal,
  ImportSpotifyPlaylistModal,
} from "./components/PlaylistModal";
import { RightPanel } from "./components/RightPanel";
import { Sidebar } from "./components/Sidebar";
import {
  AlbumDetailView,
  ArtistDetailView,
  LikedSongsView,
  PlaylistDetailView,
} from "./views/DetailViews";
import { HomeView } from "./views/HomeView";
import { LibraryView } from "./views/LibraryView";
import { SearchView } from "./views/SearchView";
import { SettingsView } from "./views/SettingsView";
import { SpotifyView } from "./views/SpotifyView";
import type {
  ActiveView,
  EqSettings,
  LibraryOverview,
  LyricsResult,
  OnlineCapabilities,
  OnlineSearchResults,
  PlaybackState,
  Playlist,
  RepeatMode,
  RightPanelTab,
  SpotifyAuthStatus,
  SpotifyDevice,
  Track,
} from "./types";

const DEFAULT_PLAYBACK: PlaybackState = {
  is_playing: false,
  current_track: null,
  position_ms: 0,
  duration_ms: 0,
  volume: 0.8,
  muted: false,
  shuffle: false,
  repeat_mode: "off",
  queue: [],
  queue_index: 0,
  backend: "local",
};

const DEFAULT_EQ: EqSettings = {
  enabled: true,
  preset: "Flat",
  bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
};

export function App() {
  const [activeView, setActiveView] = useState<ActiveView>({ type: "home" });
  const [rightPanel, setRightPanel] = useState<RightPanelTab>(null);
  const [fullScreen, setFullScreen] = useState(false);

  const [library, setLibrary] = useState<LibraryOverview>({
    tracks: [],
    artists: [],
    albums: [],
    playlists: [],
    folders: [],
  });
  const [recentlyPlayed, setRecentlyPlayed] = useState<Track[]>([]);
  const [trending, setTrending] = useState<OnlineSearchResults | null>(null);
  const [trendingLoading, setTrendingLoading] = useState(false);
  const [onlineCaps, setOnlineCaps] = useState<OnlineCapabilities | null>(null);

  const [playback, setPlayback] = useState<PlaybackState>(DEFAULT_PLAYBACK);
  const [buffering, setBuffering] = useState(false);
  const [activeBackend, setActiveBackend] = useState<"local" | "online" | "spotify">("local");
  const [spectrum, setSpectrum] = useState<number[]>(() => new Array(32).fill(0));
  const [eq, setEq] = useState<EqSettings>(DEFAULT_EQ);

  const [lyrics, setLyrics] = useState<LyricsResult | null>(null);
  const [lyricsLoading, setLyricsLoading] = useState(false);
  const currentTrackRef = useRef<Track | null>(null);
  currentTrackRef.current = playback.current_track;
  const currentTrackId = playback.current_track?.id ?? null;

  const [spotifyStatus, setSpotifyStatus] = useState<SpotifyAuthStatus>({
    connected: false,
    client_id: null,
    display_name: null,
    email: null,
    product: null,
    avatar_url: null,
    error: null,
  });
  const [spotifyPlaylists, setSpotifyPlaylists] = useState<Playlist[]>([]);
  const [spotifyDevices, setSpotifyDevices] = useState<SpotifyDevice[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState("");

  const [createPlOpen, setCreatePlOpen] = useState(false);
  const [importPlOpen, setImportPlOpen] = useState(false);
  const [addToPlTrack, setAddToPlTrack] = useState<Track | null>(null);
  const [toast, setToast] = useState<{ msg: string; error?: boolean } | null>(null);

  const showToast = useCallback((msg: string, error = false) => {
    setToast({ msg, error });
    window.setTimeout(() => {
      setToast((prev) => (prev?.msg === msg ? null : prev));
    }, 3800);
  }, []);

  const refreshLibrary = useCallback(async () => {
    try {
      const [ov, recent] = await Promise.all([
        api.getLibraryOverview(),
        api.getRecentlyPlayed(),
      ]);
      setLibrary(ov);
      setRecentlyPlayed(recent);
    } catch (e) {
      showToast(`Library error: ${e}`, true);
    }
  }, [showToast]);

  const refreshOnlineCaps = useCallback(async () => {
    try {
      const caps = await api.onlineGetCapabilities();
      setOnlineCaps(caps);
    } catch {
      // ignore
    }
  }, []);

  const refreshSpotify = useCallback(async () => {
    try {
      const st = await api.spotifyGetStatus();
      setSpotifyStatus(st);
      if (st.connected) {
        const [pls, devs] = await Promise.all([
          api.spotifyGetPlaylists().catch(() => []),
          api.spotifyGetDevices().catch(() => []),
        ]);
        setSpotifyPlaylists(pls);
        setSpotifyDevices(devs);
      } else {
        setSpotifyPlaylists([]);
        setSpotifyDevices([]);
      }
    } catch {
      // Ignore offline/initial status errors
    }
  }, []);

  // Initial load + Tauri real-time event subscriptions
  useEffect(() => {
    if (!IS_TAURI_RUNTIME) return;
    refreshLibrary();
    refreshSpotify();
    refreshOnlineCaps();
    api.audioGetState().then(setPlayback).catch(() => {});
    api.audioGetEq().then(setEq).catch(() => {});

    setTrendingLoading(true);
    api
      .onlineGetTrending()
      .then(setTrending)
      .catch(() => setTrending(null))
      .finally(() => setTrendingLoading(false));

    let unlistenState: (() => void) | undefined;
    let unlistenSpec: (() => void) | undefined;
    let unlistenBuf: (() => void) | undefined;
    let unlistenErr: (() => void) | undefined;

    api.onAudioState((st) => {
      setActiveBackend((backend) => {
        if (backend !== "spotify") {
          setPlayback(st);
        }
        return backend;
      });
    }).then((fn) => {
      unlistenState = fn;
    });

    api.onAudioSpectrum((bars) => {
      setSpectrum(bars);
    }).then((fn) => {
      unlistenSpec = fn;
    });

    api.onAudioBuffering((isBuf) => {
      setBuffering(isBuf);
      if (!isBuf) {
        refreshOnlineCaps();
      }
    }).then((fn) => {
      unlistenBuf = fn;
    });

    api.onAudioError((errMsg) => {
      showToast(errMsg, true);
    }).then((fn) => {
      unlistenErr = fn;
    });

    return () => {
      unlistenState?.();
      unlistenSpec?.();
      unlistenBuf?.();
      unlistenErr?.();
    };
  }, [refreshLibrary, refreshSpotify, refreshOnlineCaps, showToast]);

  // Poll Spotify playback state when Spotify backend is active
  useEffect(() => {
    if (!spotifyStatus.connected || activeBackend !== "spotify") return;
    const poll = async () => {
      try {
        const sp = await api.spotifyGetPlayback();
        if (sp) setPlayback(sp);
      } catch {
        // Ignore transient poll errors
      }
    };
    poll();
    const id = window.setInterval(poll, 2000);
    return () => window.clearInterval(id);
  }, [spotifyStatus.connected, activeBackend]);

  // Auto-fetch lyrics ONLY when the active track ID actually changes (not on 250ms position ticks!)
  useEffect(() => {
    const track = currentTrackRef.current;
    if (!currentTrackId || !track) {
      setLyrics(null);
      setLyricsLoading(false);
      return;
    }

    let cancelled = false;
    setLyrics(null);
    setLyricsLoading(true);
    api
      .getLyrics(track)
      .then((res) => {
        if (!cancelled) setLyrics(res);
      })
      .catch(() => {
        if (!cancelled) setLyrics({ synced: [], plain: null, source: "none" });
      })
      .finally(() => {
        if (!cancelled) setLyricsLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [currentTrackId]);

  // Unified Playback Controls (routes automatically to Rust DSP for Local + Online, or Spotify Connect)
  const handlePlayQueue = useCallback(
    async (tracks: Track[], index: number) => {
      const target = tracks[index];
      if (!target) return;

      if (target.source === "spotify") {
        const uris = tracks
          .filter((t) => t.source === "spotify" && t.uri)
          .map((t) => t.uri as string);
        const offset = Math.max(
          0,
          uris.findIndex((u) => u === target.uri)
        );
        try {
          setActiveBackend("spotify");
          await api.spotifyPlayUris(uris, offset, selectedDeviceId || undefined);
          setPlayback((prev) => ({
            ...prev,
            backend: "spotify",
            is_playing: true,
            current_track: target,
            duration_ms: target.duration_ms,
            position_ms: 0,
            queue: tracks,
            queue_index: index,
          }));
        } catch (e) {
          showToast(`Spotify playback failed (need active Premium device): ${e}`, true);
        }
      } else {
        try {
          setActiveBackend(target.source === "online" ? "online" : "local");
          const st = await api.audioPlayQueue(tracks, index);
          setPlayback(st);
          api.getRecentlyPlayed().then(setRecentlyPlayed).catch(() => {});
        } catch (e) {
          showToast(`Audio playback failed: ${e}`, true);
        }
      }
    },
    [selectedDeviceId, showToast]
  );

  const handleTogglePlay = useCallback(async () => {
    try {
      if (activeBackend === "spotify") {
        if (playback.is_playing) {
          await api.spotifyPause();
        } else {
          await api.spotifyResume();
        }
        setPlayback((p) => ({ ...p, is_playing: !p.is_playing }));
      } else {
        const st = await api.audioTogglePlayPause();
        setPlayback(st);
      }
    } catch (e) {
      showToast(`Playback error: ${e}`, true);
    }
  }, [activeBackend, playback.is_playing, showToast]);

  const handleNext = useCallback(async () => {
    try {
      if (activeBackend === "spotify") {
        await api.spotifyNext();
      } else {
        const st = await api.audioNext();
        setPlayback(st);
      }
    } catch (e) {
      showToast(`${e}`, true);
    }
  }, [activeBackend, showToast]);

  const handlePrev = useCallback(async () => {
    try {
      if (activeBackend === "spotify") {
        await api.spotifyPrev();
      } else {
        const st = await api.audioPrev();
        setPlayback(st);
      }
    } catch (e) {
      showToast(`${e}`, true);
    }
  }, [activeBackend, showToast]);

  const handleSeek = useCallback(
    async (ms: number) => {
      try {
        if (activeBackend === "spotify") {
          await api.spotifySeek(Math.round(ms));
          setPlayback((p) => ({ ...p, position_ms: ms }));
        } else {
          const st = await api.audioSeek(Math.round(ms));
          setPlayback(st);
        }
      } catch (e) {
        showToast(`${e}`, true);
      }
    },
    [activeBackend, showToast]
  );

  const handleVolume = useCallback(
    async (vol: number) => {
      try {
        if (activeBackend === "spotify") {
          await api.spotifySetVolume(Math.round(vol * 100));
          setPlayback((p) => ({ ...p, volume: vol, muted: vol <= 0.01 }));
        } else {
          const st = await api.audioSetVolume(vol);
          setPlayback(st);
        }
      } catch {
        // Ignore rapid volume slider errors
      }
    },
    [activeBackend]
  );

  const handleToggleMute = useCallback(async () => {
    if (activeBackend === "spotify") {
      const nextMuted = !playback.muted;
      await handleVolume(nextMuted ? 0 : Math.max(playback.volume, 0.5));
    } else {
      const st = await api.audioToggleMute();
      setPlayback(st);
    }
  }, [activeBackend, playback.muted, playback.volume, handleVolume]);

  const handleToggleShuffle = useCallback(async () => {
    try {
      if (activeBackend === "spotify") {
        const next = !playback.shuffle;
        await api.spotifySetShuffle(next);
        setPlayback((p) => ({ ...p, shuffle: next }));
      } else {
        const st = await api.audioToggleShuffle();
        setPlayback(st);
      }
    } catch (e) {
      showToast(`${e}`, true);
    }
  }, [activeBackend, playback.shuffle, showToast]);

  const handleCycleRepeat = useCallback(async () => {
    try {
      if (activeBackend === "spotify") {
        const next: RepeatMode =
          playback.repeat_mode === "off"
            ? "all"
            : playback.repeat_mode === "all"
              ? "one"
              : "off";
        await api.spotifySetRepeat(next);
        setPlayback((p) => ({ ...p, repeat_mode: next }));
      } else {
        const st = await api.audioCycleRepeat();
        setPlayback(st);
      }
    } catch (e) {
      showToast(`${e}`, true);
    }
  }, [activeBackend, playback.repeat_mode, showToast]);

  const handleAddToQueue = useCallback(
    async (track: Track) => {
      try {
        if (track.source === "spotify" && track.uri) {
          await api.spotifyAddToQueue(track.uri);
          showToast(`Added "${track.title}" to Spotify queue`);
        } else {
          const st = await api.audioAddToQueue(track);
          setPlayback(st);
          showToast(`Added "${track.title}" to queue`);
        }
      } catch (e) {
        showToast(`Queue error: ${e}`, true);
      }
    },
    [showToast]
  );

  const handleToggleLike = useCallback(
    async (track: Track) => {
      if (track.source === "spotify") return;
      try {
        const liked = await api.toggleTrackLike(track);
        await refreshLibrary();
        setPlayback((prev) =>
          prev.current_track?.id === track.id
            ? { ...prev, current_track: { ...prev.current_track, is_liked: liked } }
            : prev
        );
        showToast(liked ? `Saved "${track.title}" to Liked Songs` : `Removed "${track.title}" from Liked Songs`);
      } catch (e) {
        showToast(`${e}`, true);
      }
    },
    [refreshLibrary, showToast]
  );

  const handleImportSpotifyPlaylist = useCallback(
    async (url: string) => {
      try {
        showToast("Importing playlist from Spotify...");
        const pl = await api.importSpotifyPlaylist(url);
        await refreshLibrary();
        setActiveView({ type: "playlist", playlist: pl });
        showToast(`Imported "${pl.name}" (${pl.track_count} tracks)!`);
      } catch (e) {
        showToast(`${e}`, true);
        throw e;
      }
    },
    [refreshLibrary, showToast]
  );

  const handleScanFolder = useCallback(async () => {
    try {
      const folder = await api.pickFolder();
      if (!folder) return;
      showToast("Scanning folder...");
      const res = await api.scanMusicFolder(folder);
      await refreshLibrary();
      showToast(`Scanned: +${res.added} new, ${res.updated} updated (${res.total_tracks} total)`);
    } catch (e) {
      showToast(`Scan failed: ${e}`, true);
    }
  }, [refreshLibrary, showToast]);

  const handleRescanFolder = useCallback(
    async (folder: string) => {
      try {
        showToast("Rescanning folder...");
        const res = await api.scanMusicFolder(folder);
        await refreshLibrary();
        showToast(`Rescan complete: +${res.added} new, ${res.updated} updated`);
      } catch (e) {
        showToast(`Rescan failed: ${e}`, true);
      }
    },
    [refreshLibrary, showToast]
  );

  const handleUpdateEq = useCallback(async (next: EqSettings) => {
    setEq(next);
    try {
      await api.audioSetEq(next);
    } catch {
      // ignore
    }
  }, []);

  const toggleFullScreen = useCallback(async (next?: boolean) => {
    setFullScreen((prev) => {
      const target = typeof next === "boolean" ? next : !prev;
      if (IS_TAURI_RUNTIME) {
        getCurrentWindow()
          .setFullscreen(target)
          .catch(() => {});
      }
      return target;
    });
  }, []);

  // Global Keyboard Shortcuts (Ctrl+K = Neural Search, F/F11 = Full Screen, Esc = Exit Full Screen, Space = play/pause, Arrows = seek, M = mute)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        toggleFullScreen(false);
        setActiveView({ type: "search" });
        window.setTimeout(() => {
          const input = document.querySelector<HTMLInputElement>(".search-input");
          input?.focus();
          input?.select();
        }, 40);
        return;
      }
      if (e.key === "F11") {
        e.preventDefault();
        toggleFullScreen();
        return;
      }
      if (e.key === "Escape" && fullScreen) {
        e.preventDefault();
        toggleFullScreen(false);
        return;
      }
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (e.key.toLowerCase() === "f") {
        e.preventDefault();
        toggleFullScreen();
      } else if (e.key === "/") {
        e.preventDefault();
        toggleFullScreen(false);
        setActiveView({ type: "search" });
      } else if (e.code === "Space") {
        e.preventDefault();
        handleTogglePlay();
      } else if (e.code === "ArrowRight") {
        e.preventDefault();
        handleSeek(Math.min(playback.duration_ms, playback.position_ms + 5000));
      } else if (e.code === "ArrowLeft") {
        e.preventDefault();
        handleSeek(Math.max(0, playback.position_ms - 5000));
      } else if (e.key.toLowerCase() === "m") {
        handleToggleMute();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    fullScreen,
    toggleFullScreen,
    handleTogglePlay,
    handleSeek,
    handleToggleMute,
    playback.duration_ms,
    playback.position_ms,
  ]);

  const localOnlyTracks = useMemo(
    () => library.tracks.filter((t) => t.source === "local"),
    [library.tracks]
  );
  const likedTracks = useMemo(
    () => library.tracks.filter((t) => t.is_liked),
    [library.tracks]
  );
  const likedIds = useMemo(
    () => new Set(likedTracks.map((t) => t.id)),
    [likedTracks]
  );

  const allPlaylists = [...library.playlists, ...spotifyPlaylists];
  const isCurrentLiked = playback.current_track
    ? likedIds.has(playback.current_track.id) || playback.current_track.is_liked
    : false;

  const toggleRightPanel = (tab: Exclude<RightPanelTab, null>) => {
    setRightPanel((prev) => (prev === tab ? null : tab));
  };

  return (
    <div className="app-shell">
      <div className="app-body">
        <Sidebar
          activeView={activeView}
          onNavigate={setActiveView}
          localPlaylists={library.playlists}
          spotifyPlaylists={spotifyPlaylists}
          likedCount={likedTracks.length}
          spotifyStatus={spotifyStatus}
          onCreatePlaylist={() => setCreatePlOpen(true)}
          onImportSpotifyPlaylist={() => setImportPlOpen(true)}
          onScanFolder={handleScanFolder}
        />

        <main className="main-pane">
          {!IS_TAURI_RUNTIME && (
            <div
              role="alert"
              style={{
                background: "rgba(241, 94, 108, 0.16)",
                borderBottom: "1px solid rgba(241, 94, 108, 0.45)",
                color: "#ffd0d6",
                padding: "10px 18px",
                fontSize: "0.84rem",
                lineHeight: 1.4,
              }}
            >
              <strong>Mode Browser Terdeteksi (localhost:1420):</strong> Backend Rust tidak aktif di
              browser biasa. Jalankan <span className="code-pill">npm run tauri dev</span> di terminal
              dan gunakan jendela aplikasi desktop <strong>Rustify</strong> yang terbuka otomatis.
            </div>
          )}
          <div className="main-scroll scroller">
            {activeView.type === "home" && (
              <HomeView
                localTracks={localOnlyTracks}
                recentlyPlayed={recentlyPlayed}
                albums={library.albums}
                artists={library.artists}
                playlists={allPlaylists}
                trending={trending}
                trendingLoading={trendingLoading}
                onPlayQueue={handlePlayQueue}
                onNavigate={setActiveView}
                onScanFolder={handleScanFolder}
              />
            )}

            {activeView.type === "search" && (
              <SearchView
                localTracks={localOnlyTracks}
                localArtists={library.artists}
                localAlbums={library.albums}
                likedIds={likedIds}
                spotifyConnected={spotifyStatus.connected}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onToggleLike={handleToggleLike}
                onAddToQueue={handleAddToQueue}
                onOpenAddToPlaylist={setAddToPlTrack}
                onNavigate={setActiveView}
              />
            )}

            {activeView.type === "library" && (
              <LibraryView
                tracks={localOnlyTracks}
                artists={library.artists}
                albums={library.albums}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onToggleLike={handleToggleLike}
                onAddToQueue={handleAddToQueue}
                onOpenAddToPlaylist={setAddToPlTrack}
                onNavigate={setActiveView}
                onScanFolder={handleScanFolder}
              />
            )}

            {activeView.type === "liked" && (
              <LikedSongsView
                tracks={likedTracks}
                likedIds={likedIds}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onToggleLike={handleToggleLike}
                onAddToQueue={handleAddToQueue}
                onOpenAddToPlaylist={setAddToPlTrack}
                onNavigate={setActiveView}
              />
            )}

            {activeView.type === "spotify" && (
              <SpotifyView
                status={spotifyStatus}
                playlists={spotifyPlaylists}
                importedPlaylists={library.playlists.filter((p) =>
                  p.id.startsWith("sp-import:")
                )}
                devices={spotifyDevices}
                selectedDeviceId={selectedDeviceId}
                onSelectDevice={setSelectedDeviceId}
                onRefreshSpotify={refreshSpotify}
                onImportSpotifyPlaylist={handleImportSpotifyPlaylist}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onAddToQueue={handleAddToQueue}
                onNavigate={setActiveView}
              />
            )}

            {activeView.type === "settings" && (
              <SettingsView
                spotifyStatus={spotifyStatus}
                onlineCaps={onlineCaps}
                folders={library.folders}
                onClearStreamCache={async () => {
                  await api.onlineClearCache();
                  await refreshOnlineCaps();
                  showToast("Online stream cache cleared");
                }}
                onSpotifyLogin={async (cid) => {
                  try {
                    const st = await api.spotifyLogin(cid);
                    setSpotifyStatus(st);
                    if (st.connected) {
                      await refreshSpotify();
                      showToast(`Connected to Spotify as ${st.display_name ?? "User"}!`);
                    } else {
                      showToast(
                        st.error
                          ? `Spotify rejected API access: ${st.error}`
                          : "Spotify token obtained, but /me failed.",
                        true
                      );
                    }
                  } catch (e) {
                    showToast(`Spotify login failed: ${e}`, true);
                  }
                }}
                onSpotifyDisconnect={async () => {
                  await api.spotifyDisconnect();
                  await refreshSpotify();
                  setActiveBackend("local");
                  showToast("Disconnected from Spotify");
                }}
                onScanFolder={handleScanFolder}
                onRescanFolder={handleRescanFolder}
                onRemoveFolder={async (folder) => {
                  await api.removeMusicFolder(folder);
                  await refreshLibrary();
                  showToast("Folder removed");
                }}
              />
            )}

            {activeView.type === "artist" && (
              <ArtistDetailView
                artist={activeView.artist}
                localTracks={localOnlyTracks}
                localAlbums={library.albums}
                likedIds={likedIds}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onToggleLike={handleToggleLike}
                onAddToQueue={handleAddToQueue}
                onOpenAddToPlaylist={setAddToPlTrack}
                onNavigate={setActiveView}
              />
            )}

            {activeView.type === "album" && (
              <AlbumDetailView
                album={activeView.album}
                localTracks={localOnlyTracks}
                likedIds={likedIds}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onToggleLike={handleToggleLike}
                onAddToQueue={handleAddToQueue}
                onOpenAddToPlaylist={setAddToPlTrack}
                onNavigate={setActiveView}
              />
            )}

            {activeView.type === "playlist" && (
              <PlaylistDetailView
                playlist={activeView.playlist}
                likedIds={likedIds}
                currentTrackId={playback.current_track?.id}
                isPlaying={playback.is_playing}
                onPlayQueue={handlePlayQueue}
                onToggleLike={handleToggleLike}
                onAddToQueue={handleAddToQueue}
                onOpenAddToPlaylist={setAddToPlTrack}
                onNavigate={setActiveView}
                onRefreshLibrary={refreshLibrary}
                onDeletePlaylist={async (id) => {
                  await api.deletePlaylist(id);
                  await refreshLibrary();
                  setActiveView({ type: "home" });
                  showToast("Playlist deleted");
                }}
              />
            )}
          </div>
        </main>

        {rightPanel && (
          <RightPanel
            tab={rightPanel}
            onSelectTab={setRightPanel}
            onClose={() => setRightPanel(null)}
            playback={playback}
            spectrum={spectrum}
            eq={eq}
            onUpdateEq={handleUpdateEq}
            lyrics={lyrics}
            lyricsLoading={lyricsLoading}
            onPlayFromQueue={handlePlayQueue}
            onSeek={handleSeek}
          />
        )}
      </div>

      <PlayerBar
        state={playback}
        buffering={buffering}
        isCurrentLiked={isCurrentLiked}
        rightPanel={rightPanel}
        onToggleRightPanel={toggleRightPanel}
        onTogglePlay={handleTogglePlay}
        onNext={handleNext}
        onPrev={handlePrev}
        onSeek={handleSeek}
        onVolume={handleVolume}
        onToggleMute={handleToggleMute}
        onToggleShuffle={handleToggleShuffle}
        onCycleRepeat={handleCycleRepeat}
        onToggleLikeCurrent={() => {
          if (playback.current_track) handleToggleLike(playback.current_track);
        }}
        onOpenFullScreen={() => toggleFullScreen(true)}
      />

      {fullScreen && (
        <FullScreenPlayer
          playback={playback}
          buffering={buffering}
          isCurrentLiked={isCurrentLiked}
          lyrics={lyrics}
          lyricsLoading={lyricsLoading}
          spectrum={spectrum}
          onClose={() => toggleFullScreen(false)}
          onTogglePlay={handleTogglePlay}
          onNext={handleNext}
          onPrev={handlePrev}
          onSeek={handleSeek}
          onVolume={handleVolume}
          onToggleMute={handleToggleMute}
          onToggleShuffle={handleToggleShuffle}
          onCycleRepeat={handleCycleRepeat}
          onToggleLikeCurrent={() => {
            if (playback.current_track) handleToggleLike(playback.current_track);
          }}
        />
      )}

      <CreatePlaylistModal
        open={createPlOpen}
        onClose={() => setCreatePlOpen(false)}
        onCreate={async (name, desc) => {
          const pl = await api.createPlaylist(name, desc);
          await refreshLibrary();
          setActiveView({ type: "playlist", playlist: pl });
          showToast(`Playlist "${pl.name}" created`);
        }}
      />

      <ImportSpotifyPlaylistModal
        open={importPlOpen}
        onClose={() => setImportPlOpen(false)}
        onImport={handleImportSpotifyPlaylist}
      />

      <AddToPlaylistModal
        track={addToPlTrack}
        playlists={library.playlists}
        onClose={() => setAddToPlTrack(null)}
        onSelect={async (playlistId, track) => {
          await api.addTrackToPlaylist(playlistId, track);
          await refreshLibrary();
          showToast(`Added "${track.title}" to playlist`);
        }}
      />

      {toast && (
        <div className={`toast${toast.error ? " error" : ""}`} role="status" aria-live="polite">
          {toast.msg}
        </div>
      )}
    </div>
  );
}
