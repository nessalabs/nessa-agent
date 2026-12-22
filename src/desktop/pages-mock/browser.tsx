import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import {
  ArrowLeft,
  ArrowRight,
  CloudOff,
  Copy,
  FileText,
  Link2,
  LockKeyhole,
  RotateCw,
  UserPlus,
} from "lucide-react"
import { DocumentEditor } from "@nessa-ui/react/lazy/document-editor"
import type { DocumentEditorHandle } from "@nessa-ui/react/document-editor"
import { LibraryPage } from "../library/ui/library-page"
import { lisbonNotes } from "../workspace/adapters/in-memory/sample-pages"
import nessaMark from "../../../src-tauri/icons/nessa-icon.svg"
import { addressOf, setMock, useMock, you, type BrowserPage } from "./model"
import { DocCursors, useDocTyping } from "./doc-live"
import { showScene } from "./driver"
import { Face, TripApp } from "./trip-app"
import "./browser.css"

const everyone = [you, "Tom"] as const
const tomSees = [you, "Maya"] as const
const nobody: readonly string[] = []

const docPages: readonly BrowserPage[] = ["doc", "doc-join"]
const webPages: readonly BrowserPage[] = ["web", "web-locked"]

export function BrowserStage() {
  const page = useMock((state) => state.browser)
  const address = useMock((state) => state.address)
  const sample = useMock((state) => state.sample)
  if (page === null) return null
  const web = webPages.includes(page)
  const doc = docPages.includes(page)
  const where =
    page === "sample" && sample
      ? sample.address
      : web
        ? "cloud.nessalabs.ai/library"
        : doc
          ? "lisbon-notes-saurav.nessa.page"
          : addressOf(address)
  const title =
    page === "sample" && sample
      ? sample.name
      : web
        ? "Library · Nessa"
        : doc
          ? "Lisbon notes"
          : "Lisbon, June"
  return (
    <div className="pm-stage" data-browser-page={page}>
      <div className="pm-window">
        <div className="pm-tabs">
          <span className="pm-lights" aria-hidden="true">
            <i />
            <i />
            <i />
          </span>
          <span className="pm-tab">
            {web ? <img src={nessaMark} alt="" /> : doc ? <FileText /> : <TripIcon />}
            {title}
          </span>
        </div>
        <div className="pm-bar">
          <ArrowLeft aria-hidden="true" />
          <ArrowRight aria-hidden="true" data-off="" />
          <RotateCw aria-hidden="true" />
          <span className="pm-address">
            <LockKeyhole aria-hidden="true" />
            {where}
          </span>
        </div>
        <div className="pm-content">
          <Page page={page} />
        </div>
      </div>
    </div>
  )
}

function TripIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <rect width="14" height="14" rx="4" fill="#1f4fd1" />
      <circle cx="7" cy="7" r="2.6" fill="none" stroke="#fff" strokeWidth="1.4" />
    </svg>
  )
}

function Page({ page }: { page: BrowserPage }) {
  const guest = useMock((state) => state.guest)
  const updated = useMock((state) => state.live > 3)
  switch (page) {
    case "join":
      return (
        <>
          <TripApp me="" others={nobody} readOnly />
          <JoinCard
            what="Lisbon, June"
            here={[you, "Tom"]}
            onJoin={(name) => showScene("open-together", { guest: name })}
          />
        </>
      )
    case "app":
      return (
        <>
          <TripApp key={guest} me={guest || "Maya"} others={everyone} total={updated} />
          <RoomBar me={guest || "Maya"} others={everyone} />
        </>
      )
    case "view":
      return (
        <>
          <TripApp me={guest} others={everyone} readOnly />
          <RoomBar me={guest} others={everyone} viewing />
        </>
      )
    case "offline":
      return (
        <>
          <TripApp me={guest || "Maya"} others={nobody} />
          <RoomBar me={guest || "Maya"} others={nobody} offline />
        </>
      )
    case "remix":
      return (
        <>
          <TripApp me={guest} others={nobody} readOnly />
          <CopyCard />
        </>
      )
    case "full":
      return (
        <Notice
          title="It’s full right now"
          text="Ten people are here already. The page lets you in when someone leaves."
          action="Try again"
          onAction={() => showScene("open-join")}
        />
      )
    case "removed":
      return (
        <Notice
          title="You no longer have access"
          text="Ask the person who invited you if that was a mistake."
        />
      )
    case "gone":
      return (
        <Notice title="Nothing is published here" text="The owner took this page down." />
      )
    case "doc-join":
      return (
        <>
          <GuestDoc me="" typing={false} readOnly />
          <JoinCard
            what="Lisbon notes"
            here={[you, "Maya"]}
            onJoin={(name) => showScene("doc-guest", { guest: name })}
          />
        </>
      )
    case "doc":
      return (
        <>
          <GuestDoc me={guest || "Tom"} typing />
          <RoomBar me={guest || "Tom"} others={tomSees} />
        </>
      )
    case "sample":
      return <SamplePage />
    case "web-locked":
      return <WebUnlock />
    case "web":
      return (
        <div className="pm-web" data-surface="desktop">
          <header className="pm-web-head">
            <img src={nessaMark} alt="" />
            <span>Nessa Cloud</span>
            <Face name={you} size={26} />
          </header>
          <LibraryPage />
        </div>
      )
  }
}

function JoinCard({
  what,
  here,
  onJoin,
}: {
  what: string
  here: readonly string[]
  onJoin: (name: string) => void
}) {
  const [name, setName] = useState("")
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => field.current?.focus({ preventScroll: true }), [])
  const join = () => onJoin(name.trim() || "Maya")
  return (
    <div className="pm-veil">
      <div className="pm-card" role="dialog" aria-label={`Join ${what}`}>
        <Faces names={here} size={30} />
        <h2>Join {what}</h2>
        <p>{here.join(" and ")} are here now.</p>
        <input
          ref={field}
          className="pm-field"
          aria-label="Your name"
          placeholder="Your name"
          value={name}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") join()
          }}
        />
        <button type="button" className="pm-solid" onClick={join}>
          Join
        </button>
        <button type="button" className="pm-quiet" onClick={() => onJoin(you)}>
          Sign in with Nessa instead
        </button>
      </div>
    </div>
  )
}

function CopyCard() {
  const [opening, setOpening] = useState(false)
  useEffect(() => {
    if (!opening) return
    const timer = window.setTimeout(
      () => showScene("publish-chat", { address: "my-trip-planner" }),
      1300,
    )
    return () => window.clearTimeout(timer)
  }, [opening])
  return (
    <div className="pm-veil">
      <div className="pm-card" role="dialog" aria-label="Make your own copy">
        <TripIcon />
        <h2>Make your own copy</h2>
        <p>You get the app and its code, empty. Nothing people wrote comes along.</p>
        <button
          type="button"
          className="pm-solid"
          disabled={opening}
          onClick={() => setOpening(true)}
        >
          {opening ? "Opening Nessa…" : "Open in Nessa"}
        </button>
        <button
          type="button"
          className="pm-quiet"
          onClick={() => showScene("open-together", { guest: "Ken" })}
        >
          Not now
        </button>
      </div>
    </div>
  )
}

function Notice({
  title,
  text,
  action,
  onAction,
}: {
  title: string
  text: string
  action?: string
  onAction?: () => void
}) {
  return (
    <div className="pm-notice">
      <h2>{title}</h2>
      <p>{text}</p>
      {action ? (
        <button type="button" className="pm-solid" onClick={onAction}>
          {action}
        </button>
      ) : null}
    </div>
  )
}

function Faces({ names, size }: { names: readonly string[]; size: number }) {
  return (
    <span className="pm-faces">
      {names.map((name) => (
        <Face key={name} name={name} size={size} />
      ))}
    </span>
  )
}

function RoomBar({
  me,
  others,
  viewing = false,
  offline = false,
}: {
  me: string
  others: readonly string[]
  viewing?: boolean
  offline?: boolean
}) {
  const [open, setOpen] = useState(false)
  const [copied, setCopied] = useState(false)
  const remix = useMock((state) => state.remix)
  useEffect(() => {
    if (!copied) return
    const timer = window.setTimeout(() => setCopied(false), 1600)
    return () => window.clearTimeout(timer)
  }, [copied])
  return (
    <div className="pm-room" data-open={open || undefined}>
      {open ? (
        <div className="pm-room-list">
          <ul>
            <li>
              <Face name={me} size={24} />
              <span>{me}</span>
              <small>You</small>
            </li>
            {others.map((name) => (
              <li key={name}>
                <Face name={name} size={24} />
                <span>{name}</span>
                <small>{name === you ? "Owner" : "Can edit"}</small>
              </li>
            ))}
          </ul>
          {remix ? (
            <button type="button" onClick={() => setMock({ browser: "remix" })}>
              <Copy aria-hidden="true" />
              Make your own copy
            </button>
          ) : null}
          <button type="button" onClick={() => setCopied(true)}>
            <Link2 aria-hidden="true" />
            {copied ? "Link copied" : "Copy invite link"}
          </button>
        </div>
      ) : null}
      <button
        type="button"
        className="pm-room-bar"
        aria-expanded={open}
        aria-label="People here"
        onClick={() => setOpen((now) => !now)}
      >
        {offline ? (
          <>
            <CloudOff aria-hidden="true" />
            Offline. Your changes are kept.
          </>
        ) : (
          <>
            <Faces names={[me, ...others]} size={24} />
            {viewing ? "Viewing" : <UserPlus aria-hidden="true" />}
          </>
        )}
      </button>
    </div>
  )
}

function GuestDoc({
  me,
  typing,
  readOnly = false,
}: {
  me: string
  typing: boolean
  readOnly?: boolean
}) {
  const editor = useRef<DocumentEditorHandle>(null)
  const surface = useRef<HTMLDivElement>(null)
  useDocTyping(editor, surface, typing)
  const others = me === "Maya" ? [you, "Tom"] : [you, "Maya"]
  return (
    <div className="pm-doc" ref={surface}>
      <DocumentEditor
        ref={editor}
        className="artifact-document"
        defaultMarkdown={lisbonNotes}
        readOnly={readOnly}
        label="Lisbon notes"
      />
      {typing ? <DocCursors surface={surface} names={others} /> : null}
    </div>
  )
}

function WebUnlock(): ReactNode {
  const [busy, setBusy] = useState(false)
  const [password, setPassword] = useState("")
  const [other, setOther] = useState(false)
  const unlock = useCallback(() => {
    setBusy(true)
    window.setTimeout(() => showScene("library-web"), 900)
  }, [])
  return (
    <div className="pm-web pm-web-center" data-surface="desktop">
      <img src={nessaMark} alt="" />
      <h2>Unlock your Library</h2>
      <div className="pm-unlock">
        <input
          type="password"
          aria-label="Library password"
          placeholder="Library password"
          autoComplete="current-password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && password !== "") unlock()
          }}
        />
        <button
          type="button"
          className="pm-solid"
          disabled={busy || password === ""}
          onClick={unlock}
        >
          {busy ? "Unlocking…" : "Unlock"}
        </button>
      </div>
      {other ? (
        <>
          <button type="button" className="pm-quiet" onClick={unlock}>
            Use a passkey
          </button>
          <button type="button" className="pm-quiet" onClick={unlock}>
            Use the recovery code
          </button>
        </>
      ) : (
        <button type="button" className="pm-quiet" onClick={() => setOther(true)}>
          Another way in
        </button>
      )}
    </div>
  )
}

function SamplePage() {
  const sample = useMock((state) => state.sample)
  return (
    <div className="pm-notice">
      <h2>{sample?.name}</h2>
      <p>This one isn’t drawn in the mock.</p>
      <button
        type="button"
        className="pm-solid"
        onClick={() => setMock({ browser: null, sample: null })}
      >
        Back to Library
      </button>
    </div>
  )
}
