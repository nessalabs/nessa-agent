import {
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useLayoutEffect,
  useState,
} from "react"
import { fitWidth, shownWidth, tabWidth } from "../model/tab-width"

export function useTabWidth(
  strip: RefObject<HTMLDivElement | null>,
  count: number,
  held: number | null = null,
): number {
  return shownWidth(fitWidth(useRoom(strip), count), held)
}

export function ProjectTabList({
  strip,
  list,
  name,
  ids,
  front,
  width,
  onChoose,
  before,
  after,
  children,
}: {
  strip: RefObject<HTMLDivElement | null>
  list: RefObject<HTMLDivElement | null>
  name: string
  ids: readonly string[]
  front: string
  width: number
  onChoose: (tab: string) => void
  before?: ReactNode
  after?: ReactNode
  children: ReactNode
}) {
  useLayoutEffect(() => {
    list.current
      ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest", inline: "nearest" })
  }, [list, front, ids.length])
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (
      !(event.target instanceof HTMLElement) ||
      event.target.getAttribute("role") !== "tab"
    )
      return
    const at = ids.indexOf(front)
    const next =
      event.key === "ArrowRight"
        ? ids[(at + 1) % ids.length]
        : event.key === "ArrowLeft"
          ? ids[(at + ids.length - 1) % ids.length]
          : event.key === "Home"
            ? ids[0]
            : event.key === "End"
              ? ids[ids.length - 1]
              : undefined
    if (next === undefined) return
    event.preventDefault()
    const tabs = event.currentTarget
    onChoose(next)
    requestAnimationFrame(() =>
      tabs.querySelector<HTMLElement>(`[data-tab="${CSS.escape(next)}"]`)?.focus(),
    )
  }
  return (
    <div ref={strip} className="project-tabs">
      {before}
      <div
        ref={list}
        className="project-tabs-list"
        data-flip="region"
        data-flip-id="project-tabs"
        style={{ "--project-tab-width": `${width}px` } as CSSProperties}
        role="tablist"
        aria-label={name}
        onKeyDown={onKeyDown}
      >
        {children}
      </div>
      {after}
    </div>
  )
}

function reserved(child: HTMLElement): number {
  if (child.classList.contains("project-tabs-space"))
    return parseFloat(getComputedStyle(child).minWidth) || 0
  return child.offsetWidth
}

function useRoom(strip: RefObject<HTMLDivElement | null>): number {
  const [room, setRoom] = useState<number>(tabWidth.widest * 4)
  useLayoutEffect(() => {
    const node = strip.current
    if (!node) return
    const measure = () => {
      const style = getComputedStyle(node)
      const taken = [...node.children]
        .filter((child) => !child.classList.contains("project-tabs-list"))
        .reduce((sum, child) => sum + reserved(child as HTMLElement), 0)
      setRoom(
        node.clientWidth -
          parseFloat(style.paddingLeft) -
          parseFloat(style.paddingRight) -
          taken -
          parseFloat(style.columnGap || "0") * 2 -
          tabWidth.spare,
      )
    }
    measure()
    const watch = new ResizeObserver(measure)
    watch.observe(node)
    return () => watch.disconnect()
  }, [strip])
  return room
}
