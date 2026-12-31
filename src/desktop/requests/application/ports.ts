import type { Listed, LookRefusal, NotAnswered, TextRefusal } from "../model/request"
import type { Answer, RequestText } from "../model/request"
import type { Ready } from "../model/to-send"

export interface InFiles {
  readonly requests: readonly Listed[]
  readonly hasMore: boolean
}

export interface ReadText {
  readonly text: RequestText
  readonly mark: string
}

export type Or<Value, Why> =
  { readonly ok: true; readonly value: Value } | { readonly ok: false; readonly why: Why }

export interface RequestsSource {
  find(chat: string): Promise<Or<InFiles, LookRefusal>>
  read(chat: string, id: string): Promise<Or<ReadText, TextRefusal>>
  send(chat: string, project: string, request: Ready): Promise<Or<Answer, NotAnswered>>
}

export type PortsOf = (chat: string) => Promise<readonly number[] | undefined>
