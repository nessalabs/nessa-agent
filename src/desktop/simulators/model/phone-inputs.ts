import type { Orientation } from "./held"

export interface Spot {
  readonly x: number
  readonly y: number
}

export type PhoneButton = "home" | "side" | "delete" | "return"

export type PhoneInput =
  | {
      readonly kind: "touch"
      readonly touchId: string
      readonly step: number
      readonly at: Spot
      readonly isLifted: boolean
    }
  | { readonly kind: "type"; readonly text: string }
  | { readonly kind: "paste"; readonly text: string }
  | { readonly kind: "press"; readonly button: PhoneButton }
  | { readonly kind: "fold"; readonly degrees: number }
  | { readonly kind: "turn"; readonly to: Orientation }

export function provesTouch(input: PhoneInput): boolean {
  if (input.kind === "touch") return input.isLifted
  if (input.kind === "fold" || input.kind === "turn") return false
  return input.kind !== "press" || input.button !== "home"
}

export interface InputLimits {
  readonly keys: number
  readonly textBytes: number
  readonly dragMs: number
}

const mostBytesOfOne = 3
export const mostPasted = 32_000
export const mostWaiting = 64

export function withInput(
  waiting: readonly PhoneInput[],
  input: PhoneInput,
  { keys }: Pick<InputLimits, "keys">,
): readonly PhoneInput[] {
  const last = waiting.at(-1)
  if (
    input.kind === "type" &&
    last?.kind === "type" &&
    last.text.length + input.text.length <= keys
  )
    return [...waiting.slice(0, -1), { kind: "type", text: last.text + input.text }]
  if (input.kind === "fold" && last?.kind === "fold")
    return [...waiting.slice(0, -1), input]
  if (
    input.kind === "touch" &&
    last?.kind === "touch" &&
    last.touchId === input.touchId &&
    last.step > 0
  )
    return [...waiting.slice(0, -1), input]
  return waiting.length < mostWaiting ? [...waiting, input] : waiting
}

export const isRoomFor = (waiting: readonly PhoneInput[], more: number) =>
  waiting.length + more <= mostWaiting

export function pastedPieces(
  text: string,
  { textBytes }: Pick<InputLimits, "textBytes">,
): readonly PhoneInput[] {
  const textAtOnce = Math.floor(textBytes / mostBytesOfOne)
  const pieces: string[] = []
  let piece = ""
  for (const letter of text) {
    if (piece.length + letter.length > textAtOnce) {
      pieces.push(piece)
      piece = ""
    }
    piece += letter
  }
  return [...pieces, piece]
    .filter((each) => each !== "")
    .map((each) => ({ kind: "paste", text: each }))
}

const buttons: Readonly<Record<string, PhoneButton>> = {
  Backspace: "delete",
  Enter: "return",
}

export function inputOfKey({
  key,
  altKey,
  ctrlKey,
  metaKey,
  isComposing,
}: {
  readonly key: string
  readonly altKey: boolean
  readonly ctrlKey: boolean
  readonly metaKey: boolean
  readonly isComposing: boolean
}): PhoneInput | undefined {
  if (ctrlKey || metaKey || isComposing) return undefined
  if (Object.hasOwn(buttons, key)) {
    const button = buttons[key]
    return altKey || !button ? undefined : { kind: "press", button }
  }
  return [...key].length === 1 ? { kind: "type", text: key } : undefined
}
