import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../ui/icons"
import { ListeningBars } from "../../ui/listening-bars"
import { tooltip } from "../../ui/tooltip"
import type { SpokenField, SpokenMicrophone } from "./spoken-field"
import "./speak-button.css"

function words(microphone: SpokenMicrophone): { label: string; tip: string } {
  switch (microphone.phase) {
    case "idle":
      return { label: "Speak", tip: "Speak" }
    case "asking":
      return { label: "Cancel speaking", tip: "Waiting for the microphone" }
    case "listening":
    case "finishing":
      return { label: "Done speaking", tip: "Done. Esc cancels" }
    case "elsewhere": {
      const label = `Listening in ${microphone.title}`
      return { label, tip: label }
    }
  }
}

export function SpeakButton({
  spoken: { microphone },
  disabled = false,
  className,
}: {
  spoken: SpokenField
  disabled?: boolean
  className?: string
}) {
  if (!microphone) return null
  const { phase, press } = microphone
  const { label, tip } = words(microphone)
  const isLive = phase === "listening" || phase === "finishing"
  return (
    <Button
      variant="plain"
      size="icon-sm"
      className={className ? `desktop-speak ${className}` : "desktop-speak"}
      aria-label={label}
      data-speak={phase}
      disabled={
        phase === "elsewhere" || phase === "finishing" || (disabled && phase === "idle")
      }
      {...tooltip(tip, { side: "above" })}
      onMouseDown={(event) => event.preventDefault()}
      onClick={press}
    >
      {isLive ? <ListeningBars /> : <DesktopIcon name="microphone" />}
    </Button>
  )
}
