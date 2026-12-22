import { useEffect, useRef, useState, type ReactNode } from "react"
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
import { approvalCode, RecoveryCode } from "./recovery-code"
import { LibraryPage } from "../library/ui/library-page"
import { lisbonNotes } from "./sample-ids"
import nessaMark from "../../../src-tauri/icons/nessa-icon.svg"
import {
  addressOf,
  privateHostOf,
  setMock,
  useMock,
  you,
  type BrowserPage,
} from "./model"
import { DocCursors, useDocTyping } from "./doc-live"
import { showScene } from "./driver"
import { Face, TripApp } from "./trip-app"
import "./browser.css"

const everyone = [you, "Tom"] as const
const stackShown = 3
const tomSees = [you, "Maya", "Priya", "Ken", "Rita"] as const
const nobody: readonly string[] = []

const docPages: readonly BrowserPage[] = [
  "doc",
  "doc-invite",
  "doc-wait",
  "doc-public",
  "doc-denied",
  "doc-removed",
]
const closedDocs: readonly BrowserPage[] = [
  "doc-invite",
  "doc-wait",
  "doc-denied",
  "doc-removed",
]
const endPages: readonly BrowserPage[] = ["full", "removed", "gone", ...closedDocs]
const webPages: readonly BrowserPage[] = ["web", "web-locked", "sample"]

export function BrowserStage() {
  const page = useMock((state) => state.browser)
  const address = useMock((state) => state.address)
  const paid = useMock((state) => state.paid)
  const open = useMock((state) => state.docPublic)
  const docAddress = useMock((state) => state.docAddress)
  const reach = useMock((state) => state.reach)
  if (page === null) return null
  const web = webPages.includes(page)
  const doc = docPages.includes(page)
  const where = web
    ? "cloud.nessalabs.ai/library"
    : closedDocs.includes(page)
      ? "cloud.nessalabs.ai/open"
      : doc
        ? open
          ? addressOf(docAddress)
          : privateHostOf("doc")
        : page === "home"
          ? "nessa.page"
          : reach === "invited"
            ? privateHostOf("app")
            : addressOf(address)
  const title = web
    ? "Library · Nessa"
    : closedDocs.includes(page)
      ? "Nessa pages"
      : doc
        ? "Lisbon notes"
        : page === "home" || page === "gone" || page === "removed"
          ? "Nessa pages"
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
            {web || title === "Nessa pages" ? (
              <img src={nessaMark} alt="" />
            ) : doc ? (
              <FileText />
            ) : (
              <TripIcon />
            )}
            {title}
          </span>
        </div>
        <div className="pm-bar">
          <ArrowLeft aria-hidden="true" />
          <ArrowRight aria-hidden="true" data-off="" />
          <RotateCw aria-hidden="true" />
          <span className="pm-address">
            <LockKeyhole aria-hidden="true" />
            <span>{where}</span>
          </span>
        </div>
        <div className="pm-content">
          <Page page={page} />
          {web || page === "home" || paid || closedDocs.includes(page) ? null : (
            <MadeWithNessa quiet={endPages.includes(page)} />
          )}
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
          art={<Faces names={tenPeople} size={40} />}
          title="It’s full right now"
          text="Ten people are inside. You’ll go in as soon as someone leaves."
          action="Try again"
          onAction={() => showScene("open-join")}
        />
      )
    case "removed":
      return (
        <Notice
          art={<Sheet mark={<LockKeyhole />} />}
          title="You no longer have access"
          text="Ask the person who invited you if that was a mistake."
        />
      )
    case "gone":
      return (
        <Notice
          art={<Sheet />}
          title="This page was deleted"
          text="Ask the person who shared it if they have a new link."
        />
      )
    case "home":
      return <NessaPagesHome />
    case "doc-invite":
      return (
        <Notice
          art={<Sheet mark={<LockKeyhole />} />}
          title="Sign in to open this page"
          text="You need a Nessa account. It’s free."
          action="Continue with Nessa"
          onAction={() => showScene("doc-wait")}
        />
      )
    case "doc-wait":
      return <DocWait />
    case "doc-public":
      return (
        <>
          <GuestDoc me="" typing={false} readOnly />
          <div className="pm-room">
            <button
              type="button"
              className="pm-room-bar"
              onClick={() => showScene("doc-guest", { docPublic: true })}
            >
              Sign in to edit
            </button>
          </div>
        </>
      )
    case "doc-denied":
      return <DocDenied />
    case "doc-removed":
      return (
        <Notice
          art={<Sheet mark={<LockKeyhole />} />}
          title="You no longer have access to this doc"
          text={`Ask ${you} if that was a mistake.`}
        />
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

function DocWait() {
  useEffect(() => {
    const timer = window.setTimeout(() => showScene("doc-guest"), 6000)
    return () => window.clearTimeout(timer)
  }, [])
  return (
    <Notice
      art={<Sheet mark={<LockKeyhole />} />}
      title="Almost there"
      text={`This doc is end-to-end encrypted. It opens here as soon as one of ${you}’s devices is online to unlock it.`}
    />
  )
}

function DocDenied() {
  const [asked, setAsked] = useState(false)
  return (
    <Notice
      art={<Sheet mark={<LockKeyhole />} />}
      title={asked ? "You asked to open it" : "You can’t open this page"}
      text={
        asked
          ? "If the owner says yes, you’ll get an email."
          : "It may be private, or the link may be wrong."
      }
      action={asked ? undefined : "Ask to open it"}
      onAction={() => setAsked(true)}
    />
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

const tenPeople = [
  "Saurav",
  "Maya",
  "Tom",
  "Priya",
  "Rita",
  "Ken",
  "Ana",
  "Joao",
  "Lena",
  "Omar",
] as const

function Notice({
  art,
  title,
  text,
  action,
  onAction,
}: {
  art: ReactNode
  title: string
  text: string
  action?: string
  onAction?: () => void
}) {
  return (
    <div className="pm-notice">
      {art}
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

function Sheet({ mark }: { mark?: ReactNode }) {
  return (
    <span className="pm-sheet" data-gone={mark ? undefined : ""} aria-hidden="true">
      <i />
      <i />
      <i />
      <i />
      {mark ? <b>{mark}</b> : null}
    </span>
  )
}

function MadeWithNessa({ quiet }: { quiet: boolean }) {
  return (
    <button
      type="button"
      className="pm-made"
      data-quiet={quiet || undefined}
      aria-label="Made with Nessa"
      onClick={() => showScene("open-home")}
    >
      <img src={nessaMark} alt="" />
      <span>Made with Nessa</span>
    </button>
  )
}

function NessaPagesHome() {
  return (
    <div className="pm-home">
      <img src={nessaMark} alt="" />
      <h2>Make it, share the link, use it together</h2>
      <p>Ask Nessa for an app or a doc. Anyone you send it to can join in.</p>
      <button type="button" className="pm-solid">
        Get Nessa
      </button>
      <div className="pm-home-shot" inert>
        <TripApp me="" others={everyone} readOnly />
      </div>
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
            <Faces names={[me, ...others].slice(0, stackShown)} size={24} />
            {others.length >= stackShown ? (
              <span className="pm-more-faces">+{others.length + 1 - stackShown}</span>
            ) : null}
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
  const [way, setWay] = useState<"ask" | "asked" | "code">("ask")
  useEffect(() => {
    if (way !== "asked") return
    const timer = window.setTimeout(() => showScene("library-web"), 4000)
    return () => window.clearTimeout(timer)
  }, [way])
  return (
    <div className="pm-web pm-web-center" data-surface="desktop">
      <img src={nessaMark} alt="" />
      <h2>{way === "asked" ? "Approve on MacBook Pro" : "Open your artifacts here"}</h2>
      {way === "asked" ? <p>Check that both show {approvalCode}.</p> : null}
      {way === "ask" ? (
        <>
          <p>Approve this browser from a device you already use.</p>
          <button type="button" className="pm-solid" onClick={() => setWay("asked")}>
            Ask MacBook Pro
          </button>
          <button type="button" className="pm-quiet" onClick={() => setWay("code")}>
            Use recovery code
          </button>
        </>
      ) : null}
      {way === "code" ? <RecoveryCode onOpen={() => showScene("library-web")} /> : null}
      {way !== "ask" ? (
        <button type="button" className="pm-quiet" onClick={() => setWay("ask")}>
          Cancel
        </button>
      ) : null}
    </div>
  )
}

function SamplePage() {
  const sample = useMock((state) => state.sample)
  return (
    <div className="pm-notice">
      <h2>{sample}</h2>
      <p>This one isn’t drawn in the mock.</p>
      <button
        type="button"
        className="pm-solid"
        onClick={() => setMock({ browser: "web", sample: null })}
      >
        Back to Library
      </button>
    </div>
  )
}
