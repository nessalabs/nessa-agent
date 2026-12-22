const tabMs = 500
const typedMs = 500
const messageLagMs = 100
const typingLagMs = 25
const refusalsBeforeStop = 3

export interface FrameFocusGuard {
  pressed(): void
  focused(at: number): void
  holds(): boolean
  end(): void
}

interface Keyboard {
  readonly returned: Map<EventTarget, () => void>
  readonly entered: Set<() => void>
  holder: Element | null
}

const keyboards = new WeakMap<Document, Keyboard>()

function keyboardOf(document: Document): Keyboard {
  const known = keyboards.get(document)
  if (known) return known
  const made: Keyboard = { returned: new Map(), entered: new Set(), holder: null }
  keyboards.set(document, made)
  return made
}

export function giveKeyboardBack(element: HTMLElement) {
  const keyboard = keyboards.get(element.ownerDocument)
  const returned = keyboard?.returned.get(element)
  if (element.ownerDocument.activeElement === element) element.blur()
  element.focus({ preventScroll: true })
  if (keyboard && returned) keyboard.holder = element
  returned?.()
}

export function watchFramesEntered(document: Document, entered: () => void): () => void {
  const window = document.defaultView
  const keyboard = keyboardOf(document)
  const onBlur = () => {
    const active = document.activeElement
    if (active instanceof HTMLIFrameElement && !keyboard.returned.has(active)) entered()
  }
  keyboard.entered.add(entered)
  window?.addEventListener("blur", onBlur)
  return () => {
    keyboard.entered.delete(entered)
    window?.removeEventListener("blur", onBlur)
  }
}

export function guardFrameFocus(
  frame: HTMLIFrameElement,
  on: {
    readonly held: () => void
    readonly returned: () => void
    readonly keepsTaking: () => void
  },
): FrameFocusGuard {
  const document = frame.ownerDocument
  const window = document.defaultView
  const keyboard = keyboardOf(document)
  let tab: KeyboardEvent | undefined
  let typed = Number.NEGATIVE_INFINITY
  let refusals = 0
  let deciding: number | undefined
  let landing: number | undefined

  const land = () => {
    if (keyboard.holder === frame && document.activeElement !== frame)
      giveKeyboardBack(frame)
  }
  const accept = () => {
    window?.clearTimeout(deciding)
    window?.clearTimeout(landing)
    deciding = undefined
    landing = window?.setTimeout(land, messageLagMs)
    keyboard.holder = frame
    refusals = 0
    for (const entered of keyboard.entered) entered()
    on.held()
  }
  const refuse = () => {
    deciding = undefined
    if (keyboard.holder === frame) return
    refusals += 1
    const { holder } = keyboard
    if (holder instanceof HTMLElement && holder.isConnected) giveKeyboardBack(holder)
    if (document.activeElement === frame || document.activeElement === document.body) {
      frame.focus({ preventScroll: true })
      frame.blur()
    }
    if (refusals === refusalsBeforeStop) on.keepsTaking()
  }
  const settle = (at: number) => {
    if (keyboard.holder === frame) return
    if (
      tab &&
      !tab.defaultPrevented &&
      at - tab.timeStamp < tabMs &&
      document.activeElement === frame
    )
      return accept()
    deciding ??= window?.setTimeout(
      refuse,
      at - typed < typedMs ? typingLagMs : messageLagMs,
    )
  }
  const follow = () => {
    const active = document.activeElement
    if (active && keyboard.returned.has(active)) return
    keyboard.holder = active
    tab = undefined
  }
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Tab") tab = event
    else {
      forgetTab()
      typed = event.timeStamp
    }
  }
  const forgetTab = () => {
    tab = undefined
  }
  const onBlur = (event: FocusEvent) => {
    if (document.activeElement === frame) settle(event.timeStamp)
  }

  keyboard.returned.set(frame, on.returned)
  follow()
  document.addEventListener("keydown", onKey, true)
  document.addEventListener("pointerdown", forgetTab, true)
  document.addEventListener("focusin", follow, true)
  window?.addEventListener("focus", follow)
  window?.addEventListener("blur", onBlur)
  return {
    pressed: accept,
    focused: settle,
    holds: () => keyboard.holder === frame,
    end: () => {
      window?.clearTimeout(deciding)
      window?.clearTimeout(landing)
      keyboard.returned.delete(frame)
      if (keyboard.holder === frame) keyboard.holder = null
      document.removeEventListener("keydown", onKey, true)
      document.removeEventListener("pointerdown", forgetTab, true)
      document.removeEventListener("focusin", follow, true)
      window?.removeEventListener("focus", follow)
      window?.removeEventListener("blur", onBlur)
    },
  }
}
