import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react"
import { createPortal } from "react-dom"
import { CloudUpload, Laptop, LockKeyhole, Share } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import {
  closeView,
  openArtifact,
  openSession,
} from "../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../workspace/adapters/store/hooks"
import { useSidebarView } from "../workspace/ui/chrome/sidebar-view"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../ui/menu"
import { DesktopIcon } from "../ui/icons"
import { BrowserStage } from "./browser"
import { pagesMockOn } from "./flag"
import { showScene, startScenes } from "./driver"
import { CloudUsage } from "./cloud-library"
import { isLive, newest, setMock, useMock, you, type Member } from "./model"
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
      openChat: (sessionId) => void dispatch(openSession({ sessionId })),
      closeView: () => dispatch(closeView()),
      showLibrary: () => showing.current?.dispatch({ type: "showLibrary" }),
      leaveLibrary: () => showing.current?.dispatch({ type: "workspaceMoved" }),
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
  return mocked && live ? docOthers : alone
}

const docOthers = ["Maya", "Tom"] as const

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

function Here({ members }: { members: readonly Member[] }) {
  const here = members.filter((member) => member.here && member.kind !== "agent")
  return (
    <span className="pm-here" title={here.map((member) => member.name).join(", ")}>
      {here.map((member) => (
        <RandomAvatar key={member.id} seed={member.id} name={member.name} />
      ))}
    </span>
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
        <Button
          variant="tinted"
          size="28"
          onClick={() => setMock({ dialog: "password" })}
        >
          Keep copies
        </Button>
      </div>
    )
  return null
}

function Unlock() {
  const [asked, setAsked] = useState(false)
  const [password, setPassword] = useState("")
  useEffect(() => {
    if (!asked) return
    const timer = window.setTimeout(() => showScene("library-asleep"), 2600)
    return () => window.clearTimeout(timer)
  }, [asked])
  const unlock = () => showScene("library-asleep")
  if (asked)
    return (
      <div className="pm-asleep">
        <Laptop aria-hidden="true" />
        <span>
          Approve this computer on MacBook Pro
          <small>Check that both show 4182.</small>
        </span>
      </div>
    )
  return (
    <div className="pm-asleep">
      <LockKeyhole aria-hidden="true" />
      <span>
        Your other computers’ copies are locked
        <small>Your Library password opens them here.</small>
      </span>
      <span className="pm-password">
        <input
          type="password"
          aria-label="Library password"
          placeholder="Password"
          autoComplete="current-password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && password !== "") unlock()
          }}
        />
        <Button variant="inverse" size="28" disabled={password === ""} onClick={unlock}>
          Unlock
        </Button>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon-sm" label="Other ways to unlock">
              <DesktopIcon name="moreHorizontal" size={15} />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <MenuItem onSelect={() => setAsked(true)}>Ask MacBook Pro</MenuItem>
            <MenuItem onSelect={unlock}>Use the recovery code</MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </span>
    </div>
  )
}

const awake = new Set(["trip-planner.html", "lisbon-notes.md"])

export function useCopyMeta(name: string): string | null {
  const mode = useMock((state) => state.library)
  const live = useMock(isLive) && pagesMockOn
  if (mode === "asleep" && !awake.has(name)) return "Copy from MacBook Pro"
  if (live && name === "trip-planner.html") return "Live on nessa.page"
  return null
}

export function useCardLocked(name: string): boolean {
  const mode = useMock((state) => state.library)
  return mode === "locked" && !awake.has(name)
}

export function MockCloudAccount({
  Group,
}: {
  Group: (props: { title?: string; children: ReactNode }) => ReactNode
}) {
  const paused = useMock((state) => state.paused)
  return (
    <>
      <Group title="Nessa Cloud">
        <div className="pm-row">
          <RandomAvatar className="pm-avatar" seed="saurav" name={you} />
          <span className="pm-row-text">
            <span className="pm-row-name">{you}</span>
            <small>{paused ? "Publishing is paused" : "Free plan"}</small>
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
