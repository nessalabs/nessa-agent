import { useState } from "react"
import type { ScorecardSource } from "../application/ports"
import { sendPrompt } from "../model/words"
import { useSend, type Sender } from "./use-send"

export interface SteerDraft {
  readonly picked: ReadonlySet<string>
  readonly onPick: (picked: ReadonlySet<string>) => void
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
  const [picked, onPick] = useState<ReadonlySet<string>>(new Set())
  const [text, onText] = useState(sendPrompt)
  const [agentId, onAgent] = useState<string>()
  const sender = useSend((send) => source.send(sessionId, send), onStarted)
  return { picked, onPick, text, onText, agentId, onAgent, sender }
}
