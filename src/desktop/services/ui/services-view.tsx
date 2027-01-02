import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import type { ServicesSource } from "../application/ports"
import { isOver, mayStop, summaryOf, type ServiceRefusal } from "../model/service"
import { FoundRows } from "./found-rows"
import { ServiceRow } from "./service-row"
import { useFoundServers } from "./use-found-servers"
import { useServices } from "./use-services"
import "./services-view.css"

const unreadWords = (why: ServiceRefusal | undefined) =>
  why === "denied"
    ? "You need permission to use terminals in this project."
    : why === "not_offered"
      ? "Services are off on this computer. Restarting Nessa may bring them back."
      : "Nessa didn’t get an answer."

interface ServicesViewProps {
  readonly source: ServicesSource
  readonly sessionId: string
  readonly at: string | undefined
  readonly looks?: boolean
  readonly onQuote: (text: string) => void
}

export function ServicesView(props: ServicesViewProps) {
  return <ServicesOfChat key={props.sessionId} {...props} />
}

function ServicesOfChat({
  source,
  sessionId,
  at,
  looks = false,
  onQuote,
}: ServicesViewProps) {
  const { list, read, act } = useServices({ source, sessionId, at })
  const { found, look } = useFoundServers(source, sessionId, looks)
  const [open, setOpen] = useState<string>()
  const { services, unread, acts, refused } = list
  const others = found ? <FoundRows found={found} onLook={() => void look()} /> : null
  const hasOthers = found !== undefined && found.items.length > 0
  const isLooking =
    services === undefined
      ? unread === undefined
      : services.length === 0 && looks && found === undefined
  if (services === undefined && !isLooking && hasOthers)
    return (
      <div className="services-page">
        <div className="services-list">
          <p className="services-stale services-unread" role="alert">
            Can’t show the chat’s own services. {unreadWords(unread)}{" "}
            {unread !== "denied" && (
              <button type="button" onClick={() => void read()}>
                Try again
              </button>
            )}
          </p>
          {others}
        </div>
      </div>
    )
  if (services === undefined || isLooking)
    return isLooking ? (
      <div className="services-page services-none" aria-busy="true">
        <p className="services-looking" role="status">
          Looking
        </p>
      </div>
    ) : (
      <div className="services-page services-none" role="alert">
        <EmptyState
          title="Can’t show the services"
          description={unreadWords(unread)}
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
  if (services.length === 0 && hasOthers)
    return (
      <div className="services-page">
        <div className="services-list">{others}</div>
      </div>
    )
  if (services.length === 0)
    return (
      <div className="services-page services-none" role="status">
        <EmptyState
          title="No services"
          description={
            found?.couldNotLook
              ? "Nessa couldn’t look for other servers in this folder."
              : looks
                ? "Servers that run in this chat’s folder show here."
                : "When the agent starts a server, it shows here."
          }
          action={
            found?.couldNotLook ? (
              <Button
                type="button"
                variant="tinted"
                size="sm"
                onClick={() => void look()}
              >
                Try again
              </Button>
            ) : undefined
          }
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
        {others}
      </div>
    </div>
  )
}
