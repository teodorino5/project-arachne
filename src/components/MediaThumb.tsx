import { useEffect, useState } from "react";
import { api } from "../api";

const mediaCache = new Map<string, string>();

export function isGifSource(src: string | null | undefined): boolean {
  if (!src) return false;
  const lower = src.toLowerCase();
  return (
    lower.endsWith(".gif") ||
    lower.includes(".gif?") ||
    lower.startsWith("data:image/gif")
  );
}

export function isImagePath(src: string | null | undefined): boolean {
  if (!src) return false;
  const lower = src.toLowerCase();
  if (lower.startsWith("data:image/")) return true;
  return /\.(png|jpe?g|webp|gif|svg)(\?.*)?$/.test(lower);
}

export async function resolveMediaUrl(
  studioId: string,
  src: string,
  roomId: string | null = null
): Promise<string> {
  if (
    src.startsWith("data:") ||
    src.startsWith("http://") ||
    src.startsWith("https://")
  ) {
    return src;
  }
  const key = `${studioId}:${roomId ?? ""}:${src}`;
  const cached = mediaCache.get(key);
  if (cached) return cached;
  const dataUrl =
    studioId === "__central__"
      ? await api.readCentralMedia(src)
      : await api.readWorkspaceMedia(studioId, src, roomId);
  mediaCache.set(key, dataUrl);
  return dataUrl;
}

export function primeMediaCache(
  studioId: string,
  relativePath: string,
  dataUrl: string,
  roomId: string | null = null
) {
  const key = `${studioId}:${roomId ?? ""}:${relativePath}`;
  mediaCache.set(key, dataUrl);
}

interface MediaThumbProps {
  studioId: string;
  roomId?: string | null;
  src: string;
  alt: string;
  className?: string;
  onExpand?: (resolvedUrl: string, alt: string) => void;
}

export function MediaThumb({
  studioId,
  roomId = null,
  src,
  alt,
  className,
  onExpand,
}: MediaThumbProps) {
  const [resolved, setResolved] = useState<string | null>(() => {
    if (
      src.startsWith("data:") ||
      src.startsWith("http://") ||
      src.startsWith("https://")
    ) {
      return src;
    }
    return mediaCache.get(`${studioId}:${roomId ?? ""}:${src}`) ?? null;
  });
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;
    setFailed(false);
    resolveMediaUrl(studioId, src, roomId)
      .then((url) => {
        if (active) setResolved(url);
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [studioId, roomId, src]);

  const gif = isGifSource(src) || isGifSource(resolved);

  if (failed) {
    return (
      <div className="media-thumb-fallback">
        <span className="mono-path">{src}</span>
      </div>
    );
  }

  return (
    <div
      className={`media-thumb-wrap ${className ?? ""}`}
      onClick={(e) => {
        if (resolved && onExpand) {
          e.stopPropagation();
          onExpand(resolved, alt);
        }
      }}
      role={onExpand ? "button" : undefined}
      tabIndex={onExpand ? 0 : undefined}
      title={onExpand ? "Click to expand" : alt}
    >
      {resolved ? (
        <img src={resolved} alt={alt} className="media-thumb-img" />
      ) : (
        <div className="media-thumb-loading">Loading…</div>
      )}
      {gif && <span className="media-gif-badge">GIF</span>}
    </div>
  );
}

interface MediaLightboxProps {
  url: string;
  alt: string;
  onClose: () => void;
}

export function MediaLightbox({ url, alt, onClose }: MediaLightboxProps) {
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      className="modal-backdrop media-lightbox-backdrop"
      onClick={onClose}
      role="dialog"
      aria-label={alt}
    >
      <div
        className="media-lightbox-frame"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="media-lightbox-bar">
          <span className="media-lightbox-title">{alt}</span>
          {isGifSource(url) && <span className="media-gif-badge-inline">GIF</span>}
          <button
            type="button"
            className="btn btn-sm"
            onClick={onClose}
          >
            Close
          </button>
        </div>
        <img src={url} alt={alt} className="media-lightbox-img" />
      </div>
    </div>
  );
}
