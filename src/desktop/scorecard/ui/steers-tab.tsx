import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { useNow } from "../../../clock"
import { ChoiceMenu, type ChoiceOption } from "../../ui/choice-menu"
import type { ScorecardSource } from "../application/ports"
import type {
  ScorecardAgent,
  Steer,
  SteerAsk,
  SteerDays,
  SteerKind,
  SteerList,
  SteerPlace,
} from "../model/scorecard"
import { chatSteers } from "../model/scorecard"
import { placeNames, steerNames } from "../model/words"
import { PartedList } from "./parted-list"
import { ReadPage } from "./read-page"
import { SendSteers } from "./send-steers"
import { SteerRow } from "./steer-row"
import { useLatest } from "./use-latest"
import { useParts } from "./use-parts"

const kinds: readonly ChoiceOption<SteerKind | "any">[] = [
  { id: "any", label: "Any kind" },
  ...(Object.keys(steerNames) as SteerKind[]).map((id) => ({
    id,
    label: steerNames[id],
  })),
]
const days: readonly ChoiceOption<`${SteerDays}`>[] = [
  { id: "7", label: "Last 7 days" },
  { id: "30", label: "Last 30 days" },
]

export interface SteersProps {
  readonly source: ScorecardSource
  readonly sessionId: string
  readonly agents: readonly ScorecardAgent[]
  readonly steersCommand?: (steerIds: readonly string[]) => string
  readonly onOpenChat: (sessionId: string) => void
}

export function SteersTab({
  projectName,
  ...props
}: SteersProps & { projectName: string }) {
  const { source, sessionId } = props
  const [ask, setAsk] = useState<SteerAsk>(chatSteers)
  const read = useLatest(
    JSON.stringify(ask),
    useCallback(() => source.steers(sessionId, ask), [source, sessionId, ask]),
  )
  const names = placeNames(projectName)
  const filters = (
    <>
      <ChoiceMenu
        label="Steers from"
        align="start"
        value={ask.place}
        options={(Object.keys(names) as SteerPlace[]).map((id) => ({
          id,
          label: names[id],
        }))}
        onChange={(place) => setAsk(place === "chat" ? chatSteers : { ...ask, place })}
      />
      {ask.place === "chat" ? null : (
        <>
          <ChoiceMenu
            label="Kind"
            align="start"
            value={ask.kind}
            options={kinds}
            onChange={(kind) => setAsk({ ...ask, kind })}
          />
          <ChoiceMenu
            label="From"
            align="start"
            value={ask.days === 7 ? "7" : "30"}
            options={days}
            onChange={(next) => setAsk({ ...ask, days: next === "7" ? 7 : 30 })}
          />
          <Button
            type="button"
            variant={ask.isUnsentOnly ? "secondary" : "ghost"}
            size="sm"
            aria-pressed={ask.isUnsentOnly}
            onClick={() => setAsk({ ...ask, isUnsentOnly: !ask.isUnsentOnly })}
          >
            Not sent yet
          </Button>
        </>
      )}
    </>
  )
  if (read.value === undefined)
    return (
      <div className="scorecard-page">
        <div className="scorecard-filters">{filters}</div>
        <ReadPage read={read}>{() => null}</ReadPage>
      </div>
    )
  return (
    <Steers
      {...props}
      ask={ask}
      list={read.value}
      isWaiting={read.isWaiting}
      stale={read.refused === null ? null : <ReadPage read={read}>{() => null}</ReadPage>}
      filters={filters}
    />
  )
}

function Steers({
  source,
  sessionId,
  agents,
  steersCommand,
  onOpenChat,
  ask,
  list,
  isWaiting,
  stale,
  filters,
}: SteersProps & {
  ask: SteerAsk
  list: SteerList
  isWaiting: boolean
  stale: React.ReactNode
  filters: React.ReactNode
}) {
  const now = useNow(60_000)
  const parts = useParts<Steer>(
    list.steers,
    useCallback(
      async (cursor) => {
        const answer = await source.steers(sessionId, ask, cursor)
        return answer.ok ? { ok: true, value: answer.value.steers } : answer
      },
      [source, sessionId, ask],
    ),
  )
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set())
  const [open, setOpen] = useState<string>()
  const { items } = parts
  const listed = new Set(items.map(({ id }) => id))
  if ([...picked].some((id) => !listed.has(id)))
    setPicked(new Set([...picked].filter((id) => listed.has(id))))
  const chosen = items.filter(({ id }) => picked.has(id))
  const isAll = items.length > 0 && chosen.length === items.length
  return (
    <>
      <div className="scorecard-page">
        <div className="scorecard-filters">
          {items.length > 0 ? (
            <Checkbox
              className="scorecard-check"
              aria-label="Select all"
              checked={isAll}
              indeterminate={chosen.length > 0 && !isAll}
              onChange={() => setPicked(isAll ? new Set() : listed)}
            />
          ) : null}
          {filters}
        </div>
        {stale}
        {items.length === 0 ? (
          <p className="scorecard-note" role="status">
            {ask.isUnsentOnly
              ? "Nothing new. An agent already has these."
              : "No steers here."}
          </p>
        ) : (
          <div aria-busy={isWaiting || undefined}>
            <PartedList
              parts={parts}
              label="Steers"
              className="scorecard-list"
              render={(steer) => (
                <SteerRow
                  key={steer.id}
                  steer={steer}
                  now={now}
                  isPicked={picked.has(steer.id)}
                  isOpen={open === steer.id}
                  onPick={(isPicked) => {
                    const next = new Set(picked)
                    if (isPicked) next.add(steer.id)
                    else next.delete(steer.id)
                    setPicked(next)
                  }}
                  onOpen={(isOpen) => setOpen(isOpen ? steer.id : undefined)}
                />
              )}
            />
          </div>
        )}
      </div>
      {chosen.length > 0 ? (
        <SendSteers
          steerIds={chosen.map(({ id }) => id)}
          place={ask.place}
          sentBefore={list.sentBefore}
          isWaiting={isWaiting}
          agents={agents}
          steersCommand={steersCommand}
          onSend={(send) => source.send(sessionId, send)}
          onOpenChat={onOpenChat}
        />
      ) : null}
    </>
  )
}
