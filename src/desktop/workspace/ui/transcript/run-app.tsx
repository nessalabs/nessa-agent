import { Button } from "@nessa-ui/react/button"
import { useContext, useEffect, useRef, type Dispatch, type SetStateAction } from "react"
import { useFeature } from "../../../app-mode/adapters/app-mode-preference"
import type { ServicesSource } from "../../../services/application/ports"
import {
  actOnApp,
  isStillTrue,
  mayOpenOver,
  newsOf,
  noAnswer,
  notRunning,
  pressOf,
  pressWords,
  type AppRun,
} from "../../../services/model/run-app"
import { underWay, type Service } from "../../../services/model/service"
import { ServicesContext } from "../../../services/ui/services-context"
import { useServices } from "../../../services/ui/use-services"
import { sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { previewLink } from "../../adapters/store/link-commands"
import {
  selectIsAsking,
  selectLinkPreview,
  selectTranscript,
} from "../../adapters/store/selectors"
import { servicesAt } from "../../model/companion"
import { pagesOpenHere } from "../link-preview/use-link-clicks"

const ANSWERS_WITHIN_MS = 60_000

interface RunAppProps {
  sessionId: string
  app: AppRun
  setApp: Dispatch<SetStateAction<AppRun>>
}

export function RunApp(props: RunAppProps) {
  const source = useContext(ServicesContext)
  return useFeature("services") && source ? (
    <RunAppButton {...props} source={source} />
  ) : null
}

function RunAppButton({
  source,
  sessionId,
  app,
  setApp,
}: RunAppProps & { source: ServicesSource }) {
  const dispatch = useWorkspaceDispatch()
  const at = useWorkspaceSelector((state) =>
    servicesAt(selectTranscript(state, sessionId)?.companions),
  )
  const isAsking = useWorkspaceSelector((state) => selectIsAsking(state, sessionId))
  const beside = useWorkspaceSelector(selectLinkPreview)?.id ?? null
  const { list, act } = useServices({ source, sessionId, at })
  const { wait, trouble } = app
  const { services } = list
  const isHere = useRef(false)
  useEffect(() => {
    isHere.current = true
    return () => {
      isHere.current = false
      setApp(notRunning)
    }
  }, [setApp])
  const open = (page: string) => {
    if (pagesOpenHere()) dispatch(previewLink({ url: page, sessionId }))
    else window.open(page, "_blank", "noreferrer")
  }
  const ask = async (words: string) => {
    setApp({ ...notRunning, asks: true })
    const outcome = await dispatch(
      sendMessage({ sessionId, text: words, initiator: "person" }),
    )
    if (!isHere.current) return
    const trouble = outcome === "not-asked" ? ({ why: "unanswered" } as const) : null
    setApp((now) => (now.asks ? { ...notRunning, trouble } : now))
  }
  const waitFor = ({ serviceId }: Service, after: number) =>
    setApp({ ...notRunning, wait: { serviceId, after, beside } })
  useEffect(() => {
    if (wait === null) return
    const news = newsOf(wait, list)
    if (news.is === "waiting") return
    if (news.is === "open") {
      setApp(notRunning)
      if (pagesOpenHere() && mayOpenOver(wait, beside)) open(news.page)
      return
    }
    const { trouble } = news
    const next = pressOf(services ?? [], { trouble })
    if (trouble.why === "port_taken" && next.does === "ask" && !isAsking)
      return void ask(next.words)
    setApp({ ...notRunning, trouble })
  })
  useEffect(() => {
    if (trouble && services && !isStillTrue(trouble, services)) setApp(notRunning)
  }, [trouble, services, setApp])
  const known = useRef(services)
  useEffect(() => {
    known.current = services
  }, [services])
  useEffect(() => {
    if (wait === null) return
    const late = () => setApp({ ...notRunning, trouble: noAnswer(wait, known.current) })
    const timer = setTimeout(late, ANSWERS_WITHIN_MS)
    return () => clearTimeout(timer)
  }, [wait, setApp])
  if (services === undefined) return null
  const press = pressOf(services, app)
  const asks = press.does !== "open" && (app.asks || isAsking)
  const acted = actOnApp(services, list.acts)
  const isHeld = wait !== null || asks || acted !== null
  const says = asks ? "Asking…" : acted ? `${underWay[acted]}…` : pressWords(press)
  const onPress = () => {
    if (isHeld) return
    switch (press.does) {
      case "open":
        setApp(notRunning)
        return open(press.page)
      case "ask":
        return void ask(press.words)
      case "wait":
        return waitFor(press.service, press.service.run - 1)
      case "start":
        void act(press.service.serviceId, "start")
        return waitFor(press.service, press.service.run)
    }
  }
  return (
    <Button
      variant="tinted"
      size="30"
      aria-disabled={isHeld}
      data-run-app={isHeld ? "waits" : press.does}
      onClick={onPress}
    >
      {wait !== null ? "Starting…" : says}
    </Button>
  )
}
