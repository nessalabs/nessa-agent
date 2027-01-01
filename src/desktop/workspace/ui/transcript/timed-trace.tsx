import { ToolTrace, type ToolTraceProps } from "@nessa-ui/react/tool-trace"
import { useNow } from "../../../../clock"

const tickMs = 250

export function TimedTrace(props: Omit<ToolTraceProps, "now">) {
  const running = props.status === "running"
  const now = useNow(tickMs, running)
  return <ToolTrace {...props} {...(running ? { now } : {})} />
}
