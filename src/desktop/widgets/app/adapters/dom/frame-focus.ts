const recentMs = 500
const messageLagMs = 100
const typingLagMs = 25
const refusalsBeforeStop = 3

export interface FrameFocusGuard {
  pressed(at: number): void
  focused(at: number): void
  end(): void
}

export function guardFrameFocus(
  frame: HTMLIFrameElement,
  on: { readonly held: () => void; readonly keepsTaking: () => void },
): FrameFocusGuard {
  const document = frame.ownerDocument
  const window = document.defaultView
  let asked = Number.NEGATIVE_INFINITY
  let typed = Number.NEGATIVE_INFINITY
  let refused = Number.NEGATIVE_INFINITY
  let back = document.activeElement === frame ? null : document.activeElement
  let holds = false
  let refusals = 0
  let deciding: number | undefined

  const allowed = (at: number) => at - asked < recentMs
  const refuse = (at: number) => {
    refused = at
    refusals += 1
    if (back instanceof HTMLElement && back.isConnected)
      back.focus({ preventScroll: true })
    if (document.activeElement === frame) frame.blur()
    if (refusals === refusalsBeforeStop) on.keepsTaking()
  }
  const decide = (at: number) => {
    window?.clearTimeout(deciding)
    deciding = undefined
    if (document.activeElement !== frame || holds) return
    if (!allowed(at)) return refuse(at)
    holds = true
    refusals = 0
    on.held()
  }
  const settle = (at: number) => {
    if (document.activeElement !== frame) {
      holds = false
      return
    }
    if (holds) return
    if (allowed(at)) return decide(at)
    const wait = at - typed < recentMs ? typingLagMs : messageLagMs
    deciding ??= window?.setTimeout(() => decide(at), wait)
  }
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Tab") asked = event.timeStamp
    else {
      onElsewhere()
      typed = event.timeStamp
    }
  }
  const onElsewhere = () => {
    asked = Number.NEGATIVE_INFINITY
  }
  const onFocusIn = (event: FocusEvent) => {
    if (event.target === frame) return
    holds = false
    back = event.target instanceof Element ? event.target : null
  }
  const onBlur = (event: FocusEvent) => settle(event.timeStamp)

  document.addEventListener("keydown", onKey, true)
  document.addEventListener("pointerdown", onElsewhere, true)
  document.addEventListener("focusin", onFocusIn, true)
  window?.addEventListener("blur", onBlur)
  return {
    pressed: (at) => {
      if (holds && document.activeElement === frame) return on.held()
      asked = at
      if (at - refused < recentMs) frame.focus({ preventScroll: true })
      settle(at)
    },
    focused: settle,
    end: () => {
      window?.clearTimeout(deciding)
      document.removeEventListener("keydown", onKey, true)
      document.removeEventListener("pointerdown", onElsewhere, true)
      document.removeEventListener("focusin", onFocusIn, true)
      window?.removeEventListener("blur", onBlur)
    },
  }
}
