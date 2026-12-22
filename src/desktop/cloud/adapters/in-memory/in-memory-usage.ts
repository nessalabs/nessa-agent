import type { CloudPart, UsageSource } from "../../application/ports"
import type { CloudUsage } from "../../model/usage"
import { standIn, type StandInPorts } from "./stand-in"

export function inMemoryUsage(
  usage: () => CloudUsage,
  counted: readonly Pick<CloudPart<never>, "follow">[],
  ports: StandInPorts,
): UsageSource {
  const part = standIn<never>(ports, () => {})
  return {
    usage: () => part.answer(usage),
    follow: (changed) => {
      const stops = counted.map((each) => each.follow(changed))
      return () => stops.forEach((stop) => stop())
    },
  }
}
