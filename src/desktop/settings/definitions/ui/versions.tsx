import { useCallback, useState } from "react"
import type { DefinitionVersion } from "@nessa/client/internal"
import type { DefinitionKind } from "../model/definition"
import type { DefinitionNumbers } from "../model/compare"
import { Button } from "@nessa-ui/react/button"
import { useClock } from "../../../../clock"
import { ago } from "../../../model/when"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useTeamRead } from "../../../teams/ui/use-team-read"
import type { DefinitionsGateway } from "../application/ports"
import {
  changedFiles,
  changedLines,
  duration,
  enoughTurns,
  failsComparedWith,
  percent,
  share,
  thousands,
  type ChangedLine,
} from "../model/compare"
import { mainFile, refKey, type Saved } from "../model/definition"
import { useSaved } from "./definitions-context"
import { Lines } from "./lines"

const tokensOf = (numbers: DefinitionNumbers) =>
  numbers.turnsWithTokens === 0
    ? ""
    : thousands((numbers.inputTokens + numbers.outputTokens) / numbers.turnsWithTokens)

function Bar({ numbers }: { numbers: DefinitionNumbers }) {
  const part = (count: number) => ({ width: `${share(count, numbers.turns) * 100}%` })
  return (
    <span className="defs-share" aria-hidden="true">
      <b style={part(numbers.finished)} />
      {numbers.stopped > 0 ? <i style={part(numbers.stopped)} /> : null}
      {numbers.failed > 0 ? <u style={part(numbers.failed)} /> : null}
    </span>
  )
}

interface Difference {
  readonly lines: readonly ChangedLine[]
  readonly files: readonly string[]
}

async function difference(
  gateway: DefinitionsGateway,
  item: Saved,
  version: number,
): Promise<Difference> {
  if (version === 1) return { lines: [], files: [] }
  const main = mainFile(item.kind)
  const [before, after, old, next] = await Promise.all([
    gateway.get(item, version - 1),
    gateway.get(item, version),
    gateway.text(item, version - 1, main),
    gateway.text(item, version, main),
  ])
  return {
    lines: changedLines(old, next),
    files: changedFiles(before.files, after.files).filter((path) => path !== main),
  }
}

function Opened({
  item,
  version,
  numbers,
  onUse,
  onRead,
}: {
  item: Saved
  version: number
  numbers: DefinitionNumbers | undefined
  onUse: (version: number) => void
  onRead: (version: number) => void
}) {
  const { gateway, busy } = useSaved()
  const [shown] = useTeamRead(
    useCallback(() => difference(gateway, item, version), [gateway, item, version]),
    `${refKey(item)}:${version}`,
  )
  return (
    <div className="defs-more-of">
      {shown.kind === "failed" ? (
        <ReadFailure flush text="What changed could not be read." retry={shown.retry} />
      ) : null}
      {shown.kind === "read" ? (
        <>
          <Lines lines={shown.value.lines} />
          {shown.value.files.length > 0 ? (
            <p className="defs-quiet">Also changed: {shown.value.files.join(", ")}</p>
          ) : null}
        </>
      ) : null}
      {numbers ? (
        <p className="defs-quiet">
          {numbers.stopped} stopped · {numbers.toolFailures} of {numbers.toolCalls} tool
          calls failed
          {numbers.turns < enoughTurns ? " · too few turns to judge by" : ""}
        </p>
      ) : null}
      <div className="defs-buttons">
        {version !== item.inUse && !item.archived ? (
          <Button
            variant="secondary"
            size="28"
            disabled={busy}
            onClick={() => onUse(version)}
          >
            Use version {version}
          </Button>
        ) : null}
        <Button variant="ghost" size="28" onClick={() => onRead(version)}>
          Open its text
        </Button>
      </div>
    </div>
  )
}

function Row({
  kind,
  version,
  numbers,
  isInUse,
  isOpen,
  onToggle,
}: {
  kind: DefinitionKind
  version: DefinitionVersion
  numbers: DefinitionNumbers | undefined
  isInUse: boolean
  isOpen: boolean
  onToggle: () => void
}) {
  const now = useClock()
  return (
    <button type="button" className="defs-tr" aria-expanded={isOpen} onClick={onToggle}>
      <span className="defs-v">
        <b>{version.version}</b>
        <span>
          <span className="defs-note">
            <span>{version.note || "No note"}</span>
            {isInUse ? <em>In use</em> : null}
          </span>
          <i>{ago(version.savedAtMs, now())}</i>
        </span>
      </span>
      <span className="defs-turns">
        {numbers ? (
          <>
            <span>
              {numbers.turns}
              <span className="sr-only"> turns</span>
            </span>
            <Bar numbers={numbers} />
          </>
        ) : (
          <i>None yet</i>
        )}
      </span>
      <span className="defs-n">
        {numbers ? <span className="sr-only">Failed </span> : null}
        {numbers
          ? numbers.turns < enoughTurns
            ? `${numbers.failed} of ${numbers.turns}`
            : percent(share(numbers.failed, numbers.turns))
          : ""}
      </span>
      {kind === "skill" ? (
        <span className="defs-n defs-opt">
          {numbers ? <span className="sr-only">Loaded </span> : null}
          {numbers ? percent(share(numbers.turnsLoaded, numbers.turns)) : ""}
        </span>
      ) : null}
      <span className="defs-n defs-opt">
        {numbers ? <span className="sr-only">Time </span> : null}
        {numbers ? duration(numbers.durationMs / numbers.turns) : ""}
      </span>
      <span className="defs-n defs-opt">
        {numbers ? <span className="sr-only">Tokens </span> : null}
        {numbers ? tokensOf(numbers) : ""}
      </span>
    </button>
  )
}

function Summary({
  item,
  numbers,
}: {
  item: Saved
  numbers: readonly DefinitionNumbers[]
}) {
  const now = numbers.find(({ version }) => version === item.inUse)
  const before = numbers.find(({ version }) => version < item.inUse)
  const verdict = failsComparedWith(now, before)
  if (!now || !before || verdict === "too_few") return null
  const words = {
    better: "fails less often than",
    worse: "fails more often than",
    same: "does about as well as",
  }[verdict]
  const takes = duration(now.durationMs / now.turns)
  const took = duration(before.durationMs / before.turns)
  return (
    <p className="defs-says">
      <b>
        Version {now.version} {words} version {before.version}.
      </b>
      <span>
        {percent(share(now.failed, now.turns))} of turns failed, before{" "}
        {percent(share(before.failed, before.turns))}.
        {takes === took ? "" : ` A turn takes ${takes}, before ${took}.`}
      </span>
    </p>
  )
}

export function Versions({
  item,
  onUse,
  onRead,
}: {
  item: Saved
  onUse: (version: number) => void
  onRead: (version: number) => void
}) {
  const { gateway } = useSaved()
  const [open, setOpen] = useState<number>()
  const [older, setOlder] = useState<readonly DefinitionVersion[]>([])
  const [isMore, setMore] = useState<boolean>()
  const [isReading, setReading] = useState(false)
  const [hasFailed, setFailed] = useState(false)
  const [shown] = useTeamRead(
    useCallback(async () => {
      const [first, numbers] = await Promise.all([
        gateway.versions(item),
        gateway.numbers(item),
      ])
      return { first, numbers }
    }, [gateway, item]),
    `${refKey(item)}:${item.latest}`,
  )
  if (shown.kind === "failed")
    return <ReadFailure text="Versions could not be read." retry={shown.retry} />
  if (shown.kind === "reading") return <div aria-busy className="defs-versions" />
  const { first, numbers } = shown.value
  const newest = new Set(first.items.map(({ version }) => version))
  const rows = [...first.items, ...older.filter(({ version }) => !newest.has(version))]
  const more = isMore ?? first.more
  const readOlder = async () => {
    setReading(true)
    setFailed(false)
    try {
      const page = await gateway.versions(item, rows[rows.length - 1]?.version)
      setOlder([...rows, ...page.items])
      setMore(page.more)
    } catch {
      setFailed(true)
    }
    setReading(false)
  }
  const isSkill = item.kind === "skill"
  return (
    <div className="defs-versions">
      <Summary item={item} numbers={numbers} />
      <div className="defs-table" data-skill={isSkill || undefined}>
        <div className="defs-tr defs-th" aria-hidden="true">
          <span>Version</span>
          <span>Turns</span>
          <span className="defs-n">Failed</span>
          {isSkill ? <span className="defs-n defs-opt">Loaded</span> : null}
          <span className="defs-n defs-opt">Time</span>
          <span className="defs-n defs-opt">Tokens</span>
        </div>
        {rows.map((version) => {
          const own = numbers.find((each) => each.version === version.version)
          const isOpen = open === version.version
          return (
            <div
              key={version.version}
              className="defs-group"
              data-open={isOpen || undefined}
              data-version={version.version}
            >
              <Row
                kind={item.kind}
                version={version}
                numbers={own}
                isInUse={version.version === item.inUse}
                isOpen={isOpen}
                onToggle={() => setOpen(isOpen ? undefined : version.version)}
              />
              {isOpen ? (
                <Opened
                  item={item}
                  version={version.version}
                  numbers={own}
                  onUse={onUse}
                  onRead={onRead}
                />
              ) : null}
            </div>
          )
        })}
      </div>
      {hasFailed ? (
        <ReadFailure
          text="Older versions could not be read."
          retry={() => void readOlder()}
        />
      ) : more ? (
        <Button
          variant="ghost"
          size="28"
          className="defs-all"
          disabled={isReading}
          onClick={() => void readOlder()}
        >
          Show older
        </Button>
      ) : null}
      {numbers.length > 0 ? (
        <p className="defs-keys">
          <span>
            <b />
            Finished
          </span>
          <span>
            <i />
            Stopped
          </span>
          <span>
            <u />
            Failed
          </span>
        </p>
      ) : null}
    </div>
  )
}
