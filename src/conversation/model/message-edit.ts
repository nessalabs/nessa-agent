import type { AgentView } from "./agent-view"

export type MessageEdit = {
  readonly text: string
  readonly over: string
  readonly pressed?: readonly { readonly turnId: string; readonly on: string }[]
  readonly sentFrom?: string
}

export type EditedMessage = {
  readonly text: string
  readonly edited: boolean
  readonly changedUnder: boolean
  readonly words?: string
  readonly tooLong: boolean
  readonly unfit: boolean
  readonly sendable: boolean
}

const written = (view: AgentView): string => view.message?.text ?? ""

const standing = (view: AgentView): string => view.words ?? written(view)

const mark = (view: AgentView): string =>
  JSON.stringify([view.version, view.state, standing(view)])

const isOver = (view: AgentView, edit: MessageEdit): boolean =>
  view.state === "ended" || (edit.sentFrom !== undefined && edit.sentFrom !== mark(view))

export const wordsOf = (text: string): string =>
  text
    .replace(/\r\n?/g, "\n")
    .replace(/[^\P{Cc}\n\t]/gu, "")
    .trim()

export function typed(
  view: AgentView,
  edit: MessageEdit | undefined,
  text: string,
): MessageEdit | undefined {
  if (text === standing(view)) return undefined
  const over = edit && !isOver(view, edit) ? edit.over : standing(view)
  return { text, over }
}

export const pressed = (
  view: AgentView,
  edit: MessageEdit,
  turnId: string,
): MessageEdit => ({
  ...edit,
  pressed: [...(edit.pressed ?? []), { turnId, on: mark(view) }],
})

export function arrived(edit: MessageEdit, turnId: string): MessageEdit {
  const press = edit.pressed?.find((each) => each.turnId === turnId)
  return press ? { text: edit.text, over: edit.over, sentFrom: press.on } : edit
}

const saysMore = (view: AgentView, edit: MessageEdit): boolean =>
  (edit.pressed ? wordsOf(edit.text) : edit.text) !== standing(view)

export const afterView = (
  view: AgentView,
  edit: MessageEdit | undefined,
): MessageEdit | undefined =>
  edit && !isOver(view, edit) && saysMore(view, edit) ? edit : undefined

export function messageOn(
  view: AgentView,
  edit: MessageEdit | undefined,
  mostCharacters: number,
): EditedMessage {
  const live = edit && !isOver(view, edit) ? edit : undefined
  const text = live?.text ?? standing(view)
  const words = wordsOf(text)
  const tooLong = [...words].length > mostCharacters
  const unfit = words === "" || tooLong
  return {
    text,
    edited: live !== undefined && live.sentFrom === undefined,
    changedUnder:
      live !== undefined && live.sentFrom === undefined && live.over !== standing(view),
    ...(words === written(view) ? {} : { words }),
    tooLong,
    unfit,
    sendable: live?.sentFrom === undefined && !unfit,
  }
}
