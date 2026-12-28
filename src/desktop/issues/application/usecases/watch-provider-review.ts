import type { ProviderBoard } from "@nessa/client/internal"
import type { IssuesGateway, IssuesTimers, ProviderOpen } from "../ports"

export function watchProviderReview(
  timers: IssuesTimers,
  gateway: () => IssuesGateway | undefined,
  project: string,
  board: ProviderBoard,
  open: ProviderOpen,
  withdraw: () => void,
): () => void {
  const snapshot = JSON.stringify(board)
  let stopped = false
  let cancel: () => void

  function stop() {
    stopped = true
    cancel()
  }

  function expire() {
    if (stopped) return
    stop()
    withdraw()
  }

  function schedule() {
    const deadline = timers.now() + 10000
    cancel = timers.after(5000, () => {
      if (stopped) return
      const remaining = deadline - timers.now()
      if (remaining <= 0) return expire()
      cancel = timers.after(remaining, expire)
      void check(deadline)
    })
  }

  async function check(deadline: number) {
    try {
      const current = await gateway()?.providerBoard?.(
        project,
        board.sourceRevision,
        false,
        open,
      )
      if (stopped) return
      if (timers.now() >= deadline || JSON.stringify(current) !== snapshot)
        return expire()
      cancel()
      schedule()
    } catch {
      expire()
    }
  }

  schedule()
  return stop
}
