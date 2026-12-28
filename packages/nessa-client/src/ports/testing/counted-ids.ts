import type { Ids } from "../ids.js"

export function countedIds(): Ids {
  let requests = 0
  let runs = 0
  return {
    requestId: () => `request-${++requests}`,
    runId: () => `run-${++runs}`,
  }
}
