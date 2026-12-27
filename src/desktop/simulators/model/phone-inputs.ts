export interface Spot {
  readonly x: number
  readonly y: number
}

export type PhoneButton = "home" | "side" | "delete" | "return"

export type PhoneInput =
  | { readonly kind: "tap"; readonly at: Spot }
  | {
      readonly kind: "drag"
      readonly from: Spot
      readonly to: Spot
      readonly milliseconds: number
    }
  | { readonly kind: "type"; readonly text: string }
  | { readonly kind: "press"; readonly button: PhoneButton }

export const mostTyped = 2_000

export function withInput(
  waiting: readonly PhoneInput[],
  input: PhoneInput,
): readonly PhoneInput[] {
  const last = waiting.at(-1)
  if (
    input.kind === "type" &&
    last?.kind === "type" &&
    last.text.length + input.text.length <= mostTyped
  )
    return [...waiting.slice(0, -1), { kind: "type", text: last.text + input.text }]
  return [...waiting, input]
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
