import type { ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { ListeningBars } from "./listening-bars"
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

export interface SpeakButtonProps {
  spoken: Pick<SpokenField, "microphone">
  icon: ReactNode
  hint: (tip: string) => Readonly<Record<string, string>>
  className?: string
}

export function SpeakButton({
  spoken: { microphone },
  icon,
  hint,
  className,
}: SpeakButtonProps) {
  if (!microphone) return null
  const { phase, press, isOff } = microphone
  const { label, tip } = words(microphone)
  const isLive = phase === "listening" || phase === "finishing"
  return (
    <Button
      variant="plain"
      size="icon-sm"
      className={className ? `nessa-speak ${className}` : "nessa-speak"}
      aria-label={label}
      data-speak={phase}
      disabled={isOff}
      {...hint(tip)}
      onMouseDown={(event) => event.preventDefault()}
      onClick={(event) => press(event.detail === 0)}
    >
      {isLive ? <ListeningBars /> : icon}
    </Button>
  )
}
