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
    const typing =
      document.activeElement instanceof HTMLInputElement &&
      form.current?.contains(document.activeElement)
    if (typing && !problem) return
    const field = form.current?.querySelector<HTMLInputElement>(
      fresh && (!problem || problem.why === "key_missing")
        ? "[data-secret-key]"
        : `[data-secret-row="${focused}"]`,
    )
    field?.focus()
    field?.select()
  }, [busy, focused, fresh, problem, rows.length])
  useEffect(() => {
    const shown = form.current
    const dock = shown?.parentElement
    return () =>
      queueMicrotask(() => {
        if (shown?.isConnected) return
        dock?.querySelector<HTMLElement>(composerFieldSelector)?.focus()
      })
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
        event.stopPropagation()
        if (event.key === "Enter" && event.repeat) event.preventDefault()
        if (event.key !== "Escape" || event.nativeEvent.isComposing) return
        event.preventDefault()
        tell({ type: "back" })
      }}
    >
      <div className="secret-step-head">
        <p className="secret-step-title">{fresh ? "New key" : stepTitle(rows)}</p>
        <p className="secret-step-note">Your agent gets the name, not the key.</p>
      </div>
      {rows.map(({ value, name, service }, row) => {
        const wrong = problem?.row === row ? problem.why : undefined
        const keyless = wrong === "key_missing"
        const said = `${ids}-${row}`
        const words = wrong ? (
          <p id={said} role="alert" className="secret-step-problem">
            {problemWords(wrong)}
          </p>
        ) : null
        return (
          <div
            key={fresh ? row : value}
            className="secret-step-row"
            data-fresh={fresh || undefined}
          >
            {fresh ? (
              <Input
                className="secret-step-paste"
                type="password"
                aria-label="Key"
                placeholder="Paste the key"
                autoComplete="off"
                spellCheck={false}
                data-secret-key=""
                aria-invalid={keyless || undefined}
                aria-describedby={keyless ? said : undefined}
                disabled={busy}
                value={value}
                onChange={(event) =>
                  tell({ type: "pasted", row, value: event.target.value })
                }
              />
            ) : null}
            {keyless ? words : null}
            <Input
              className="secret-step-name"
              placeholder="NAME"
              aria-label={service ? `Name for the ${service} key` : "Name for the key"}
              aria-invalid={(wrong && !keyless) || undefined}
              aria-describedby={wrong && !keyless ? said : undefined}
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
                  size="30"
                  className="secret-step-quiet"
                  disabled={busy}
                  onClick={() => tell({ type: "not-a-key", row })}
                >
                  Not a key
                </Button>
              </>
            )}
            {keyless ? null : words}
          </div>
        )
      })}
      <div className="secret-step-foot">
        {fresh ? (
          <Button
            type="button"
            variant="ghost"
            size="30"
            className="secret-step-quiet"
            disabled={busy}
            onClick={() => tell({ type: "back" })}
          >
            Cancel
          </Button>
        ) : null}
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
