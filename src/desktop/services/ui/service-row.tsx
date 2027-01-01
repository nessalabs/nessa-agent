import { Button } from "@nessa-ui/react/button"
import { IconButton } from "../../ui/icon-button"
import type { ServicesSource } from "../application/ports"
import {
  isOver,
  lineOf,
  markOf,
  pageOf,
  type Service,
  type ServiceAct,
  type ServiceRefusal,
} from "../model/service"
import { ServiceLog } from "./service-log"

export function ServiceRow({
  service,
  act,
  refused,
  isOpen,
  source,
  sessionId,
  onOpen,
  onAct,
  onQuote,
}: {
  service: Service
  act: ServiceAct | undefined
  refused: ServiceRefusal | undefined
  isOpen: boolean
  source: ServicesSource
  sessionId: string
  onOpen: (isOpen: boolean) => void
  onAct: (act: ServiceAct) => void
  onQuote: (text: string) => void
}) {
  const { serviceId, name, state, port } = service
  const logId = `service-log-${serviceId}`
  const line = lineOf(service, act, refused)
  const isBusy = act !== undefined || state === "stopping"
  const page = pageOf(service)
  return (
    <li className="service" data-service={name} data-state={state}>
      <div className="service-row">
        <button
          type="button"
          className="service-open"
          aria-expanded={isOpen}
          aria-controls={isOpen ? logId : undefined}
          onClick={() => onOpen(!isOpen)}
        >
          <span
            className="service-status-mark"
            data-mark={act === undefined ? markOf(service) : "waiting"}
            aria-hidden="true"
          />
          <span className="service-words">
            <span className="service-name">{name}</span>
            <span
              className="service-line"
              data-command={line.isCommand || undefined}
              data-refused={(act === undefined && refused !== undefined) || undefined}
              role="status"
              title={line.words}
            >
              {line.words}
            </span>
          </span>
        </button>
        {page !== undefined ? (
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
              aria-label={`Open ${name} at localhost:${port}`}
            >
              {port}
            </a>
          </Button>
        ) : null}
        <IconButton
          icon={isOver(service) ? "resume" : "stop"}
          label={`${isOver(service) ? "Start" : "Stop"} ${name}`}
          className="service-act"
          disabled={isBusy}
          onClick={() => onAct(isOver(service) ? "start" : "stop")}
        />
      </div>
      {isOpen ? (
        <ServiceLog
          id={logId}
          source={source}
          sessionId={sessionId}
          service={service}
          isBusy={isBusy}
          onQuote={onQuote}
          onRemove={() => onAct("remove")}
        />
      ) : null}
    </li>
  )
}
