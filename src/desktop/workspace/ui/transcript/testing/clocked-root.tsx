import { createRoot, type Root } from "react-dom/client"
import { ClockProvider } from "../../../../../clock"

const still = () => 0

export function clockedRoot(host: HTMLElement, now: () => number = still): Root {
  const root = createRoot(host)
  return {
    render: (children) =>
      root.render(
        <ClockProvider now={now} elapsed={now}>
          {children}
        </ClockProvider>,
      ),
    unmount: () => root.unmount(),
  }
}
