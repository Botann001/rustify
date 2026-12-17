import { Disc3, Music2, User } from "lucide-react";

interface CoverArtProps {
  src?: string | null;
  alt: string;
  size: number;
  round?: boolean;
  kind?: "track" | "album" | "artist" | "playlist";
}

export function CoverArt({ src, alt, size, round = false, kind = "track" }: CoverArtProps) {
  const iconSize = Math.max(16, Math.round(size * 0.4));
  return (
    <div
      className={`cover-art${round ? " round" : ""}`}
      style={{ width: size, height: size }}
    >
      {src ? (
        <img src={src} alt={alt} loading="lazy" />
      ) : kind === "artist" ? (
        <User size={iconSize} />
      ) : kind === "album" ? (
        <Disc3 size={iconSize} />
      ) : (
        <Music2 size={iconSize} />
      )}
    </div>
  );
}
