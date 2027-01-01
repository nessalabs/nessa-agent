import { Button } from "@nessa-ui/react/button"
import {
  foundPageOf,
  whereOf,
  type FoundNow,
  type FoundServer,
} from "../model/found-server"

function FoundRow({ server }: { server: FoundServer }) {
  const { port, program } = server
  const page = foundPageOf(server)
  const where = whereOf(server)
  return (
    <li className="service" data-found={port}>
      <div className="service-row service-found">
        <span className="service-status-mark" data-mark="on" aria-hidden="true" />
        <span className="service-words">
          <span className="service-name" title={program}>
            {program}
          </span>
          <span className="service-line service-where" title={where}>
            {where}
          </span>
        </span>
        {page === undefined ? (
          <span className="service-port service-port-only">{port}</span>
        ) : (
          <Button
            asChild
            variant="tinted"
            shape="pill"
            size="28"
            className="service-port"
          >
            <a
              href={page}
              target="_blank"
              rel="noreferrer"
              aria-label={`Open ${program} at localhost:${port}`}
            >
              {port}
            </a>
          </Button>
        )}
      </div>
    </li>
  )
}

export function FoundRows({
  found: { items, hasMore, couldNotLook },
  onLook,
}: {
  found: FoundNow
  onLook: () => void
}) {
  if (items.length === 0 && !couldNotLook) return null
  return (
    <section className="services-found" aria-labelledby="services-found-title">
      <h3 id="services-found-title" className="services-summary">
        Other servers in this folder
      </h3>
      {couldNotLook ? (
        <p className="services-stale" role="alert">
          {items.length > 0 ? "This may be out of date. " : "Nessa couldn’t look. "}
          <button type="button" onClick={onLook}>
            Try again
          </button>
        </p>
      ) : null}
      {items.length > 0 ? (
        <ul>
          {items.map((server) => (
            <FoundRow key={server.port} server={server} />
          ))}
        </ul>
      ) : null}
      {hasMore ? (
        <p className="services-stale">Only the first {items.length} are shown.</p>
      ) : null}
    </section>
  )
}
