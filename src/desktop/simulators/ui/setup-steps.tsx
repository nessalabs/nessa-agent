import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import type { Setup, SetupStep } from "../model/setup-steps"

const marks = {
  todo: "To do",
  later: "Later",
  moving: "Downloading",
  done: "Done",
} as const

function StepMark({ state }: Pick<SetupStep, "state">) {
  return (
    <svg
      className="phone-setup-mark"
      data-state={state}
      viewBox="0 0 20 20"
      role="img"
      aria-label={marks[state]}
    >
      <circle cx="10" cy="10" r="7.5" />
      {state === "done" ? <path d="M6.7 10.3 9 12.5l4.5-4.7" /> : null}
    </svg>
  )
}

function StepPress({
  step: { press, state },
  onDownload,
  onCancel,
}: {
  step: SetupStep
  onDownload: () => void
  onCancel: () => void
}) {
  if (!press) return null
  if (press.kind === "link")
    return (
      <Button asChild size="sm">
        <a href={press.url} target="_blank" rel="noreferrer">
          {press.says}
        </a>
      </Button>
    )
  return (
    <Button
      type="button"
      size="sm"
      variant={state === "moving" ? "outline" : "default"}
      onClick={press.kind === "download" ? onDownload : onCancel}
    >
      {press.says}
    </Button>
  )
}

export function SetupSteps({
  setup: { title, note, steps },
  onDownload,
  onCancel,
}: {
  setup: Setup
  onDownload: () => void
  onCancel: () => void
}) {
  if (steps.length === 0) return <EmptyState title={title} description={note} />
  return (
    <section className="phone-setup" aria-label={title}>
      <header>
        <h2>{title}</h2>
        <p>{note}</p>
      </header>
      <ul>
        {steps.map((step) => (
          <li key={step.name} data-state={step.state}>
            <StepMark state={step.state} />
            <span className="phone-setup-words">
              <span>{step.name}</span>
              <span>{step.note}</span>
            </span>
            <StepPress step={step} onDownload={onDownload} onCancel={onCancel} />
            {step.state === "moving" ? (
              <span
                className="phone-setup-bar"
                role="progressbar"
                aria-label={step.name}
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={step.percent}
              >
                <span style={{ transform: `scaleX(${(step.percent ?? 0) / 100})` }} />
              </span>
            ) : null}
          </li>
        ))}
      </ul>
    </section>
  )
}
