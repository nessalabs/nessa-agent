import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react"
import type { DefinitionsGetResult } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { useClock } from "../../../../clock"
import { AgentMarkdown } from "../../../../conversation"
import { ago } from "../../../model/when"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useTeamRead } from "../../../teams/ui/use-team-read"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuShortcut,
} from "../../../ui/menu"
import { mainFile, refKey, type Ref, type Saved } from "../model/definition"
import { asTyped, headingsOf } from "../model/words"
import { Contents } from "./contents"
import type { VersionText } from "../application/desk"
import { useSaved } from "./definitions-context"
import { bringTo, highlight, rangesOf } from "./scrolling"
import { AgentsWithSkill, RunsOnChoice, SkillsShort } from "./runs"

const longLines = 60
const versionsInMenu = 50

const sizeOf = (bytes: number) => `${Math.max(1, Math.round(bytes / 1024))} KB`
const folderOf = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf("/")))
const lastPart = (path: string) => path.slice(path.lastIndexOf("/") + 1)

function FileMenu({
  about,
  file,
  onFile,
}: {
  about: DefinitionsGetResult
  file: string
  onFile: (path: string) => void
}) {
  if (about.files.length < 2) return null
  const folders = [...new Set(about.files.map(({ path }) => folderOf(path)))].sort()
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <button type="button" className="defs-pick" aria-label={`File: ${file}`}>
          <span>{lastPart(file)}</span>
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="defs-long-menu">
        <MenuRadioGroup value={file} onValueChange={onFile}>
          {folders.map((folder) => (
            <div key={folder} role="group" aria-label={folder || "Top folder"}>
              {folder ? <MenuLabel>{folder}</MenuLabel> : null}
              {about.files
                .filter(({ path }) => folderOf(path) === folder)
                .map(({ path, bytes }) => (
                  <MenuRadioItem key={path} value={path}>
                    {lastPart(path)}
                    <MenuShortcut>{sizeOf(bytes)}</MenuShortcut>
                  </MenuRadioItem>
                ))}
            </div>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function Sheet({
  text,
  isMarkdown,
  before,
}: {
  text: string
  isMarkdown: boolean
  before: ReactNode
}) {
  const sheet = useRef<HTMLDivElement>(null)
  const hits = useRef<readonly Range[]>([])
  const [isWhole, setWhole] = useState(false)
  const [words, setWords] = useState("")
  const [at, setAt] = useState(0)
  const [count, setCount] = useState(0)
  const lines = useMemo(() => text.split("\n"), [text])
  const headings = useMemo(() => (isMarkdown ? headingsOf(text) : []), [text, isMarkdown])
  const isLong = lines.length > longLines
  const wanted = words.trim()
  const isFolded = isLong && !isWhole && wanted === ""
  const shown = isFolded ? lines.slice(0, longLines).join("\n") : text

  useEffect(() => {
    const root = sheet.current
    if (!root || wanted === "") {
      setCount(0)
      return
    }
    const find = () => {
      hits.current = rangesOf(root, wanted)
      setCount(hits.current.length)
      highlight("defs-find", hits.current)
    }
    find()
    const changes = new MutationObserver(find)
    changes.observe(root, { childList: true, subtree: true })
    return () => {
      changes.disconnect()
      hits.current = []
      highlight("defs-find", [])
      highlight("defs-find-now", [])
    }
  }, [wanted, shown])

  const current = count === 0 ? 0 : Math.min(at, count - 1)
  useEffect(() => {
    const hit = count > 0 ? hits.current[current] : undefined
    highlight("defs-find-now", hit ? [hit] : [])
    if (hit) bringTo(hit, 140)
  }, [current, count, wanted])

  const step = (by: number) => {
    if (count > 0) setAt((current + by + count) % count)
  }
  const wantedHeading = useRef<number>(undefined)
  const goToHeading = (which: number) => {
    const found = sheet.current?.querySelectorAll("h1, h2, h3, h4")[which]
    if (!found) return false
    bringTo(found, 64)
    return true
  }
  useEffect(() => {
    if (!isWhole || wantedHeading.current === undefined) return
    const root = sheet.current
    const arrive = () => {
      if (wantedHeading.current === undefined) return
      if (goToHeading(wantedHeading.current)) wantedHeading.current = undefined
    }
    arrive()
    if (!root || wantedHeading.current === undefined) return
    const changes = new MutationObserver(arrive)
    changes.observe(root, { childList: true, subtree: true })
    return () => changes.disconnect()
  }, [isWhole])

  return (
    <div className="defs-reader">
      {before || isLong || headings.length > 4 ? (
        <div className="defs-bar">
          {before}
          <Contents
            headings={headings}
            onChoose={(_, which) => {
              if (goToHeading(which) && !isFolded) return
              wantedHeading.current = which
              setWhole(true)
            }}
          />
          {isLong ? (
            <label className="defs-find">
              <DesktopIcon name="search" size={14} />
              <input
                type="search"
                aria-label="Find in this text"
                placeholder="Find"
                value={words}
                onChange={(event) => {
                  setWords(event.target.value)
                  setAt(0)
                }}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault()
                    step(event.shiftKey ? -1 : 1)
                  } else if (event.key === "Escape" && words) {
                    event.stopPropagation()
                    setWords("")
                  }
                }}
              />
              {wanted ? (
                <>
                  <span role="status">
                    {count > 0 ? `${current + 1} of ${count}` : "None"}
                  </span>
                  <button
                    type="button"
                    aria-label="Next"
                    disabled={count === 0}
                    onClick={() => step(1)}
                  >
                    <DesktopIcon name="chevronDown" size={14} />
                  </button>
                </>
              ) : null}
            </label>
          ) : null}
        </div>
      ) : null}
      <div className="defs-sheet" data-folded={isFolded || undefined}>
        <div ref={sheet} className="defs-prose">
          {isMarkdown ? (
            <AgentMarkdown>{shown}</AgentMarkdown>
          ) : (
            <pre className="defs-code" tabIndex={0}>
              {shown}
            </pre>
          )}
        </div>
        {isFolded ? (
          <div className="defs-unfold">
            <Button variant="secondary" size="sm" onClick={() => setWhole(true)}>
              Show all {lines.length.toLocaleString("en")} lines
            </Button>
          </div>
        ) : null}
      </div>
    </div>
  )
}

export function Reader({
  item,
  seen,
  version,
  onSeen,
  onOpen,
  onSkills,
  onVersions,
}: {
  item: Saved
  seen: number
  version: VersionText | undefined
  onSeen: (version: number | undefined) => void
  onOpen: (ref: Ref) => void
  onSkills: () => void
  onVersions: () => void
}) {
  const { gateway } = useSaved()
  const now = useClock()
  const main = mainFile(item.kind)
  const [chosen, setChosen] = useState(main)
  const file = version?.about.files.some(({ path }) => path === chosen) ? chosen : main
  const [other] = useTeamRead(
    useCallback(
      () => (file === main ? Promise.resolve("") : gateway.text(item, seen, file)),
      [gateway, item, seen, file, main],
    ),
    `${refKey(item)}:${seen}:${file}`,
  )
  const text =
    file === main
      ? version && asTyped(version.body).trim()
      : other.kind === "read"
        ? other.value
        : undefined
  const about = version?.about
  const newest = Array.from(
    { length: Math.min(item.latest, versionsInMenu) },
    (_, at) => item.latest - at,
  )
  return (
    <div className="defs-text" aria-busy={text === undefined || undefined}>
      {text === undefined ? (
        file !== main && other.kind === "failed" ? (
          <ReadFailure text="The file could not be read." retry={other.retry} />
        ) : (
          <div className="defs-reader" />
        )
      ) : (
        <Sheet
          key={`${seen}:${file}`}
          text={text}
          isMarkdown={/\.(md|markdown)$/i.test(file)}
          before={
            about && about.files.length > 1 ? (
              <FileMenu about={about} file={file} onFile={setChosen} />
            ) : null
          }
        />
      )}
      <aside className="defs-side">
        <div>
          <h3>Version</h3>
          <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <button type="button" className="defs-choose">
                Version {seen}
                {seen === item.inUse ? <i>in use</i> : null}
                <DesktopIcon name="chevronDown" size={12} />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="defs-long-menu">
              <MenuRadioGroup
                value={String(seen)}
                onValueChange={(next) => onSeen(Number(next))}
              >
                {newest.map((each) => (
                  <MenuRadioItem key={each} value={String(each)}>
                    Version {each}
                    {each === item.inUse ? <MenuShortcut>In use</MenuShortcut> : null}
                  </MenuRadioItem>
                ))}
              </MenuRadioGroup>
              {item.latest > versionsInMenu ? (
                <MenuItem onSelect={onVersions}>All {item.latest} versions</MenuItem>
              ) : null}
            </DropdownMenuContent>
          </DropdownMenu>
          {about ? (
            <p>
              {[about.version.note, ago(about.version.savedAtMs, now())]
                .filter(Boolean)
                .join(" · ")}
            </p>
          ) : null}
        </div>
        {item.kind === "agent" && about ? (
          <>
            <RunsOnChoice item={item} seen={seen} runs={about.runs} />
            <SkillsShort
              skills={about.runs?.skills ?? []}
              onOpen={onOpen}
              onAdd={seen === item.inUse && !item.archived ? onSkills : undefined}
            />
          </>
        ) : null}
        {item.kind === "skill" && !item.archived ? (
          <AgentsWithSkill skill={item} onOpen={onOpen} />
        ) : null}
      </aside>
    </div>
  )
}
