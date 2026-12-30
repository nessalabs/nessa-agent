import { chatLooks, type ChatLook } from "../../application/chat-looks"
import type { Question, Told } from "../model/page"
import { readyToSend } from "./sendable"
import type { PortsOf, RequestsSource } from "./ports"

export interface FoundRequests {
  readonly chat: (sessionId: string) => ChatLook<Told>
  readonly ask: (sessionId: string, project: string, question: Question) => Promise<Told>
}

const notSent = (mayHaveArrived: boolean): Told => ({
  told: "not_answered",
  refused: { why: "unanswered", mayHaveArrived },
})

export function foundRequests(
  source: RequestsSource,
  portsOf: PortsOf | undefined,
): FoundRequests {
  const find = async (sessionId: string): Promise<Told> => {
    const [files, ports] = await Promise.all([
      source.find(sessionId).catch(() => ({ ok: false, why: "unanswered" }) as const),
      portsOf?.(sessionId).catch(() => []) ?? [],
    ])
    return files.ok
      ? { told: "found", found: { ...files.value, ports } }
      : { told: "not_found", why: files.why }
  }

  const chat = chatLooks(find, (told) =>
    told.told === "found"
      ? told.found.requests.length > 0 || told.found.ports.length > 0
      : undefined,
  )

  const read = async (sessionId: string, id: string): Promise<Told> => {
    const read = await source
      .read(sessionId, id)
      .catch(() => ({ ok: false, why: "unanswered" }) as const)
    return read.ok ? { told: "text", ...read.value } : { told: "unread", why: read.why }
  }

  return {
    chat,
    ask: async (sessionId, project, question) => {
      if (question.about === "find") return chat(sessionId).look()
      if (question.about === "text") return read(sessionId, question.id)
      const checked = readyToSend(question.text)
      if ("not" in checked) return notSent(false)
      try {
        const answer = await source.send(sessionId, project, checked.ready)
        return answer.ok
          ? { told: "answered", answer: answer.value }
          : { told: "not_answered", refused: answer.why }
      } catch {
        return notSent(true)
      }
    },
  }
}
