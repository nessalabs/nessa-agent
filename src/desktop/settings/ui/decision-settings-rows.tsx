import { Input } from "@nessa-ui/react/input"
import { useId, useState } from "react"
import type { EasyChoiceSettings } from "../adapters/decision-settings-gateway"
import { easyChoiceOptions } from "../../workspace/model/decision-insights"
import { composing } from "../../../dom/composing"
import { setting } from "../model/settings-catalogue"
import { useRefreshDecisions } from "../../workspace/ui/chrome/decisions-source"
import {
  useDecisionValues,
  type EnvironmentField,
  type EnvironmentValuesHere,
} from "./environment-context"
import { EnvironmentUnread, readingStatus } from "./environment-notes"
import { Choice, Group, ItemRow } from "./settings-controls"
import { split, type WaitUnit } from "../model/decision-wait"
import { parse, unitOptions } from "../model/decision-wait-choice"

export function DecisionSettingsRows() {
  const refreshDecisions = useRefreshDecisions()
  const values = useDecisionValues()
  const picked = values?.field("easyChoices")
  const reading = picked?.reading
  const waits =
    reading?.kind === "different" || (reading?.kind === "same" && reading.value !== "you")
  const row = setting("auto-pick")
  return (
    <Group title="Decisions">
      <ItemRow
        label={row.label}
        detail={
          picked
            ? (readingStatus(picked) ??
              [row.detail, picked.note].filter(Boolean).join(" "))
            : row.detail
        }
        setting="auto-pick"
        unavailable={!picked || readingStatus(picked) !== undefined}
        data-auto-pick={reading?.kind === "same" ? reading.value : undefined}
        control={
          <Choice
            label={row.label}
            value={reading?.kind === "same" ? reading.value : undefined}
            options={easyChoiceOptions}
            placeholder={reading?.kind === "different" ? "Mixed" : "–"}
            data-auto-pick-choice=""
            onChange={(easyChoices) =>
              void values?.change({ easyChoices }, refreshDecisions)
            }
          />
        }
      />
      <WaitRow key={values?.target ?? "all"} values={values} waits={waits} />
      <EnvironmentUnread values={values} />
    </Group>
  )
}

interface Draft {
  readonly amount?: string
  readonly unit?: WaitUnit
}

function shownWait(
  field: EnvironmentField<number> | undefined,
  draft: Draft,
): { amount: string; unit: WaitUnit } {
  const kept =
    field?.reading.kind === "same" ? split(field.reading.value) : { amount: "" }
  return {
    amount: draft.amount ?? String(kept.amount),
    unit: draft.unit ?? ("unit" in kept ? kept.unit : "minutes"),
  }
}

function WaitRow({
  values,
  waits,
}: {
  values: EnvironmentValuesHere<EasyChoiceSettings> | undefined
  waits: boolean
}) {
  const refreshDecisions = useRefreshDecisions()
  const field = values?.field("easyAfterSeconds")
  const [draft, setDraft] = useState<Draft>({})
  const [problem, setProblem] = useState("")
  const problemId = useId()
  const { amount, unit } = shownWait(field, draft)
  const row = setting("auto-pick-after")
  const unavailable = !field || readingStatus(field) !== undefined || !waits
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
    void values?.change({ easyAfterSeconds: parsed.seconds }, refreshDecisions)
  }
  return (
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
              if (event.key !== "Enter" || composing(event)) return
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
    >
      {problem ? (
        <p
          id={problemId}
          role="alert"
          className="settings-boat-note settings-decisions-problem"
        >
          {problem}
        </p>
      ) : null}
    </ItemRow>
  )
}
