import { useEffect, useRef, useState } from "react";
import type { Playlist, Track } from "../types";

interface CreatePlaylistModalProps {
  open: boolean;
  onClose: () => void;
  onCreate: (name: string, description: string) => Promise<void>;
}

export function CreatePlaylistModal({ open, onClose, onCreate }: CreatePlaylistModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  }, [open]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    setBusy(true);
    try {
      await onCreate(name.trim(), description.trim());
      setName("");
      setDescription("");
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <dialog
      ref={dialogRef}
      className="rustify-dialog"
      aria-labelledby="create-pl-title"
      onClose={onClose}
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <h1 id="create-pl-title" className="dialog-title">
        Create Playlist
      </h1>
      <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="dialog-field">
          <label htmlFor="pl-name">Playlist Name</label>
          <input
            id="pl-name"
            className="dialog-input"
            type="text"
            placeholder="e.g. Late Night Rust Coding"
            value={name}
            onChange={(e) => setName(e.target.value)}
            autoFocus
            required
          />
        </div>
        <div className="dialog-field">
          <label htmlFor="pl-desc">Description</label>
          <textarea
            id="pl-desc"
            className="dialog-input"
            rows={3}
            placeholder="Optional description..."
            value={description}
            onChange={(e) => setDescription(e.target.value)}
          />
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn-secondary" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="btn-primary" disabled={busy || !name.trim()}>
            {busy ? "Creating..." : "Create"}
          </button>
        </div>
      </form>
    </dialog>
  );
}

interface AddToPlaylistModalProps {
  track: Track | null;
  playlists: Playlist[];
  onClose: () => void;
  onSelect: (playlistId: string, track: Track) => Promise<void>;
}

export function AddToPlaylistModal({
  track,
  playlists,
  onClose,
  onSelect,
}: AddToPlaylistModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (track && !dialog.open) {
      dialog.showModal();
    } else if (!track && dialog.open) {
      dialog.close();
    }
  }, [track]);

  const localPlaylists = playlists.filter((p) => p.source === "local");

  return (
    <dialog
      ref={dialogRef}
      className="rustify-dialog"
      aria-labelledby="add-to-pl-title"
      onClose={onClose}
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <h1 id="add-to-pl-title" className="dialog-title">
        Add to Playlist
      </h1>
      {track && (
        <p className="settings-hint">
          Select a playlist for <strong>{track.title}</strong> — {track.artist}
        </p>
      )}
      <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 260, overflowY: "auto" }} className="scroller">
        {localPlaylists.length === 0 ? (
          <p className="settings-hint">No local playlists yet. Create one from the sidebar!</p>
        ) : (
          localPlaylists.map((pl) => (
            <button
              key={pl.id}
              type="button"
              className="playlist-item"
              onClick={async () => {
                if (track) {
                  await onSelect(pl.id, track);
                  onClose();
                }
              }}
            >
              <div className="playlist-item-meta">
                <div className="playlist-item-name">{pl.name}</div>
                <div className="playlist-item-sub">{pl.track_count} tracks</div>
              </div>
            </button>
          ))
        )}
      </div>
      <div className="dialog-actions">
        <button type="button" className="btn-secondary" onClick={onClose} autoFocus>
          Close
        </button>
      </div>
    </dialog>
  );
}

interface ImportSpotifyPlaylistModalProps {
  open: boolean;
  onClose: () => void;
  onImport: (url: string) => Promise<void>;
}

export function ImportSpotifyPlaylistModal({
  open,
  onClose,
  onImport,
}: ImportSpotifyPlaylistModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  }, [open]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!url.trim()) return;
    setBusy(true);
    try {
      await onImport(url.trim());
      setUrl("");
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <dialog
      ref={dialogRef}
      className="rustify-dialog"
      aria-labelledby="import-sp-title"
      onClose={onClose}
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <h1 id="import-sp-title" className="dialog-title">
        Import Spotify Playlist / Album
      </h1>
      <p className="settings-hint">
        Tempel link playlist atau album Spotify (yang bersifat <strong>Public</strong>). Tidak
        memerlukan Spotify Premium — seluruh lagu langsung bisa diputar penuh lewat Rust DSP!
      </p>
      <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="dialog-field">
          <label htmlFor="sp-pl-url">Spotify Playlist / Album Link</label>
          <input
            id="sp-pl-url"
            className="dialog-input"
            type="text"
            placeholder="https://open.spotify.com/playlist/..."
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            autoFocus
            required
          />
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn-secondary" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="btn-primary" disabled={busy || !url.trim()}>
            {busy ? "Importing..." : "Connect & Import"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
