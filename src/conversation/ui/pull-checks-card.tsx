import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { Check, GitMerge, GitPullRequest, X } from "lucide-react"
import { ActivityRings } from "@nessa-ui/react/activity-rings"
import { MiniView, MiniViewNote, MiniViewTile } from "@nessa-ui/react/mini-view"
import type { PullChecks, PullPlace } from "../application/pull-checks"
import type { AgentView } from "../model/agent-view"
import {
  checksSaid,
  pullAddress,
  troubleSaid,
  type ChecksSaid,
  type PullAsk,
  type PullRead,
} from "../model/pull-checks"
import { useOnScreen } from "./use-on-screen"
import "./pull-checks-card.css"

export type ReadsPullChecks = {
  readonly checks: PullChecks
  readonly placeOf: (sessionId: string | undefined) => PullPlace
}

const PullChecksContext = createContext<ReadsPullChecks | undefined>(undefined)

export const PullChecksProvider = PullChecksContext.Provider

const notTheirs: PullRead = { kind: "notTheirs" }
const unread = () => undefined
const unfollowed = () => unread

function usePullChecks(
  pull: PullAsk,
  sessionId: string | undefined,
  isSeen: boolean,
): PullRead | undefined {
  const reads = useContext(PullChecksContext)
  const { repository, number } = pull
  const place = reads?.placeOf(sessionId)
  const gateway = place?.gateway
  useEffect(() => {
    if (!reads || !isSeen || gateway === undefined) return
    return reads.checks.see(reads.placeOf(sessionId), { repository, number })
  }, [reads, sessionId, gateway, repository, number, isSeen])
  return useSyncExternalStore(reads?.checks.subscribe ?? unfollowed, () =>
    reads && place ? reads.checks.said(place, pull) : notTheirs,
  )
}

const looks = {
  passed: { tone: "green", Icon: Check },
  failed: { tone: "red", Icon: X },
  merged: { tone: "neutral", Icon: GitMerge },
  running: { tone: "neutral", Icon: GitPullRequest },
  quiet: { tone: "neutral", Icon: GitPullRequest },
} as const

function Counting({
  name,
  title,
  said,
}: {
  name: string
  title: string
  said: Extract<ChecksSaid, { look: "counting" }>
}) {
  const { passed, failed, total, now } = said
  return (
    <MiniView label={`Checks of ${name}`} className="agent-view-card pull-checks">
      <ActivityRings
        className="pull-checks-ring"
        aria-hidden="true"
        describeValues={false}
        thickness={7}
        rings={[
          { id: "passed", value: passed, goal: total, color: "var(--nessa-view-green)" },
        ]}
        renderCenter={() => <span className="pull-checks-count">{passed}</span>}
      />
      <span className="pull-checks-words nessa-text-3">
        <strong className="pull-checks-title">{title}</strong>
        <span>
          {`${passed} of ${total} passed${failed > 0 ? ", " : ""}`}
          {failed > 0 ? (
            <span className="pull-checks-failed">{`${failed} failed`}</span>
          ) : null}
        </span>
        <span className="pull-checks-now">{`Waiting for ${now}`}</span>
      </span>
    </MiniView>
  )
}

function Told({ name, read }: { name: string; read: PullRead | undefined }) {
  if (read?.kind === "read") {
    const { title } = read.pull
    const said = checksSaid(read.pull)
    if (said.look === "counting") return <Counting {...{ name, title, said }} />
    const { tone, Icon } = looks[said.look]
    return <Note {...{ tone, Icon, title }} detail={said.words} />
  }
  const why =
    read === undefined
      ? "Reading its checks"
      : read.kind === "trouble"
        ? troubleSaid[read.why]
        : "Open it on GitHub"
  return <Note {...looks.quiet} title={name} detail={why} />
}

function Note({
  tone,
  Icon,
  title,
  detail,
}: (typeof looks)[keyof typeof looks] & { title: string; detail: string | undefined }) {
  return (
    <MiniViewNote
      className="agent-view-card"
      leading={
        <MiniViewTile tone={tone} className="agent-view-tile">
          <Icon />
        </MiniViewTile>
      }
      title={<span className="agent-view-title">{title}</span>}
      detail={detail}
    />
  )
}

const endings: ReadonlySet<string> = new Set(["passed", "failed", "merged"])

function useNews(about: string, read: PullRead | undefined): string {
  const [news, setNews] = useState("")
  const counted = useRef<string>(undefined)
  useEffect(() => {
    if (read?.kind !== "read") {
      counted.current = undefined
      setNews("")
      return
    }
    const said = checksSaid(read.pull)
    if (said.look === "counting" || said.look === "running") {
      counted.current = about
      setNews("")
    } else if (endings.has(said.look)) {
      setNews(counted.current === about ? `${read.pull.title}: ${said.words}` : "")
      counted.current = undefined
    }
  }, [about, read])
  return news
}

export function PullChecksCard({
  view,
  pull,
  sessionId,
}: {
  view: AgentView
  pull: PullAsk
  sessionId: string | undefined
}) {
  const place = useRef<HTMLDivElement>(null)
  const isOpen = view.state === "open"
  const isOnScreen = useOnScreen(place)
  const read = usePullChecks(pull, sessionId, isOpen && isOnScreen)
  const name = `${pull.repository} #${pull.number}`
  const news = useNews(name, isOpen ? read : undefined)
  const shortName = name.slice(name.indexOf("/") + 1)
  const facts = isOpen && read?.kind === "read" ? read.pull : undefined
  const said = facts && checksSaid(facts)
  const inFull = [
    facts?.title ?? name,
    ...(said?.look === "counting" ? [`Waiting for ${said.now}`] : []),
  ].join("\n")
  return (
    <div
      ref={place}
      className="pull-checks-place"
      data-view={view.viewId}
      data-view-state={view.state}
    >
      <a
        href={pullAddress(pull)}
        target="_blank"
        rel="noreferrer"
        className="pull-checks-link"
        title={inFull}
        aria-label={`Open ${name} on GitHub`}
        aria-describedby={`${view.viewId}-checks`}
      />
      <div id={`${view.viewId}-checks`}>
        {isOpen ? (
          <Told name={shortName} read={read} />
        ) : (
          <Note {...looks.quiet} title={shortName} detail="No longer followed" />
        )}
      </div>
      <p role="status" className="sr-only">
        {isOpen ? news : ""}
      </p>
    </div>
  )
}
