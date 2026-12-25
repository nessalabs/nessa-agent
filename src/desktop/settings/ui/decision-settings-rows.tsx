import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { useContext, useEffect, useId, useRef, useState } from "react"
import type { EasyChoiceSettings } from "../adapters/decision-settings-gateway"
import { easyChoiceOptions } from "../../workspace/model/decision-insights"
import { composing } from "../../ui/composing"
import { setting } from "../model/settings-catalogue"
import { useRefreshDecisions } from "../../workspace/ui/chrome/decisions-source"
import { Choice, Group, ItemRow } from "./settings-controls"
import { DecisionSettingsContext } from "./settings-wiring"
import { parse, split, unitOptions, type Unit } from "../model/decision-wait"

type Phase =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | {
      readonly kind: "ready"
      readonly settings: EasyChoiceSettings
      readonly saving: boolean
    }

export function DecisionSettingsRows() {
  const gateway = useContext(DecisionSettingsContext)
  const [phase, setPhase] = useState<Phase>({ kind: "reading" })
  const [amount, setAmount] = useState("")
  const [unit, setUnit] = useState<Unit>("minutes")
  const [problem, setProblem] = useState("")
  const [failed, setFailed] = useState(false)
  const [retry, setRetry] = useState(0)
  const problemId = useId()
  // Every countdown on screen follows these settings: read them again once saved.
  const refreshDecisions = useRefreshDecisions()
  // Only the newest read or save may show what it got.
  const revision = useRef(0)
  const mounted = useRef(true)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const show = (settings: EasyChoiceSettings) => {
    const wait = split(settings.easyAfterSeconds)
    setAmount(String(wait.amount))
    setUnit(wait.unit)
    setProblem("")
    setPhase({ kind: "ready", settings, saving: false })
  }
  useEffect(() => {
    if (!gateway) return
    const current = ++revision.current
    setPhase({ kind: "reading" })
    gateway.read().then(
      (settings) => {
        if (current === revision.current) show(settings)
      },
      () => {
        if (current === revision.current) setPhase({ kind: "unread" })
      },
    )
    return () => {
      revision.current += 1
    }
  }, [gateway, retry])
  const save = (next: EasyChoiceSettings) => {
    if (!gateway || phase.kind !== "ready" || phase.saving) return
    const previous = phase.settings
    if (
      next.easyChoices === previous.easyChoices &&
      next.easyAfterSeconds === previous.easyAfterSeconds
    )
      return
    const current = ++revision.current
    setFailed(false)
    setPhase({ kind: "ready", settings: next, saving: true })
    gateway.set(next).then(
      (kept) => {
        refreshDecisions()
        if (current === revision.current) show(kept)
      },
      () => {
        refreshDecisions()
        if (current !== revision.current) return
        // A lost answer may still have been kept: read what is in effect.
        setFailed(true)
        setRetry((value) => value + 1)
      },
    )
  }
  const commit = (text: string, inUnit: Unit) => {
    if (phase.kind !== "ready") return
    const parsed = parse(text, inUnit)
    if ("problem" in parsed) {
      setProblem(parsed.problem)
      return
    }
    setProblem("")
    save({ ...phase.settings, easyAfterSeconds: parsed.seconds })
  }
  const ready = !!gateway && phase.kind === "ready"
  const settings = phase.kind === "ready" ? phase.settings : undefined
  const busy = phase.kind === "ready" && phase.saving
  const waits = settings !== undefined && settings.easyChoices !== "you"
  const status = gateway && phase.kind === "reading" ? "Loading…" : undefined
  const choices = setting("auto-pick")
  const after = setting("auto-pick-after")
  return (
    <Group title="Decisions">
      <ItemRow
        label={choices.label}
        detail={status ?? choices.detail}
        setting="auto-pick"
        unavailable={!ready}
        data-auto-pick={settings?.easyChoices}
        control={
          <Choice
            label={choices.label}
            value={settings?.easyChoices}
            options={easyChoiceOptions}
            placeholder="–"
            disabled={busy}
            data-auto-pick-choice=""
            onChange={(easyChoices) => settings && save({ ...settings, easyChoices })}
          />
        }
      />
      <ItemRow
        label={after.label}
        setting="auto-pick-after"
        unavailable={!ready || !waits}
        describedBy={problem ? problemId : undefined}
        data-auto-pick-after={settings ? String(settings.easyAfterSeconds) : undefined}
        control={
          // Keyed: the row maps a wrapper's children to name its controls.
          <span className="settings-decisions-wait">
            <Input
              key="amount"
              className="settings-decisions-amount"
              type="text"
              inputMode="numeric"
              aria-label={`${after.label}, in ${unit}`}
              aria-invalid={problem ? true : undefined}
              aria-describedby={problem ? problemId : undefined}
              data-auto-pick-amount=""
              disabled={!ready || !waits}
              readOnly={busy}
              value={amount}
              onChange={(event) => {
                setAmount(event.target.value)
                if (problem) setProblem("")
              }}
              onKeyDown={(event) => {
                if (event.key !== "Enter" || composing(event)) return
                event.preventDefault()
                commit(amount, unit)
              }}
              onBlur={() => {
                if (mounted.current) commit(amount, unit)
              }}
            />
            <Choice
              key="unit"
              label={`${after.label}, unit`}
              value={unit}
              options={unitOptions}
              disabled={busy}
              data-auto-pick-unit=""
              onChange={(next) => {
                setUnit(next)
                commit(amount, next)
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
      {(phase.kind === "unread" || failed) && gateway && (
        <p role="alert" className="settings-boat-note">
          {failed ? "Couldn’t confirm the change." : "Couldn’t read this."}{" "}
          {phase.kind === "unread" && (
            <Button
              className="settings-button"
              type="button"
              onClick={() => setRetry((value) => value + 1)}
            >
              Reload
            </Button>
          )}
        </p>
      )}
    </Group>
  )
}
