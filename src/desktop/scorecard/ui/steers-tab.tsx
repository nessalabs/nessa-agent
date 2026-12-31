import { useCallback, useEffect, useState } from "react"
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
  SteerPlace,
} from "../model/scorecard"
import { chatSteers, moreAtOnce, type Part } from "../model/scorecard"
import { standingPicks } from "../model/picks"
import { placeNames, steerNames } from "../model/words"
import { PartedList } from "./parted-list"
import { ReadPage } from "./read-page"
import { SendSteers } from "./send-steers"
import { SteerRow } from "./steer-row"
import { askedWith, useLatest } from "./use-latest"
import { useParts } from "./use-parts"
import type { SteerDraft } from "./use-steer-draft"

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
}

export function SteersTab({
  projectName,
  ask,
  onAsk,
  ...props
}: SteersProps & {
  projectName: string
  ask: SteerAsk
  onAsk: (ask: SteerAsk) => void
  draft: SteerDraft
}) {
  const { source, sessionId } = props
  const read = useLatest(
    JSON.stringify(ask),
    useCallback(
      async () => askedWith(ask, await source.steers(sessionId, ask, moreAtOnce)),
      [source, sessionId, ask],
    ),
  )
  const isGone = read.value === undefined && read.refused !== null
  const { cancel } = props.draft.sender
  useEffect(() => {
    if (isGone) cancel()
  }, [cancel, isGone])
  const isHeld = props.draft.sender.state === "sending"
  const names = placeNames(projectName)
  const filters = (
    <>
      <ChoiceMenu
        label="Steers from"
        align="start"
        value={ask.place}
        disabled={isHeld}
        options={(Object.keys(names) as SteerPlace[]).map((id) => ({
          id,
          label: names[id],
        }))}
        onChange={(place) =>
          onAsk(place === "chat" ? chatSteers : { ...ask, place, days: ask.days ?? 30 })
        }
      />
      {ask.place === "chat" ? null : (
        <>
          <ChoiceMenu
            label="Kind"
            align="start"
            value={ask.kind}
            disabled={isHeld}
            options={kinds}
            onChange={(kind) => onAsk({ ...ask, kind })}
          />
          <ChoiceMenu
            label="From"
            align="start"
            disabled={isHeld}
            value={ask.days === 7 ? "7" : "30"}
            options={days}
            onChange={(next) => onAsk({ ...ask, days: next === "7" ? 7 : 30 })}
          />
          <Button
            type="button"
            variant={ask.isUnsentOnly ? "secondary" : "ghost"}
            size="sm"
            className="scorecard-unsent"
            disabled={isHeld}
            aria-pressed={ask.isUnsentOnly}
            onClick={() => onAsk({ ...ask, isUnsentOnly: !ask.isUnsentOnly })}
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
      ask={read.value.ask}
      first={read.value.answer}
      onMoved={read.again}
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
  ask,
  first,
  onMoved,
  draft,
  isWaiting,
  stale,
  filters,
}: SteersProps & {
  ask: SteerAsk
  first: Part<Steer>
  onMoved: () => void
  draft: SteerDraft
  isWaiting: boolean
  stale: React.ReactNode
  filters: React.ReactNode
}) {
  const now = useNow(60_000)
  const parts = useParts<Steer>(
    first,
    useCallback(
      (after) => source.moreSteers(sessionId, ask, after),
      [source, sessionId, ask],
    ),
    onMoved,
  )
  const { picked, pickedFrom, onPick, sender } = draft
  const list = JSON.stringify(ask)
  const [open, setOpen] = useState<string>()
  const isSending = sender.state === "sending"
  const { items } = parts
  const shown = items.map(({ id }) => id)
  const isSame = pickedFrom === list
  const chosen = standingPicks(picked, shown, { isSame, isWhole: parts.left === 0 })
  const isSettled = picked.size === 0 || (isSame && chosen.length === picked.size)
  useEffect(() => {
    if (isSending) return
    if (!isSettled) onPick(new Set(chosen), list)
    if (chosen.length === 0) sender.cancel()
  }, [chosen, isSending, isSettled, list, onPick, sender])
  const isAll = items.length > 0 && shown.every((id) => picked.has(id))
  return (
    <>
      <div className="scorecard-page">
        <div className="scorecard-filters">
          {items.length > 0 ? (
            <Checkbox
              className="scorecard-check"
              aria-label="Select all"
              checked={isAll}
              disabled={isSending}
              indeterminate={chosen.length > 0 && !isAll}
              onChange={() => onPick(new Set(isAll ? [] : [...chosen, ...shown]), list)}
            />
          ) : null}
          {filters}
        </div>
        {stale}
        {items.length === 0 ? (
          <p className="scorecard-note" role="status">
            {ask.isUnsentOnly ? "Nothing here that you haven’t sent." : "No steers here."}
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
                  isHeld={isSending}
                  isOpen={open === steer.id}
                  onPick={(isPicked) => {
                    const next = new Set(picked)
                    if (isPicked) next.add(steer.id)
                    else next.delete(steer.id)
                    onPick(next, list)
                  }}
                  onOpen={(isOpen) => setOpen(isOpen ? steer.id : undefined)}
                />
              )}
            />
          </div>
        )}
      </div>
      {chosen.length > 0 || isSending ? (
        <SendSteers
          steerIds={chosen}
          place={ask.place}
          isWaiting={isWaiting}
          agents={agents}
          steersCommand={steersCommand}
          draft={draft}
        />
      ) : null}
    </>
  )
}
