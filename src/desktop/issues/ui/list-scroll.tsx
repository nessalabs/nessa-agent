import { useLayoutEffect, useRef, type ReactNode } from "react"

export function ListScroll({
  query,
  children,
}: {
  readonly query: string
  readonly children: ReactNode
}) {
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (box.current) box.current.scrollTop = 0
  }, [query])
  return (
    <div ref={box} className="project-chats-scroll desktop-slim-scroll">
      <div className="project-chats-in">{children}</div>
    </div>
  )
}
