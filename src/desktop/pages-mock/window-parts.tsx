import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { createPortal } from "react-dom"
import { CloudUpload, Laptop, LockKeyhole, Share } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import {
  closeView,
  openArtifact,
  deleteAsked,
  deleteClosed,
  openSession,
} from "../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../workspace/adapters/store/hooks"
import { useSidebarView } from "../workspace/ui/chrome/sidebar-view"
import { DropdownMenuLabel } from "@nessa-ui/react/dropdown-menu"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../ui/menu"
import { BrowserStage } from "./browser"
import { pagesMockOn } from "./flag"
import { showScene, startScenes } from "./driver"
import { CloudUsage, setSync, statusOf } from "./cloud-status"
import { isLive, newest, setMock, useMock, you, type Member } from "./model"
import { approvalCode, RecoveryCode } from "./recovery-code"
import { PublishDialog } from "./publish-dialog"
import { TripApp } from "./trip-app"
import "./publish.css"

const alone: readonly string[] = []
const testers = ["Maya", "Tom"] as const

export function PagesMockWindow() {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const ready = useWorkspaceSelector((state) => state.workspace.status === "ready")
  const showing = useRef(sidebar)
  useLayoutEffect(() => {
    showing.current = sidebar
  }, [sidebar])
  useEffect(() => {
    if (!ready) return
    return startScenes({
      openArtifact: (sessionId, artifactId) => {
        void dispatch(openSession({ sessionId }))
        dispatch(openArtifact({ sessionId, artifactId }))
      },
      askDelete: (sessionId) =>
        dispatch(sessionId === null ? deleteClosed() : deleteAsked({ sessionId })),
      openChat: (sessionId) => void dispatch(openSession({ sessionId })),
      closeView: () => dispatch(closeView()),
      showLibrary: () => showing.current?.dispatch({ type: "showLibrary" }),
      leaveLibrary: () => showing.current?.dispatch({ type: "workspaceMoved" }),
      showApp: (appId) => showing.current?.dispatch({ type: "showApp", appId }),
      openSettings: (page) =>
        window.dispatchEvent(
          new CustomEvent("nessa:open-settings", {
            detail: page === "accounts" ? page : undefined,
          }),
        ),
      closeSettings: () =>
        document.querySelector<HTMLElement>(".settings-footer button")?.click(),
    })
  }, [dispatch, ready])
  return createPortal(
    <>
      <PublishDialog />
      <BrowserStage />
    </>,
    document.body,
  )
}

export function useDocTogether(mocked: boolean): readonly string[] {
  const live = useMock((state) => state.docLive)
  const here = useMock((state) =>
    state.docPeople
      .filter((each) => each.here && each.role !== "owner")
      .map((each) => each.name)
      .join(","),
  )
  return useMemo(
    () => (mocked && live && here ? here.split(",") : alone),
    [mocked, live, here],
  )
}

export function MockTripPage() {
  const draft = useMock((state) => state.draft && state.dialog === null)
  const [number, setNumber] = useState(5)
  const [loading, setLoading] = useState(false)
  useEffect(() => {
    if (!draft) return
    setNumber(5)
    const timer = window.setTimeout(() => {
      setNumber(6)
      setLoading(true)
      window.setTimeout(() => setLoading(false), 500)
    }, 6000)
    return () => window.clearTimeout(timer)
  }, [draft])
  return (
    <div className="pm-app-frame">
      {draft ? (
        <div className="pm-draft">
          <span>
            Draft {number}{" "}
            <small>{loading ? "reloading for everyone…" : "on test content"}</small>
          </span>
          <Button variant="inverse" size="28" onClick={() => showScene("publish-update")}>
            Publish draft
          </Button>
        </div>
      ) : null}
      <TripApp
        key={draft ? number : "alone"}
        me={you}
        others={draft ? testers : alone}
        total
      />
    </div>
  )
}

const stackShown = 3
const doing: Readonly<Record<Member["role"], string>> = {
  owner: "Owner",
  edit: "Can edit",
  comment: "Can comment",
  view: "Can view",
}

function goToCaret(name: string) {
  document
    .querySelector(`.pm-caret[data-name="${name}"]`)
    ?.scrollIntoView({ block: "center", behavior: "smooth" })
}

function Here({ members }: { members: readonly Member[] }) {
  const here = members.filter((member) => member.here && member.kind !== "agent")
  const more = here.length - stackShown
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="pm-here"
          aria-label={`${here.length} people here`}
        >
          {here.slice(0, stackShown).map((member) => (
            <RandomAvatar key={member.id} seed={member.id} name={member.name} />
          ))}
          {more > 0 ? <span className="pm-here-more">+{more}</span> : null}
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="pm-here-list">
        <DropdownMenuLabel>{here.length} here now</DropdownMenuLabel>
        {here.map((member) => (
          <MenuItem key={member.id} onSelect={() => goToCaret(member.name)}>
            <RandomAvatar className="pm-avatar" seed={member.id} name={member.name} />
            <span>{member.name}</span>
            <small>{member.name === you ? "You" : doing[member.role]}</small>
          </MenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function MockShareAction({ kind }: { kind: "app" | "doc" }) {
  const live = useMock(isLive)
  const latest = useMock((state) => newest(state) > state.live)
  const docLive = useMock((state) => state.docLive)
  const people = useMock((state) => state.docPeople)
  const copy = useMock((state) => state.copyOpen)
  if (copy) return null
  const label = kind === "doc" ? "Share" : !live ? "Publish" : latest ? "Update" : "Share"
  return (
    <>
      {kind === "doc" && docLive ? <Here members={people} /> : null}
      <Button
        variant={kind === "app" && !live ? "inverse" : "tinted"}
        size="28"
        className="pm-share"
        onClick={() => setMock({ dialog: kind })}
      >
        <Share />
        {label}
      </Button>
    </>
  )
}

export function MockArtifactNote({ kind }: { kind: "app" | "doc" }) {
  const live = useMock(isLive)
  const copy = useMock((state) => state.copyOpen)
  if (kind === "doc" && copy)
    return <span className="artifact-toolbar-note">Copy from MacBook Pro, 2 h ago</span>
  if (kind === "app" && live)
    return (
      <span className="artifact-toolbar-note">
        <span className="pm-live">Live</span>
      </span>
    )
  return null
}

export function useCopyOpen(): boolean {
  return useMock((state) => state.copyOpen)
}

export function MockLibraryNotice() {
  const keep = useMock((state) => state.keepCopies || !pagesMockOn)
  const mode = useMock((state) => state.library)
  if (mode === "asleep")
    return (
      <div className="pm-asleep">
        <Laptop aria-hidden="true" />
        <span>
          MacBook Pro is asleep
          <small>
            You’re seeing its copies from 2 hours ago. You can read them, not edit.
          </small>
        </span>
      </div>
    )
  if (mode === "locked") return <Unlock />
  if (!keep)
    return (
      <div className="pm-asleep">
        <CloudUpload aria-hidden="true" />
        <span>
          Read these when this computer is off
          <small>Nessa Cloud keeps encrypted copies only you can open.</small>
        </span>
        <Button variant="tinted" size="28" onClick={() => setSync(true)}>
          Sync
        </Button>
      </div>
    )
  return null
}

function Unlock() {
  const [way, setWay] = useState<"ask" | "asked" | "code">("ask")
  useEffect(() => {
    if (way !== "asked") return
    const timer = window.setTimeout(() => showScene("library-asleep"), 4000)
    return () => window.clearTimeout(timer)
  }, [way])
  if (way === "asked")
    return (
      <div className="pm-asleep">
        <Laptop aria-hidden="true" />
        <span>
          Approve this computer on MacBook Pro
          <small>Check that both show {approvalCode}.</small>
        </span>
      </div>
    )
  return (
    <div className="pm-asleep">
      <LockKeyhole aria-hidden="true" />
      <span>
        Synced artifacts are locked on this computer
        <small>
          {way === "code"
            ? "Enter the recovery code you saved."
            : "Approve it once from a device you already use."}
        </small>
      </span>
      {way === "code" ? (
        <RecoveryCode onOpen={() => showScene("library-asleep")} />
      ) : (
        <span className="pm-password">
          <Button variant="ghost" size="28" onClick={() => setWay("code")}>
            Use recovery code
          </Button>
          <Button variant="inverse" size="28" onClick={() => setWay("asked")}>
            Ask MacBook Pro
          </Button>
        </span>
      )}
    </div>
  )
}

function useStatusElsewhere(id: string) {
  return useMock((state) => pagesMockOn && statusOf(state, id) === "synced")
}

export function useCopyMeta(id: string): string | null {
  const asleep = useMock((state) => state.library === "asleep")
  const elsewhere = useStatusElsewhere(id)
  return asleep && elsewhere ? "Copy from MacBook Pro" : null
}

export function useCardLocked(id: string): boolean {
  const locked = useMock((state) => state.library === "locked")
  const elsewhere = useStatusElsewhere(id)
  return locked && elsewhere
}

export function MockCloudAccount({
  Group,
}: {
  Group: (props: { title?: string; children: ReactNode }) => ReactNode
}) {
  const paused = useMock((state) => state.paused)
  const paid = useMock((state) => state.paid)
  return (
    <>
      <Group title="Nessa Cloud">
        <div className="pm-row">
          <RandomAvatar className="pm-avatar" seed="saurav" name={you} />
          <span className="pm-row-text">
            <span className="pm-row-name">{you}</span>
            <small>
              {paused ? "Publishing is paused" : paid ? "Paid plan" : "Free plan"}
            </small>
          </span>
          <button type="button" className="pm-text">
            Sign out
          </button>
        </div>
        <CloudUsage />
      </Group>
    </>
  )
}
