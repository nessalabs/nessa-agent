import { useState } from "react"
import type { AccessRequestDrawing } from "./access-request-card"
import { named, type Said } from "../model/said"
import { QuestionDock } from "./question-dock"
import { useSettling } from "./use-settling"

const asked = (mode: "auto" | "full", agent: string): { title: Said; detail: Said } =>
  mode === "full"
    ? {
        title: ["Give ", named(agent), " full access in this chat?"],
        detail: ["It can delete files and go online without asking"],
      }
    : {
        title: ["Let ", named(agent), " ask you less in this chat?"],
        detail: ["It decides itself which steps are safe"],
      }

export function AccessQuestion({
  agent,
  drawn,
  onEnd,
  ask,
  state,
  held,
  failure,
  onApprove,
  onDecline,
}: AccessRequestDrawing & {
  agent: string
  drawn: boolean
  onEnd: () => void
}) {
  const [open, setOpen] = useState(false)
  const [settledAs, setSettledAs] = useState<string>()
  const showing = `${ask.askId}${held === null ? "" : " held"}`
  const settled = settledAs === showing
  useSettling(drawn ? showing : undefined, setSettledAs, () => setSettledAs(undefined))
  if (!drawn || state === "approved") return null
  const { mode, grants } = ask.access
  const words = asked(mode, agent)
  const said = failure ?? held
  return (
    <div data-access-request={mode}>
      <QuestionDock
        title={words.title}
        detail={words.detail}
        facts={[
          { name: `${agent} says`, value: `${ask.question}\n${ask.reason}` },
          ...(grants.length > 0
            ? [{ name: "What changes", value: grants.join("\n") }]
            : []),
        ]}
        open={open}
        onToggleOpen={() => setOpen(!open)}
        choices={[]}
        choicesOpen={false}
        onToggleChoices={() => {}}
        ready={settled && state === "asking"}
        allowReady={settled && state === "asking" && held === null}
        pending={state === "approving"}
        risky={mode === "full"}
        onAllow={onApprove}
        onDeny={onDecline}
        onEnd={onEnd}
      >
        {said === null ? null : (
          <p className="question-dock-detail" role="status">
            {said}
          </p>
        )}
      </QuestionDock>
    </div>
  )
}
