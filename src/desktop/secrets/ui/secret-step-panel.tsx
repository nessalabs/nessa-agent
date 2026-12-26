import { useEffect, useId, useRef } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { composerFieldSelector } from "../../model/composer-field"
import type { SecretStep, StepEvent } from "../model/secret-step"
import { maskedKey, problemWords, stepTitle } from "../model/secret-words"
import "./secret-step.css"

export function SecretStepPanel({
  step,
  tell,
}: {
  step: Exclude<SecretStep, { at: "closed" | "picking" }>
  tell: (event: StepEvent) => void
}) {
  const { goal, rows, problem } = step
  const fresh = goal === "insert"
  const form = useRef<HTMLFormElement>(null)
  const ids = useId()
  const busy = step.at !== "asking"
  const focused = problem?.row ?? 0
  useEffect(() => {
    if (busy) return
    const field = form.current?.querySelector<HTMLInputElement>(
      fresh && (!problem || problem.why === "key_missing")
        ? "[data-secret-key]"
        : `[data-secret-row="${focused}"]`,
    )
    field?.focus()
    field?.select()
  }, [busy, focused, fresh, problem, rows.length])
  useEffect(() => {
    const dock = form.current?.parentElement
    return () =>
      queueMicrotask(() =>
        dock?.querySelector<HTMLElement>(composerFieldSelector)?.focus(),
      )
  }, [])

  return (
    <form
      ref={form}
      className="secret-step"
      aria-label={fresh ? "New key" : "API keys in this message"}
      aria-busy={busy}
      data-secret-step={step.at}
      onSubmit={(event) => {
        event.preventDefault()
        tell({ type: "keep", keepIn: "vault" })
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.nativeEvent.isComposing) return
        event.preventDefault()
        event.stopPropagation()
        tell({ type: "back" })
      }}
    >
      <div className="secret-step-head">
        <p className="secret-step-title">{fresh ? "New key" : stepTitle(rows)}</p>
        <p className="secret-step-note">Your agent gets the name, not the key.</p>
      </div>
      {rows.map(({ value, name, service }, row) => {
        const wrong = problem?.row === row ? problem.why : undefined
        const said = `${ids}-${row}`
        return (
          <div key={fresh ? row : value} className="secret-step-row">
            {fresh ? (
              <Input
                className="secret-step-paste"
                type="password"
                aria-label="Key"
                placeholder="Paste the key"
                autoComplete="off"
                spellCheck={false}
                data-secret-key=""
                disabled={busy}
                value={value}
                onChange={(event) =>
                  tell({ type: "pasted", row, value: event.target.value })
                }
              />
            ) : null}
            <Input
              className="secret-step-name"
              placeholder="NAME"
              aria-label={service ? `Name for the ${service} key` : "Name for the key"}
              aria-invalid={wrong ? true : undefined}
              aria-describedby={wrong ? said : undefined}
              autoComplete="off"
              autoCapitalize="characters"
              spellCheck={false}
              data-secret-row={row}
              disabled={busy}
              value={name}
              onChange={(event) => tell({ type: "named", row, name: event.target.value })}
            />
            {fresh ? null : (
              <>
                <span className="secret-step-key">{maskedKey(value)}</span>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  onClick={() => tell({ type: "not-a-key", row })}
                >
                  Not a key
                </Button>
              </>
            )}
            {wrong ? (
              <p id={said} role="alert" className="secret-step-problem">
                {problemWords(wrong)}
              </p>
            ) : null}
          </div>
        )
      })}
      <div className="secret-step-foot">
        <Button
          type="button"
          variant="tinted"
          size="30"
          disabled={busy}
          onClick={() => tell({ type: "keep", keepIn: "memory" })}
        >
          Use in this chat
        </Button>
        <Button type="submit" size="30" disabled={busy}>
          Save to vault
        </Button>
      </div>
    </form>
  )
}
