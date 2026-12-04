export const placeholder = "P3-3"

export default async function costLimitLateUsageStep(_run, _step, failures) {
  failures.push("costLimitLateUsage: not built (thread P3-3a)")
}
