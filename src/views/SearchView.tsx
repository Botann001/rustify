import { useEffect, useRef, useState } from "react";
import { Play, Search as SearchIcon, Sparkles, Zap } from "lucide-react";
import { api } from "../api";
import { CoverArt } from "../components/CoverArt";
import { TrackList } from "../components/TrackList";
import type {
  ActiveView,
  AlbumSummary,
  ArtistSummary,
  NeuralSearchResponse,
  SpotifySearchResults,
  Track,
} from "../types";

interface SearchViewProps {
  localTracks: Track[];
  localArtists: ArtistSummary[];
  localAlbums: AlbumSummary[];
  likedIds: Set<string>;
  spotifyConnected: boolean;
  currentTrackId?: string | null;
  isPlaying: boolean;
  onPlayQueue: (tracks: Track[], index: number) => void;
  onToggleLike: (track: Track) => void;
  onAddToQueue: (track: Track) => void;
  onOpenAddToPlaylist: (track: Track) => void;
  onNavigate: (view: ActiveView) => void;
}

const VIBE_CARDS = [
  {
    title: "Galau & Melancholy",
    sub: "Sad R&B, Indie, Acoustic",
    query: "galau",
    bg: "linear-gradient(135deg, #3b2667, #1e1b4b)",
  },
  {
    title: "Coding & Lo-Fi",
    sub: "Focus beats, Chill, Study",
    query: "coding fokus",
    bg: "linear-gradient(135deg, #0f766e, #134e4a)",
  },
  {
    title: "Late Night Drive",
    sub: "Midnight R&B, Synthwave",
    query: "malam drive",
    bg: "linear-gradient(135deg, #1d4ed8, #1e1b4b)",
  },
  {
    title: "High Energy Gym",
    sub: "Workout, Phonk, Hip-Hop",
    query: "semangat gym",
    bg: "linear-gradient(135deg, #b91c1c, #7c2d12)",
  },
  {
    title: "Anime & J-Pop",
    sub: "SID, Yoasobi, Ado, OST",
    query: "anime jpop",
    bg: "linear-gradient(135deg, #be185d, #4c1d95)",
  },
  {
    title: "Pop Indonesia",
    sub: "Tulus, Hindia, Bernadya",
    query: "pop indo",
    bg: "linear-gradient(135deg, #15803d, #14532d)",
  },
  {
    title: "Romantic & Warm",
    sub: "Soul, Jazz, Laufey, Keshi",
    query: "romantis",
    bg: "linear-gradient(135deg, #c2410c, #7c2d12)",
  },
];

export function SearchView({
  likedIds,
  spotifyConnected,
  currentTrackId,
  isPlaying,
  onPlayQueue,
  onToggleLike,
  onAddToQueue,
  onOpenAddToPlaylist,
  onNavigate,
}: SearchViewProps) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<"all" | "online" | "local" | "spotify">("all");
  const [neural, setNeural] = useState<NeuralSearchResponse | null>(null);
  const [spotifyResults, setSpotifyResults] = useState<SpotifySearchResults | null>(null);
  const [searchingOnline, setSearchingOnline] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const reqSeq = useRef(0);

  const q = query.trim();

  // Stage 1 (0ms instant): Local + cached Rust Neural Trigram/Fuzzy search on every keystroke
  // Stage 2 (160ms debounce): Online Deezer + Audius fan-out + Rust Neural Re-ranking
  useEffect(() => {
    if (!q) {
      setNeural(null);
      setSpotifyResults(null);
      setLatencyMs(null);
      setSearchingOnline(false);
      return;
    }

    const seq = ++reqSeq.current;
    const t0 = performance.now();

    api
      .neuralInstantSearch(q)
      .then((instant) => {
        if (reqSeq.current !== seq) return;
        setLatencyMs(Math.max(0.1, Number((performance.now() - t0).toFixed(1))));
        setNeural((prev) => {
          // Keep previous online hits momentarily if local instant had 0 hits while online loads
          if (instant.tracks.length === 0 && prev && scope !== "local") {
            return {
              ...prev,
              intent_label: instant.intent_label,
              expanded_terms: instant.expanded_terms,
            };
          }
          return instant;
        });
      })
      .catch(() => {});

    if (scope === "local") {
      setSearchingOnline(false);
      setSpotifyResults(null);
      return;
    }

    const timer = window.setTimeout(async () => {
      if (reqSeq.current !== seq) return;
      setSearchingOnline(true);
      try {
        const tasks: Promise<void>[] = [];
        if (scope === "all" || scope === "online") {
          tasks.push(
            api
              .neuralFullSearch(q, true)
              .then((full) => {
                if (reqSeq.current === seq) setNeural(full);
              })
              .catch(() => {})
          );
        }
        if (spotifyConnected && (scope === "all" || scope === "spotify")) {
          tasks.push(
            api
              .spotifySearch(q)
              .then((sp) => {
                if (reqSeq.current === seq) setSpotifyResults(sp);
              })
              .catch(() => {})
          );
        } else {
          setSpotifyResults(null);
        }
        await Promise.all(tasks);
      } finally {
        if (reqSeq.current === seq) setSearchingOnline(false);
      }
    }, 160);

    return () => window.clearTimeout(timer);
  }, [q, scope, spotifyConnected]);

  const filteredNeuralTracks = (neural?.tracks ?? []).filter((hit) => {
    if (scope === "local") return hit.track.source === "local";
    if (scope === "online") return hit.track.source === "online";
    if (scope === "spotify") return false;
    return true;
  });

  const combinedTracks: Track[] = [
    ...filteredNeuralTracks.map((h) => h.track),
    ...(scope === "all" || scope === "spotify" ? spotifyResults?.tracks ?? [] : []),
  ];

  const topHit =
    scope === "spotify"
      ? null
      : filteredNeuralTracks.length > 0
        ? filteredNeuralTracks[0]
        : null;

  const combinedArtists: ArtistSummary[] = [
    ...(scope !== "spotify"
      ? (neural?.artists ?? []).filter((a) =>
          scope === "local" ? a.source === "local" : scope === "online" ? a.source === "online" : true
        )
      : []),
    ...(scope === "all" || scope === "spotify" ? spotifyResults?.artists ?? [] : []),
  ];

  const combinedAlbums: AlbumSummary[] = [
    ...(scope !== "spotify"
      ? (neural?.albums ?? []).filter((a) =>
          scope === "local" ? a.source === "local" : scope === "online" ? a.source === "online" : true
        )
      : []),
    ...(scope === "all" || scope === "spotify" ? spotifyResults?.albums ?? [] : []),
  ];

  return (
    <div>
      <div style={{ display: "flex", flexDirection: "column", gap: 14, marginBottom: 22 }}>
        <div className="neural-header-row">
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <h1 className="section-title" style={{ fontSize: "1.7rem" }}>
              Search
            </h1>
            <span className="neural-badge">
              <Sparkles size={13} />
              Neural Instant Search
            </span>
          </div>
          <span className="settings-hint">
            Shortcut: <span className="code-pill">Ctrl + K</span>
          </span>
        </div>

        <div className="search-box">
          <SearchIcon size={18} color="var(--text-secondary)" />
          <input
            ref={inputRef}
            type="search"
            className="search-input"
            placeholder="Ketik judul, artis (bebas typo: 'kil bil szaa'), atau mood ('galau', 'coding fokus', 'anime')..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            autoFocus
          />
          {searchingOnline && <Zap size={16} color="var(--brand)" />}
        </div>

        <div className="pill-tabs">
          <button
            type="button"
            className={`pill-tab${scope === "all" ? " active" : ""}`}
            onClick={() => setScope("all")}
          >
            All Sources
          </button>
          <button
            type="button"
            className={`pill-tab${scope === "online" ? " active" : ""}`}
            onClick={() => setScope("online")}
          >
            Online Free Stream
          </button>
          <button
            type="button"
            className={`pill-tab${scope === "local" ? " active" : ""}`}
            onClick={() => setScope("local")}
          >
            Local Library
          </button>
          {spotifyConnected && (
            <button
              type="button"
              className={`pill-tab${scope === "spotify" ? " active" : ""}`}
              onClick={() => setScope("spotify")}
            >
              Spotify Catalog
            </button>
          )}
        </div>

        {q && neural && (
          <div className="neural-meta-strip">
            <span className="neural-badge" style={{ padding: "3px 9px" }}>
              <Zap size={12} />
              {neural.intent_label}
              {latencyMs !== null ? ` • ${latencyMs}ms` : ""}
            </span>
            {neural.expanded_terms.slice(0, 6).map((term) => (
              <button
                key={term}
                type="button"
                className="neural-chip"
                onClick={() => setQuery(term)}
                title={`Search "${term}"`}
              >
                +{term}
              </button>
            ))}
            {neural.expanded_terms.length === 0 &&
              neural.suggestions.slice(0, 5).map((sug) => (
                <button
                  key={sug}
                  type="button"
                  className="neural-chip"
                  onClick={() => setQuery(sug)}
                >
                  {sug}
                </button>
              ))}
          </div>
        )}
      </div>

      {!q ? (
        <div>
          <div className="section-header" style={{ marginTop: 4 }}>
            <h2 className="section-title">Explore by Neural Mood &amp; Vibe</h2>
          </div>
          <div className="vibe-grid">
            {VIBE_CARDS.map((card) => (
              <button
                key={card.title}
                type="button"
                className="vibe-card"
                style={{ background: card.bg }}
                onClick={() => {
                  setQuery(card.query);
                  inputRef.current?.focus();
                }}
              >
                <div>{card.title}</div>
                <span>{card.sub}</span>
              </button>
            ))}
          </div>

          <p className="settings-hint" style={{ marginTop: 18 }}>
            Didukung mesin <strong>Rust Trigram Vector + Fuzzy + Semantic Mood</strong>: tahan typo
            (misalnya <span className="code-pill">kil bil szaa</span>,{" "}
            <span className="code-pill">klairo</span>) dan paham suasana hati dalam Bahasa Indonesia
            maupun Inggris.
          </p>
        </div>
      ) : (
        <>
          {topHit && (
            <div className="top-hit-card">
              <CoverArt src={topHit.track.cover_art} alt={topHit.track.title} size={96} />
              <div className="top-hit-info">
                <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                  <span className="hero-type" style={{ color: "var(--brand)" }}>
                    Top Neural Result
                  </span>
                  <span className="source-pill spotify">
                    {topHit.match_reason} • {Math.round(topHit.score * 100)}%
                  </span>
                </div>
                <h2 className="top-hit-title">{topHit.track.title}</h2>
                <div className="hero-sub">
                  {topHit.track.artist} • {topHit.track.album}
                </div>
              </div>
              <button
                type="button"
                className="btn-play-circle"
                onClick={() => onPlayQueue(combinedTracks, 0)}
                aria-label={`Play ${topHit.track.title}`}
              >
                <Play size={22} fill="currentColor" style={{ marginLeft: 3 }} />
              </button>
            </div>
          )}

          {combinedTracks.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">
                  Neural Ranked Songs ({combinedTracks.length})
                </h2>
              </div>
              <TrackList
                tracks={combinedTracks}
                likedIds={likedIds}
                currentTrackId={currentTrackId}
                isPlaying={isPlaying}
                onPlayTrack={onPlayQueue}
                onToggleLike={onToggleLike}
                onAddToQueue={onAddToQueue}
                onOpenAddToPlaylist={onOpenAddToPlaylist}
              />
            </>
          )}

          {combinedArtists.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">Artists</h2>
              </div>
              <div className="card-grid">
                {combinedArtists.map((artist) => (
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
                      {artist.source === "online"
                        ? artist.followers
                          ? `${artist.followers.toLocaleString()} fans`
                          : "Online Artist"
                        : artist.source === "spotify"
                          ? "Spotify Artist"
                          : `${artist.track_count} tracks`}
                    </div>
                  </button>
                ))}
              </div>
            </>
          )}

          {combinedAlbums.length > 0 && (
            <>
              <div className="section-header">
                <h2 className="section-title">Albums</h2>
              </div>
              <div className="card-grid">
                {combinedAlbums.map((album) => (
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

          {!searchingOnline &&
            combinedTracks.length === 0 &&
            combinedArtists.length === 0 &&
            combinedAlbums.length === 0 && (
              <div className="empty-state">
                <h3>No matches for "{query}"</h3>
                <p>Try another artist, song title, or mood keyword.</p>
              </div>
            )}
        </>
      )}
    </div>
  );
}
