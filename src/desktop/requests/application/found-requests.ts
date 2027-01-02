import { chatLooks, type ChatLook } from "../../application/chat-looks"
import type { Question, Told } from "../model/page"
import type { PortsOf, RequestsSource } from "./ports"

export interface FoundRequests {
  readonly chat: (sessionId: string) => ChatLook<Told>
  readonly ask: (sessionId: string, project: string, question: Question) => Promise<Told>
}

const notSent = (mayHaveArrived: boolean): Told => ({
  told: "not_answered",
  refused: { why: "unanswered", mayHaveArrived },
})

function has(told: Told): boolean | undefined {
  if (told.told !== "found" && told.told !== "not_found") return undefined
  const { ports } = told.told === "found" ? told.found : told
  const inFiles = told.told === "found" ? told.found.requests.length > 0 : undefined
  if (inFiles || (ports?.length ?? 0) > 0) return true
  return inFiles === undefined || ports === undefined ? undefined : false
}

export function foundRequests(
  source: RequestsSource,
  portsOf: PortsOf | undefined,
): FoundRequests {
  const find = async (sessionId: string): Promise<Told> => {
    const [files, ports] = await Promise.all([
      source.find(sessionId).catch(() => ({ ok: false, why: "unanswered" }) as const),
      portsOf ? portsOf(sessionId).catch(() => undefined) : [],
    ])
    const answering = ports && { ports }
    return files.ok
      ? { told: "found", found: { ...files.value, ...answering } }
      : { told: "not_found", why: files.why, ...answering }
  }

  const chat = chatLooks(find, has)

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
      const checking = await import("./sendable").catch(() => undefined)
      const checked = checking?.readyToSend(question.text)
      if (!checked || "not" in checked) return notSent(false)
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
