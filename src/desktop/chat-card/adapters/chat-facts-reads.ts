import {
  emptyBook,
  factsOf,
  pullPlace,
  stepFacts,
  wantsRead,
  type ChatCode,
  type ChatFacts,
  type FactsBook,
  type FactsEvent,
  type PullAnswer,
} from "../model/chat-facts"

export interface PlacedChat {
  readonly gateway: string
  code(): Promise<ChatCode>
  pull(github: string, branch: string): Promise<PullAnswer>
}

export interface ChatFactsSource {
  placed(sessionId: string): PlacedChat
}

export const restBeforeReadMs = 150

export class ChatFactsReads {
  private book: FactsBook = emptyBook
  private readonly listeners = new Set<() => void>()

  constructor(
    private readonly source: ChatFactsSource,
    private readonly now: () => number,
  ) {}

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(chat: string): ChatFacts {
    return factsOf(this.book, chat)
  }

  rest(chat: string): () => void {
    const timer = setTimeout(() => this.want(chat), restBeforeReadMs)
    return () => clearTimeout(timer)
  }

  account(gateway: string, account: number | null) {
    this.apply({ kind: "account", gateway, account: account ?? "none" })
  }

  private want(chat: string) {
    const placed = this.source.placed(chat)
    const { gateway } = placed
    if (!wantsRead(this.get(chat), gateway, this.now())) return
    this.apply({ kind: "asked", chat, gateway })
    const { read } = this.get(chat)
    this.read(chat, placed, read).catch((cause: unknown) => {
      console.error("Reading a chat’s card failed", cause)
      this.apply({ kind: "failed", chat, read, at: this.now() })
    })
  }

  private async read(chat: string, placed: PlacedChat, read: number) {
    const code = await placed.code()
    this.apply({ kind: "code", chat, read, code, at: this.now() })
    const place = pullPlace(code)
    if (place === null) return
    const answer = await placed.pull(place.github, place.branch)
    this.apply({ kind: "pull", chat, read, answer, at: this.now() })
  }

  private apply(event: FactsEvent) {
    const next = stepFacts(this.book, event)
    if (next === this.book) return
    this.book = next
    this.listeners.forEach((listener) => listener())
  }
}
