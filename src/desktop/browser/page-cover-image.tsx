import { coverImage, pageHidden } from "./page-cover"
import type { PageCoverControls } from "./use-page-cover"

export function PageCoverImage({ cover, rect, step }: PageCoverControls) {
  const image = coverImage(cover)
  if (!image) return null
  const ask = cover.ask
  return (
    <img
      key={ask}
      alt=""
      data-cover="browser-page"
      data-page-hidden={pageHidden(cover) || undefined}
      className="workspace-browser-cover"
      src={image}
      draggable={false}
      style={rect ?? undefined}
      onError={() => step({ kind: "failed", ask })}
      onLoad={(event) => {
        if (cover.kind !== "painting") return
        void event.currentTarget
          .decode()
          .catch(() => undefined)
          .then(() =>
            requestAnimationFrame(() =>
              requestAnimationFrame(() => step({ kind: "painted", ask })),
            ),
          )
      }}
    />
  )
}
