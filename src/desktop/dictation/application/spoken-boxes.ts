import { spokenInto } from "../../workspace/model/spoken-words"
import type { DictationDrafts } from "./ports"

export interface SpokenBox {
  readonly name: string
  readonly text: () => string
  readonly write: (text: string) => void
  readonly show: () => void
}

interface Mark {
  readonly id: string
  readonly at: number
  readonly text: string
}

export class SpokenBoxes {
  private readonly boxes = new Map<string, SpokenBox>()
  private marked: Mark | null = null
  private spokenTo: Mark | null = null
  private cancelled: (Mark & { readonly words: string }) | null = null

  open(id: string, box: SpokenBox): () => void {
    this.boxes.set(id, box)
    return () => {
      if (this.boxes.get(id) !== box) return
      this.boxes.delete(id)
      if (this.spokenTo?.id === id) this.spokenTo = null
      if (this.cancelled?.id === id) this.cancelled = null
    }
  }

  find(id: string): SpokenBox | undefined {
    return this.boxes.get(id)
  }

  speaking(): string | null {
    return this.spokenTo?.id ?? null
  }

  mark(id: string, at: number): void {
    this.marked = { id, at, text: this.boxes.get(id)?.text() ?? "" }
  }

  begin(id: string): boolean {
    if (!this.boxes.has(id) || this.spokenTo || this.marked?.id !== id) return false
    this.spokenTo = this.placed(this.marked)
    this.cancelled = null
    return true
  }

  end(id: string, words: string): void {
    const mark = this.taken(id)
    if (mark) this.write(mark, words)
  }

  cancel(id: string, words: string): void {
    const mark = this.taken(id)
    if (mark && words.trim() !== "") this.cancelled = { ...this.placed(mark), words }
  }

  undo(id: string): number | null {
    const { cancelled } = this
    if (cancelled?.id !== id) return null
    this.cancelled = null
    if (this.boxes.get(id)?.text() !== cancelled.text) return null
    this.write(cancelled, cancelled.words)
    return cancelled.at
  }

  wordsAt(id: string): number {
    return this.spokenTo?.id === id ? this.placed(this.spokenTo).at : 0
  }

  private taken(id: string): Mark | null {
    const mark = this.spokenTo
    if (mark?.id !== id) return null
    this.spokenTo = null
    return mark
  }

  private placed(mark: Mark): Mark {
    const text = this.boxes.get(mark.id)?.text() ?? ""
    return text === mark.text ? mark : { id: mark.id, at: text.length, text }
  }

  private write(mark: Mark, words: string): void {
    const { at, text } = this.placed(mark)
    if (words.trim() !== "") this.boxes.get(mark.id)?.write(spokenInto(text, at, words))
  }
}

export function draftsAndBoxes(
  drafts: DictationDrafts,
  boxes: SpokenBoxes,
): DictationDrafts {
  const isBox = (id: string) => boxes.find(id) !== undefined
  return {
    mark: (id, at) => {
      if (!isBox(id)) return drafts.mark(id, at)
      boxes.mark(id, at)
      return { at, revision: null }
    },
    begin: (id, mark) =>
      isBox(id)
        ? drafts.speaking() === null && boxes.begin(id)
        : boxes.speaking() === null && drafts.begin(id, mark),
    speaking: () => boxes.speaking() ?? drafts.speaking(),
    end: (id, words) => (isBox(id) ? boxes.end(id, words) : drafts.end(id, words)),
    cancel: (id, words) =>
      isBox(id) ? boxes.cancel(id, words) : drafts.cancel(id, words),
    onChange: (listener) => drafts.onChange(listener),
  }
}
