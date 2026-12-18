import { useLayoutEffect, useRef, type ComponentType } from "react"

export function TitlebarExtra({ view: View }: { view: ComponentType }) {
  const slot = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const element = slot.current
    const window = element?.closest<HTMLElement>(".workspace-window")
    if (!element || !window) return
    const write = () => {
      window.style.setProperty("--workspace-titlebar-extra", `${element.offsetWidth}px`)
      window.toggleAttribute("data-titlebar-extra", element.offsetWidth > 0)
    }
    write()
    const observer = new ResizeObserver(write)
    observer.observe(element)
    return () => {
      observer.disconnect()
      window.style.removeProperty("--workspace-titlebar-extra")
      window.removeAttribute("data-titlebar-extra")
    }
  }, [])
  return (
    <div ref={slot} className="workspace-titlebar-extra">
      <View />
    </div>
  )
}
