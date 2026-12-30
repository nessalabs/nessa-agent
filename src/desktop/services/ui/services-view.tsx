import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import type { ServicesSource } from "../application/ports"
import { isOver, mayStop, summaryOf } from "../model/service"
import { ServiceRow } from "./service-row"
import { useServices } from "./use-services"
import "./services-view.css"

export function ServicesView({
  source,
  sessionId,
  at,
  onQuote,
}: {
  source: ServicesSource
  sessionId: string
  at: string | undefined
  onQuote: (text: string) => void
}) {
  const { list, read, act } = useServices({ source, sessionId, at })
  const [open, setOpen] = useState<string>()
  const { services, unread, acts, refused } = list
  if (services === undefined)
    return unread === undefined ? (
      <div className="services-page services-none" aria-busy="true">
        <p className="services-looking" role="status">
          Looking
        </p>
      </div>
    ) : (
      <div className="services-page services-none" role="alert">
        <EmptyState
          title="Can’t show the services"
          description={
            unread === "denied"
              ? "You need permission to use terminals in this project."
              : unread === "not_offered"
                ? "Services are off on this computer. Restarting Nessa may bring them back."
                : "Nessa didn’t get an answer."
          }
          action={
            unread === "denied" ? undefined : (
              <Button
                type="button"
                variant="tinted"
                size="sm"
                onClick={() => void read()}
              >
                Try again
              </Button>
            )
          }
        />
      </div>
    )
  if (services.length === 0)
    return (
      <div className="services-page services-none" role="status">
        <EmptyState
          title="No services"
          description="When the agent starts a server, it shows here."
        />
      </div>
    )
  const isFree = ({ serviceId }: { serviceId: string }) => !Object.hasOwn(acts, serviceId)
  const up = services.filter((service) => mayStop(service) && isFree(service))
  const down = services.filter((service) => isOver(service) && isFree(service))
  const allOver = services.every(isOver)
  const all = allOver ? down : up
  return (
    <div className="services-page">
      <div className="services-list">
        <div className="services-summary">
          <span role="status">{summaryOf(services)}</span>
          {all.length > 1 ? (
            <Button
              type="button"
              variant="ghost"
              size="28"
              className="services-all"
              onClick={() => {
                for (const { serviceId } of all)
                  void act(serviceId, allOver ? "start" : "stop")
              }}
            >
              {allOver ? "Start all" : "Stop all"}
            </Button>
          ) : null}
        </div>
        {unread !== undefined ? (
          <p className="services-stale" role="alert">
            This may be out of date.{" "}
            <button type="button" onClick={() => void read()}>
              Try again
            </button>
          </p>
        ) : null}
        <ul>
          {services.map((service) => (
            <ServiceRow
              key={service.serviceId}
              service={service}
              act={
                Object.hasOwn(acts, service.serviceId)
                  ? acts[service.serviceId]
                  : undefined
              }
              refused={
                Object.hasOwn(refused, service.serviceId)
                  ? refused[service.serviceId]?.why
                  : undefined
              }
              isOpen={open === service.serviceId}
              source={source}
              sessionId={sessionId}
              onOpen={(isOpen) => setOpen(isOpen ? service.serviceId : undefined)}
              onAct={(what) => void act(service.serviceId, what)}
              onQuote={onQuote}
            />
          ))}
        </ul>
      </div>
    </div>
  )
}
