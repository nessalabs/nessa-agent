import type { UsageSource } from "../../application/ports"
import type { CloudUsage } from "../../model/usage"
import { standIn, type StandInPorts } from "./stand-in"

export function inMemoryUsage(usage: () => CloudUsage, ports: StandInPorts): UsageSource {
  const part = standIn<never>(ports, () => {})
  return { usage: () => part.answer(usage), follow: part.follow }
}
