import type { DictationController } from "../../dictation/application/dictation-controller"
import type {
  DictationDrafts,
  DictationTimers,
  SpeechEngine,
} from "../../dictation/application/ports"
import {
  dictationNotice,
  modelProblem,
  nothingHeard,
  type DictationNotice,
  type HeardWords,
} from "../../dictation/model/dictation"

export type Hold =
  | { readonly phase: "held"; readonly id: number; readonly seen: boolean }
  | { readonly phase: "let-go"; readonly id: number }
  | { readonly phase: "cancelled"; readonly id: number }

export interface AskBarHost {
  said(id: number, words: string): Promise<void>
  barDone(): Promise<void>
}

export type AskBarShown =
  | { readonly kind: "gone" }
  | { readonly kind: "getting"; readonly progress: number }
  | { readonly kind: "hearing"; readonly heard: HeardWords; readonly seen: boolean }
  | { readonly kind: "notice"; readonly notice: DictationNotice }

export const FADE_MS = 160
export const NOTICE_MS = 4_000

const SPOKEN = "ask"

export interface AskBarDependencies {
  readonly host: AskBarHost
  readonly speech: Pick<SpeechEngine, "getModel">
  readonly timers: DictationTimers
  readonly dictation: (
    drafts: DictationDrafts,
    tell: (notice: DictationNotice) => void,
  ) => Pick<
    DictationController,
    "snapshot" | "subscribe" | "press" | "done" | "cancel" | "level"
  >
}

interface Held {
  readonly id: number
  readonly seen: boolean
  readonly isDown: boolean
}

export class AskBar {
  private readonly dictation: ReturnType<AskBarDependencies["dictation"]>
  private held: Held | null = null
  private speaking = false
  private preparing = false
  private shown: AskBarShown = { kind: "gone" }
  private leaving: unknown = null
  private readonly listeners = new Set<() => void>()

  constructor(private readonly dependencies: AskBarDependencies) {
    this.dictation = dependencies.dictation(
      {
        mark: () => ({ at: 0, revision: null }),
        begin: () => (this.speaking = this.held !== null),
        speaking: () => (this.speaking ? SPOKEN : null),
        end: (_, words) => this.said(words),
        cancel: () => this.said(null),
        onChange: () => () => {},
      },
      (notice) => this.failed(notice),
    )
    this.dictation.subscribe(() => this.followed())
  }

  snapshot = (): AskBarShown => this.shown

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  level = (): number => this.dictation.level()

  hold(hold: Hold): void {
    if (hold.phase === "held") return this.began(hold.id, hold.seen)
    if (this.held?.id !== hold.id) return
    if (hold.phase === "cancelled") return this.cancelled()
    this.held = { ...this.held, isDown: false }
    if (this.dictation.snapshot().phase === "listening") this.dictation.done()
    else if (this.dictation.snapshot().phase !== "finishing") this.nothingToSend()
  }

  private began(id: number, seen: boolean): void {
    if (this.held) this.cancelled()
    this.held = { id, seen, isDown: true }
    this.show({ kind: "hearing", heard: nothingHeard, seen })
    this.listen()
  }

  private listen(): void {
    const { model, phase } = this.dictation.snapshot()
    if (!this.held?.isDown || phase !== "idle" || model === null) return
    if (model.kind === "ready") {
      this.preparing = false
      this.show({ kind: "hearing", heard: nothingHeard, seen: this.held.seen })
      this.dictation.press(SPOKEN, 0)
    } else if (!this.preparing) this.prepare()
  }

  private prepare(): void {
    this.preparing = true
    this.show({ kind: "getting", progress: 0 })
    this.dependencies.speech.getModel().catch((error: unknown) => {
      console.warn("Ask: speech could not be made ready", error)
      if (this.preparing) this.failed(dictationNotice("model-unreachable", false))
    })
  }

  private followed(): void {
    const { model, phase, heard } = this.dictation.snapshot()
    if (this.preparing && model?.kind === "getting")
      return this.show({
        kind: "getting",
        progress: model.received / Math.max(1, model.total),
      })
    if (this.preparing && model?.kind === "missing" && model.problem !== null)
      return this.failed(dictationNotice(modelProblem(model.problem), false))
    if (this.preparing && model?.kind === "ready" && !this.held?.isDown) {
      this.preparing = false
      return this.tell({ title: "Ready", body: "Hold the keys and speak." })
    }
    if (this.held && (phase === "listening" || phase === "finishing"))
      return this.show({ kind: "hearing", heard, seen: this.held.seen })
    this.listen()
  }

  private said(words: string | null): void {
    this.speaking = false
    const { held } = this
    if (!held) return
    this.held = null
    this.answer(held.id, words ?? "")
    if (words === null || words.trim() !== "") this.leave()
    else this.tell({ title: "Nessa didn’t hear anything" })
  }

  private nothingToSend(): void {
    const { held } = this
    this.held = null
    this.dictation.cancel()
    if (held) this.answer(held.id, "")
    if (!this.preparing) this.leave()
  }

  private cancelled(): void {
    this.held = null
    this.speaking = false
    this.dictation.cancel()
    if (!this.preparing) this.leave()
  }

  private failed(notice: DictationNotice): void {
    this.preparing = false
    const { held } = this
    this.held = null
    if (held) this.answer(held.id, "")
    this.tell({ title: notice.title, body: this.bodyOf(notice, held === null) })
  }

  private bodyOf(notice: DictationNotice, wasSent: boolean): string | undefined {
    const isKept = notice.body === dictationNotice("not-heard", true).body
    return isKept && wasSent ? "What you said so far was sent." : notice.body
  }

  private answer(id: number, words: string): void {
    this.dependencies.host.said(id, words).catch((error: unknown) => {
      console.warn("Ask: the words did not reach Nessa", error)
      this.tell({ title: "Nessa couldn’t send that", body: "Hold the keys and try again." })
    })
  }

  private tell(notice: DictationNotice): void {
    this.show({ kind: "notice", notice })
    this.leaving = this.dependencies.timers.setTimeout(() => this.leave(), NOTICE_MS)
  }

  private leave(): void {
    this.show({ kind: "gone" })
    this.leaving = this.dependencies.timers.setTimeout(() => {
      this.dependencies.host
        .barDone()
        .catch((error: unknown) => console.warn("Ask: the bar was not hidden", error))
    }, FADE_MS)
  }

  private show(shown: AskBarShown): void {
    this.dependencies.timers.clearTimeout(this.leaving)
    this.shown = shown
    for (const listener of [...this.listeners]) listener()
  }
}
