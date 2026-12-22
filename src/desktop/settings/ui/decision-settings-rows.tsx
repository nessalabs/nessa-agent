import { Input } from "@nessa-ui/react/input"
import { useId, useState } from "react"
import type { DecisionSettings } from "@nessa/client"
import { setting } from "../model/settings-catalogue"
import { useRefreshDecisions } from "../../workspace/ui/chrome/decisions-source"
import {
  useDecisionValues,
  type EnvironmentField,
  type EnvironmentValuesHere,
} from "./environment-context"
import { EnvironmentUnread, readingStatus } from "./environment-notes"
import { Choice, Group, ItemRow, Toggle } from "./settings-controls"
import { parse, split, unitOptions, type Unit } from "../model/decision-wait"

export function DecisionSettingsRows() {
  const refreshDecisions = useRefreshDecisions()
  const values = useDecisionValues()
  const picked = values?.field("autoPick")
  const reading = picked?.reading
  const on =
    reading?.kind === "different" || (reading?.kind === "same" && reading.value === true)
  const row = setting("auto-pick")
  return (
    <Group title="Decisions">
      <ItemRow
        label={row.label}
        detail={
          picked
            ? (readingStatus(picked) ??
              [row.detail, picked.note].filter(Boolean).join(" "))
            : "Connect a gateway"
        }
        setting="auto-pick"
        unavailable={!picked || readingStatus(picked) !== undefined}
        data-auto-pick={reading?.kind === "same" ? String(reading.value) : undefined}
        control={
          <Toggle
            checked={
              reading?.kind === "different"
                ? "mixed"
                : reading?.kind === "same" && reading.value
            }
            menuLabel={row.label}
            onChange={(autoPick) => void values?.change({ autoPick }, refreshDecisions)}
          />
        }
      />
      <WaitRow key={values?.target ?? "all"} values={values} on={on} />
      <EnvironmentUnread values={values} />
    </Group>
  )
}

interface Draft {
  readonly amount?: string
  readonly unit?: Unit
}

function shownWait(
  field: EnvironmentField<number> | undefined,
  draft: Draft,
): { amount: string; unit: Unit } {
  const kept =
    field?.reading.kind === "same" ? split(field.reading.value) : { amount: "" }
  return {
    amount: draft.amount ?? String(kept.amount),
    unit: draft.unit ?? ("unit" in kept ? kept.unit : "minutes"),
  }
}

function WaitRow({
  values,
  on,
}: {
  values: EnvironmentValuesHere<DecisionSettings> | undefined
  on: boolean
}) {
  const refreshDecisions = useRefreshDecisions()
  const field = values?.field("autoPickAfterSeconds")
  const [draft, setDraft] = useState<Draft>({})
  const [problem, setProblem] = useState("")
  const problemId = useId()
  const { amount, unit } = shownWait(field, draft)
  const row = setting("auto-pick-after")
  const unavailable = !field || readingStatus(field) !== undefined || !on
  const commit = (next: Draft) => {
    const wait = shownWait(field, next)
    if (wait.amount === "" && field?.reading.kind === "different") {
      setProblem("")
      setDraft({ unit: next.unit })
      return
    }
    const parsed = parse(wait.amount, wait.unit)
    if ("problem" in parsed) {
      setProblem(parsed.problem)
      return
    }
    setProblem("")
    setDraft({})
    if (field?.reading.kind === "same" && field.reading.value === parsed.seconds) return
    void values?.change({ autoPickAfterSeconds: parsed.seconds }, refreshDecisions)
  }
  return (
    <>
      <ItemRow
        label={row.label}
        detail={field?.note}
        setting="auto-pick-after"
        unavailable={unavailable}
        describedBy={problem ? problemId : undefined}
        data-auto-pick-after={
          field?.reading.kind === "same" ? String(field.reading.value) : undefined
        }
        control={
          <span className="settings-decisions-wait">
            <Input
              key="amount"
              className="settings-decisions-amount"
              type="text"
              inputMode="numeric"
              aria-label={`${row.label}, in ${unit}`}
              aria-invalid={problem ? true : undefined}
              aria-describedby={problem ? problemId : undefined}
              data-auto-pick-amount=""
              disabled={unavailable}
              placeholder={field?.reading.kind === "different" ? "Mixed" : undefined}
              value={amount}
              onChange={(event) => {
                setDraft({ ...draft, amount: event.target.value })
                if (problem) setProblem("")
              }}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return
                event.preventDefault()
                commit(draft)
              }}
              onBlur={() => {
                if (draft.amount !== undefined) commit(draft)
              }}
            />
            <Choice
              key="unit"
              label={`${row.label}, unit`}
              value={unit}
              options={unitOptions}
              data-auto-pick-unit=""
              onChange={(next) => {
                const changed = { amount, unit: next }
                setDraft(changed)
                commit(changed)
              }}
            />
          </span>
        }
      />
      {problem && (
        <p id={problemId} role="alert" className="settings-boat-note">
          {problem}
        </p>
      )}
    </>
  )
}
