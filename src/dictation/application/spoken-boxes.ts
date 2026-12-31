import { placeOfWords, spokenInto, type SpokenMark } from "../model/spoken-words"
import type { DictationDrafts } from "./ports"

export interface SpokenBox {
  readonly name: string
  readonly text: () => string
  readonly write: (text: string) => void
  readonly show: () => void
}

interface OpenBox {
  readonly box: SpokenBox
  text: string
  revision: number
}

export class SpokenBoxes {
  private readonly boxes = new Map<string, OpenBox>()
  private spokenTo: { readonly id: string; readonly mark: SpokenMark } | null = null
  private cancelled: {
    readonly id: string
    readonly mark: SpokenMark
    readonly words: string
  } | null = null

  open(id: string, box: SpokenBox): () => void {
    const opened = { box, text: box.text(), revision: 0 }
    this.boxes.set(id, opened)
    return () => {
      if (this.boxes.get(id) !== opened) return
      this.boxes.delete(id)
      if (this.spokenTo?.id === id) this.spokenTo = null
      if (this.cancelled?.id === id) this.cancelled = null
    }
  }

  find(id: string): SpokenBox | undefined {
    return this.boxes.get(id)?.box
  }

  changed(id: string): void {
    this.now(id)
  }

  speaking(): string | null {
    return this.spokenTo?.id ?? null
  }

  mark(id: string, at: number): SpokenMark {
    return { at, revision: this.now(id).revision }
  }

  begin(id: string, mark: SpokenMark): boolean {
    if (!this.boxes.has(id) || this.spokenTo) return false
    this.spokenTo = { id, mark }
    this.cancelled = null
    return true
  }

  end(id: string, words: string): void {
    const mark = this.taken(id)
    if (mark) this.write(id, mark, words)
  }

  cancel(id: string, words: string): void {
    const mark = this.taken(id)
    if (mark && words.trim() !== "")
      this.cancelled = { id, mark: this.mark(id, this.placeOf(id, mark)), words }
  }

  undo(id: string): number | null {
    const { cancelled } = this
    if (cancelled?.id !== id) return null
    this.cancelled = null
    if (cancelled.mark.revision !== this.now(id).revision) return null
    this.write(id, cancelled.mark, cancelled.words)
    return cancelled.mark.at
  }

  wordsAt(id: string): number {
    return this.spokenTo?.id === id ? this.placeOf(id, this.spokenTo.mark) : 0
  }

  private now(id: string): { readonly text: string; readonly revision: number | null } {
    const opened = this.boxes.get(id)
    if (!opened) return { text: "", revision: null }
    const text = opened.box.text()
    if (text !== opened.text) {
      opened.text = text
      opened.revision += 1
    }
    return opened
  }

  private placeOf(id: string, mark: SpokenMark): number {
    return placeOfWords(mark, this.now(id))
  }

  private taken(id: string): SpokenMark | null {
    if (this.spokenTo?.id !== id) return null
    const { mark } = this.spokenTo
    this.spokenTo = null
    return mark
  }

  private write(id: string, mark: SpokenMark, words: string): void {
    if (words.trim() === "") return
    this.find(id)?.write(spokenInto(this.now(id).text, this.placeOf(id, mark), words))
  }
}

export function draftsAndBoxes(
  drafts: DictationDrafts,
  boxes: SpokenBoxes,
): DictationDrafts {
  const isBox = (id: string) => boxes.find(id) !== undefined
  return {
    mark: (id, at) => (isBox(id) ? boxes.mark(id, at) : drafts.mark(id, at)),
    begin: (id, mark) =>
      isBox(id)
        ? drafts.speaking() === null && boxes.begin(id, mark)
        : boxes.speaking() === null && drafts.begin(id, mark),
    speaking: () => boxes.speaking() ?? drafts.speaking(),
    end: (id, words) => (isBox(id) ? boxes.end(id, words) : drafts.end(id, words)),
    cancel: (id, words) =>
      isBox(id) ? boxes.cancel(id, words) : drafts.cancel(id, words),
    onChange: (listener) => drafts.onChange(listener),
  }
}

export const noDrafts: DictationDrafts = {
  mark: (_, at) => ({ at, revision: null }),
  begin: () => false,
  speaking: () => null,
  end: () => {},
  cancel: () => {},
  onChange: () => () => {},
}
