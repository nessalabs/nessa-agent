import {
  Suspense,
  useCallback,
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import { previewPane } from "../../host/window"
import { SurfaceBoundary } from "../lazy/lazy-surface"
import { quoteCardSurface } from "../ui/composer-quotes"
import { NoticeBar } from "./browser-notices"
import type { ElementTarget } from "./element-target"
import { elementPassage, pageComponentOf, pickedElementOf } from "./model/page-element"
import {
  marksKept,
  notPointing,
  pickEdited,
  stepPointing,
  type Pointing,
} from "./model/pointing"
import "./pointing.css"

const lookMs = 500
const noElements: ElementTarget["elements"] = []

export interface PointedPage {
  key(): string | null
  settled(): boolean
  generation(): number
}

export interface PointingControls {
  readonly on: boolean
  readonly notice: ReactNode
  readonly card: ReactNode
  toggle(): void
  look(): void
  moved(): void
  escape(): boolean
}

export function usePointing(
  region: RefObject<HTMLElement | null>,
  page: PointedPage,
  active: boolean,
  target: ElementTarget | undefined,
): PointingControls {
  const [state, step] = useReducer(stepPointing, notPointing)
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const now = useRef<{ state: Pointing; target: ElementTarget | undefined }>({
    state,
    target,
  })
  const uncommitted = useRef<{ mark: string; add: ElementTarget["add"] } | null>(null)
  useLayoutEffect(() => {
    now.current = { state, target }
    const picked = uncommitted.current
    if (
      picked &&
      (state.kind === "off" ||
        target?.add !== picked.add ||
        marksKept(state, target.elements).includes(picked.mark))
    )
      uncommitted.current = null
  }, [state, target])
  const on = state.kind === "on" && active && target !== undefined
  const attempts = useRef(0)
  const wanted = useRef(false)
  const taken = useRef<string | null>(null)
  const looking = useRef<{ again: boolean } | null>(null)

  const take = useCallback(
    async (key: string) => {
      const { state, target } = now.current
      if (!wanted.current || state.kind === "off" || !target || uncommitted.current)
        return
      if (pickEdited(state, target.elements)) return
      const { attempt } = state
      const generation = page.generation()
      const ask = {
        kind: "point",
        on: true,
        keep: marksKept(state, target.elements),
        taken: taken.current,
      } as const
      const seen = await previewPane(key, ask)
      const picked = pickedElementOf(seen?.pointed?.element)
      if (!seen || !picked || picked.mark === taken.current) return
      const pictured = await previewPane(key, { kind: "snapshot", full: true }).catch(
        () => null,
      )
      const held = wanted.current ? await previewPane(key, ask) : null
      taken.current = picked.mark
      const still = now.current
      if (
        pickedElementOf(held?.pointed?.element)?.mark !== picked.mark ||
        held?.url !== seen.url ||
        page.key() !== key ||
        page.generation() !== generation ||
        still.state.kind === "off" ||
        still.state.attempt !== attempt ||
        (pictured && pictured.url !== seen.url) ||
        still.target?.add !== target.add
      )
        return
      const added = still.target.add(
        elementPassage(
          picked,
          pageComponentOf(held?.pointed?.component ?? seen.pointed?.component),
          seen.url,
        ),
        pictureFile(pictured?.snapshot),
      )
      if (!added.added) return step({ kind: "said", attempt, message: added.message })
      uncommitted.current = { mark: picked.mark, add: target.add }
      void previewPane(key, { kind: "yield" }).catch(() => undefined)
      const { mark, x, y } = picked
      step({ kind: "picked", attempt, pick: { mark, quoteId: added.quoteId, x, y } })
    },
    [page],
  )
  const look = useCallback(async () => {
    if (looking.current) {
      looking.current.again = true
      return
    }
    const turn = { again: true }
    looking.current = turn
    try {
      while (turn.again) {
        turn.again = false
        const key = page.key()
        if (key && page.settled()) await take(key).catch(() => undefined)
      }
    } finally {
      looking.current = null
    }
  }, [page, take])

  const elements = target?.elements ?? noElements
  const edited = pickEdited(state, elements)
  const passage = elements.find(({ id }) => id === edited?.quoteId)
  const marks = JSON.stringify([edited?.mark, marksKept(state, elements)])
  useEffect(() => {
    wanted.current = on
    return () => {
      wanted.current = false
    }
  }, [on])
  useEffect(() => {
    if (on) void look()
  }, [look, marks, on])
  useEffect(() => {
    if (!on) return
    const timer = setInterval(() => void look(), lookMs)
    const keys = new Set<string>()
    const remember = () => {
      const key = page.key()
      if (key) keys.add(key)
    }
    remember()
    return () => {
      clearInterval(timer)
      remember()
      for (const key of keys)
        void previewPane(key, { kind: "point", on: false, keep: [], taken: null }).catch(
          () => undefined,
        )
    }
  }, [look, on, page])
  useEffect(() => {
    if (!on && state.kind === "on") step({ kind: "stopped" })
  }, [on, state.kind])

  const close = useCallback((quoteId: string) => step({ kind: "edited", quoteId }), [])
  const escape = useCallback(() => {
    const { state, target } = now.current
    if (state.kind === "off") return false
    const edited = pickEdited(state, target?.elements ?? noElements)
    step(edited ? { kind: "edited", quoteId: edited.quoteId } : { kind: "stopped" })
    return true
  }, [])
  useEffect(() => {
    if (!on) return
    const keyed = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing || event.keyCode === 229) return
      if (document.querySelector('[role="menu"][data-state="open"]')) return
      const at = event.target
      const browser = region.current
      if (!(at instanceof Node && browser)) return
      if (!browser.contains(at) && !at.contains(browser)) return
      if (at instanceof Element && at.closest(".browser-address-box input")) return
      event.preventDefault()
      event.stopPropagation()
      escape()
    }
    window.addEventListener("keydown", keyed, true)
    return () => window.removeEventListener("keydown", keyed, true)
  }, [escape, on, region])

  const notice =
    on && state.said ? (
      <NoticeBar icon="pickElement" onClose={() => step({ kind: "heard" })}>
        {state.said}
      </NoticeBar>
    ) : null
  const card =
    on && target && edited && passage ? (
      <>
        <span
          key={edited.quoteId}
          ref={setAnchor}
          aria-hidden="true"
          className="workspace-browser-pointed"
          style={{ left: `${edited.x * 100}%`, top: `${edited.y * 100}%` }}
        />
        {anchor ? (
          <SurfaceBoundary place="overlay" onClose={() => close(edited.quoteId)}>
            <Suspense fallback={null}>
              <quoteCardSurface.Surface
                key={edited.quoteId}
                passage={passage}
                anchor={anchor}
                isNew
                onClose={() => close(edited.quoteId)}
                onEdit={(comment) => target.edit(edited.quoteId, comment)}
                onRemove={() => {
                  target.remove(edited.quoteId)
                  close(edited.quoteId)
                }}
              />
            </Suspense>
          </SurfaceBoundary>
        ) : null}
      </>
    ) : null
  return {
    on,
    notice,
    card,
    toggle: () =>
      step(
        on ? { kind: "stopped" } : { kind: "started", attempt: (attempts.current += 1) },
      ),
    look: () => {
      if (on) void look()
    },
    moved: () => step({ kind: "moved" }),
    escape,
  }
}

function pictureFile(url: string | null | undefined): File | null {
  const read = /^data:(image\/(?:png|jpeg));base64,(.+)$/.exec(url ?? "")
  if (!read) return null
  const bytes = Uint8Array.from(atob(read[2]), (char) => char.charCodeAt(0))
  const type = read[1]
  return new File([bytes], `Page element.${type === "image/png" ? "png" : "jpg"}`, {
    type,
  })
}
