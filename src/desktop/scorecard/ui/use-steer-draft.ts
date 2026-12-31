import { useCallback, useState } from "react"
import type { ScorecardSource } from "../application/ports"
import { sendPrompt } from "../model/words"
import { useSend, type Sender } from "./use-send"

export interface SteerDraft {
  readonly picked: ReadonlySet<string>
  readonly pickedFrom: string | undefined
  readonly onPick: (picked: ReadonlySet<string>, from: string) => void
  readonly text: string
  readonly onText: (text: string) => void
  readonly agentId: string | undefined
  readonly onAgent: (agentId: string) => void
  readonly sender: Sender
}

export function useSteerDraft(
  source: ScorecardSource,
  sessionId: string,
  onStarted: (sessionId: string) => void,
): SteerDraft {
  const [{ picked, from }, setPicks] = useState<{
    readonly picked: ReadonlySet<string>
    readonly from: string | undefined
  }>({ picked: new Set(), from: undefined })
  const onPick = useCallback<SteerDraft["onPick"]>(
    (picked, from) => setPicks({ picked, from }),
    [],
  )
  const [text, onText] = useState(sendPrompt)
  const [agentId, onAgent] = useState<string>()
  const sender = useSend(source, sessionId, onStarted)
  return { picked, pickedFrom: from, onPick, text, onText, agentId, onAgent, sender }
}
