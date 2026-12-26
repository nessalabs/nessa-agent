import { useEffect, useId, useRef, useState } from "react"
import { composerFieldSelector } from "../../model/composer-field"
import { savedSecretDetail } from "../model/named-secrets"
import type { Picking, StepEvent } from "../model/secret-step"
import { problemWords } from "../model/secret-words"
import "./secret-step.css"

interface Choice {
  readonly id: string
  readonly name?: string
  readonly label: string
  readonly detail?: string
  readonly event: StepEvent
}

function choicesOf({ saved = [], locked }: Picking): readonly Choice[] {
  return [
    ...saved.map((secret) => ({
      id: `key:${secret.name}`,
      name: secret.name,
      label: secret.name,
      detail: savedSecretDetail(secret),
      event: { type: "picked", name: secret.name } as const,
    })),
    ...(locked
      ? [
          {
            id: "open",
            label: "Open vault…",
            event: { type: "open-vault" } as const,
          },
        ]
      : []),
    { id: "new", label: "Save a new key…", event: { type: "new-key" } as const },
  ]
}

export function VaultPicker({
  step,
  tell,
}: {
  step: Picking
  tell: (event: StepEvent) => void
}) {
  const choices = choicesOf(step)
  const [wanted, setWanted] = useState<string>()
  const at = Math.max(
    0,
    choices.findIndex(({ id }) => id === wanted),
  )
  const box = useRef<HTMLDivElement>(null)
  const ids = useId()
  const latest = useRef<(event: KeyboardEvent) => void>(undefined)
  useEffect(() => {
    latest.current = (event) => {
      if (
        !(event.target instanceof Element) ||
        !event.target.closest(composerFieldSelector) ||
        !box.current?.parentElement?.contains(event.target)
      )
        return
      if (event.isComposing || event.metaKey || event.ctrlKey || event.altKey) return
      const move = { ArrowDown: 1, ArrowUp: -1 }[event.key]
      if (move === undefined && !["Enter", "Tab", "Escape"].includes(event.key)) return
      if (event.shiftKey) return
      event.preventDefault()
      event.stopPropagation()
      if (move !== undefined)
        setWanted(choices[(at + move + choices.length) % choices.length]?.id)
      else if (event.key === "Escape") tell({ type: "back" })
      else if (!event.repeat && choices[at]) tell(choices[at].event)
    }
  })
  useEffect(() => {
    const press = (event: KeyboardEvent) => latest.current?.(event)
    document.addEventListener("keydown", press, { capture: true })
    return () => document.removeEventListener("keydown", press, { capture: true })
  }, [])
  useEffect(() => {
    box.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" })
  }, [at])

  return (
    <div ref={box} className="secret-step" data-secret-step="picking">
      <ul className="secret-pick-list" role="listbox" aria-label="Vault">
        {choices.map(({ id, name, label, detail, event }, nth) => (
          <li
            key={id}
            id={`${ids}-${nth}`}
            role="option"
            aria-selected={nth === at}
            className="secret-pick"
            data-secret-pick={name ?? id}
            onPointerMove={() => setWanted(id)}
            onMouseDown={(press) => press.preventDefault()}
            onClick={() => tell(event)}
          >
            <span className={name ? "secret-pick-name" : undefined}>{label}</span>
            {detail ? <span className="secret-step-note">{detail}</span> : null}
          </li>
        ))}
      </ul>
      <p className="sr-only" role="status">
        {choices[at]?.label}
      </p>
      {step.why ? (
        <p role="alert" className="secret-step-note">
          {problemWords(step.why)}
        </p>
      ) : null}
    </div>
  )
}
