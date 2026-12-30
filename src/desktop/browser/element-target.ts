import type { QuotedSelection } from "../workspace/model/quoted-selections"
import type { ElementPassage } from "./model/page-element"

export type ElementAdded =
  | { readonly added: true; readonly quoteId: string }
  | { readonly added: false; readonly message: string }

export interface ElementTarget {
  readonly elements: readonly QuotedSelection[]
  readonly add: (passage: ElementPassage, picture: File | null) => ElementAdded
  readonly edit: (quoteId: string, comment: string) => boolean
  readonly remove: (quoteId: string) => void
}
