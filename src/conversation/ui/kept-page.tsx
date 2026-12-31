import { MiniViewAction } from "@nessa-ui/react/mini-view"
import type { KeptPage } from "../application/kept-pages"
import { useKeptPages } from "./use-kept-pages"
import { useLivePage } from "./use-live-page"
import "./kept-page.css"

export function KeptPageView({ page }: { page: KeptPage }) {
  const { artifactId, title, digest, size } = page
  const says = useKeptPages().dropRefused(artifactId)
  const at = useLivePage({
    place: "kept",
    artifactId,
    file: { digest, size },
    opens: "visited",
  })
  return (
    <section
      ref={at.box}
      tabIndex={-1}
      aria-label={title}
      className="kept-page"
      data-page={at.rests ? at.rests.why : at.kind}
    >
      {says ? (
        <p role="alert" className="kept-page-says nessa-text-3">
          {says}
        </p>
      ) : null}
      {at.rests ? (
        <div className="kept-page-rests nessa-text-4">
          <p role="status">{at.rests.says}</p>
          {at.rests.open ? (
            <MiniViewAction size="small" onClick={at.rests.open}>
              {at.rests.button}
            </MiniViewAction>
          ) : null}
        </div>
      ) : (
        <div className="page-card-frame kept-page-frame">{at.stage(title)}</div>
      )}
    </section>
  )
}
