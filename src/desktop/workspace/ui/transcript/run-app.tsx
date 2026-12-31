import { Button } from "@nessa-ui/react/button"
import { useContext, useEffect, useRef, type Dispatch, type SetStateAction } from "react"
import { useFeature } from "../../../app-mode/adapters/app-mode-preference"
import type { ServicesSource } from "../../../services/application/ports"
import {
  isStillTrue,
  mayOpenOver,
  newsOf,
  noAnswer,
  notRunning,
  pressOf,
  type AppRun,
} from "../../../services/model/run-app"
import type { Service } from "../../../services/model/service"
import { ServicesContext } from "../../../services/ui/services-context"
import { useServices } from "../../../services/ui/use-services"
import { sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { previewLink } from "../../adapters/store/link-commands"
import { selectLinkPreview, selectTranscript } from "../../adapters/store/selectors"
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
    setApp({ wait: { for: "agent" }, trouble: null })
    const outcome = await dispatch(
      sendMessage({ sessionId, text: words, initiator: "person" }),
    )
    if (!isHere.current || outcome === "sent" || outcome === "waiting") return
    setApp(
      outcome === "not-asked"
        ? { wait: null, trouble: { why: "unanswered" } }
        : notRunning,
    )
  }
  const waitFor = ({ serviceId }: Service, after: number) =>
    setApp({ wait: { for: "run", serviceId, after, beside }, trouble: null })
  useEffect(() => {
    if (wait === null) return
    const news = newsOf(wait, list)
    if (news.is === "waiting") return
    if (news.is === "taken") return void ask(news.words)
    setApp({ wait: null, trouble: news.is === "trouble" ? news.trouble : null })
    if (news.is === "open" && pagesOpenHere() && mayOpenOver(wait, beside))
      open(news.page)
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
    const late = () => setApp({ wait: null, trouble: noAnswer(wait, known.current) })
    const timer = setTimeout(late, ANSWERS_WITHIN_MS)
    return () => clearTimeout(timer)
  }, [wait, setApp])
  if (services === undefined) return null
  const press = pressOf(services, app)
  const onPress = () => {
    if (wait !== null) return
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
      aria-disabled={wait !== null}
      data-run-app={wait === null ? press.does : "waits"}
      onClick={onPress}
    >
      {wait !== null
        ? wait.for === "run"
          ? "Starting…"
          : "Asking…"
        : press.does === "open"
          ? "Open app"
          : "Run app"}
    </Button>
  )
}
