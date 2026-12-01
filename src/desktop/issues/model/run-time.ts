export function runTime(elapsedMs: number): string {
  const seconds = Math.max(0, Math.floor(elapsedMs / 1000))
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor((seconds % 3600) / 60)
  if (hours > 0) return `${hours}h ${String(minutes).padStart(2, "0")}m`
  return `${minutes}m ${String(seconds % 60).padStart(2, "0")}s`
}

export function planShare(plan: { completed: number; total: number }): number {
  return plan.total > 0 ? plan.completed / plan.total : 0
}
