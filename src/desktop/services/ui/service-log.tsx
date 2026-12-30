import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { useVisibilityPoll } from "../../../clock"
import { CopyErrorDetails } from "../../ui/copy-error-details"
import { IconButton } from "../../ui/icon-button"
import type { ServicesSource } from "../application/ports"
import { isOver, type Service, type ServiceLog as Log } from "../model/service"

const lookMs = 2_000
const nearEndPx = 24

export function ServiceLog({
  id,
  source,
  sessionId,
  service,
  isBusy,
  onQuote,
  onRemove,
}: {
  id: string
  source: ServicesSource
  sessionId: string
  service: Service
  isBusy: boolean
  onQuote: (text: string) => void
  onRemove: () => void
}) {
  const { serviceId, run, state } = service
  const [log, setLog] = useState<Log | "unread">()
  const page = useRef<HTMLPreElement>(null)
  const atEnd = useRef(true)
  const asks = useRef(0)
  const read = useCallback(async () => {
    const ask = ++asks.current
    const answer = await source.log(sessionId, serviceId).catch(() => undefined)
    if (ask !== asks.current) return
    if (answer?.ok) setLog(answer.value)
    else
      setLog((last) =>
        last !== undefined && last !== "unread" && last.run === run ? last : "unread",
      )
  }, [source, sessionId, serviceId, run])
  useEffect(() => {
    void read()
    return () => {
      asks.current += 1
    }
  }, [read, run, state])
  useVisibilityPoll({
    enabled: !isOver(service),
    intervalMs: lookMs,
    mode: "after-settle",
    onPoll: read,
  })
  const isRead = log !== undefined && log !== "unread"
  const text = isRead ? log.text.trimEnd() : ""
  const isCut = isRead && log.cut
  useLayoutEffect(() => {
    const shown = page.current
    if (shown && atEnd.current) shown.scrollTop = shown.scrollHeight
  }, [text])
  return (
    <div id={id} className="service-log" role="region" aria-label={`${service.name} log`}>
      <div className="service-log-page">
        <pre
          ref={page}
          tabIndex={0}
          data-empty={text === "" || undefined}
          onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
            atEnd.current = scrollHeight - scrollTop - clientHeight < nearEndPx
          }}
        >
          {isCut ? (
            <span className="service-log-cut">Older lines aren’t shown.{"\n"}</span>
          ) : null}
          {log === undefined
            ? "Reading the log"
            : log === "unread"
              ? "The log can’t be read right now."
              : text || "Nothing printed yet"}
        </pre>
      </div>
      <div className="service-log-acts">
        {text ? (
          <>
            <Button
              type="button"
              variant="tinted"
              shape="pill"
              size="28"
              onClick={() => onQuote(text)}
            >
              Add to chat
            </Button>
            <CopyErrorDetails
              details={text}
              label="Copy log"
              className="service-log-act"
            />
          </>
        ) : null}
        {isOver(service) ? (
          <IconButton
            icon="delete"
            size="sm"
            tone="faint"
            className="service-log-act service-log-remove"
            label={`Remove ${service.name}`}
            disabled={isBusy}
            onClick={onRemove}
          />
        ) : null}
      </div>
    </div>
  )
}
