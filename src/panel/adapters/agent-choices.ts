import type { AgentsListResult, WindowClient } from "@nessa/client/internal"

export type FollowsAgents = { readonly agents: Pick<WindowClient["agents"], "follow"> }

/** What the panel's pickers offer: the gateway's agent catalog, and the agent
 * setup chose, when somebody has. */
export type ConversationChoices = {
  catalog: AgentsListResult
  chosenAgent: string | undefined
}

/**
 * Hold the choices while the panel shows them: `show` is told the choices as
 * they are now, and again each time the catalog changes. Answers the stop,
 * after which `show` is told nothing more.
 */
export type FollowConversationChoices = (
  show: (choices: ConversationChoices) => void,
) => () => void

export function followAgentChoices(
  client: () => FollowsAgents | null,
  retry: () => Promise<void>,
  /** The agent setup chose, asked again for each catalog until somebody has
   * chosen. */
  chosenAgent: () => Promise<string | undefined>,
  /** Tells the listener when setup recorded a choice — a replay can finish on
   * another agent while the panel runs, with no new catalog to carry it — and
   * answers the way to stop listening. */
  setupRecorded: (listener: () => void) => () => void = () => () => undefined,
): FollowConversationChoices {
  return (show) => {
    const stopped = new AbortController()
    const { signal } = stopped
    let shown: AgentsListResult | undefined
    let newest = 0
    const choose = (catalog: AgentsListResult) => {
      const order = ++newest
      void chosenAgent().then(
        (agent) => {
          if (signal.aborted || order !== newest) return
          shown = catalog
          show({ catalog, chosenAgent: agent })
        },
        () => undefined,
      )
    }
    const follow = async (): Promise<void> => {
      while (!signal.aborted) {
        try {
          const agents = client()?.agents.follow({ signal })
          if (agents)
            for await (const { changes } of agents) changes.slice(-1).forEach(choose)
        } catch (error) {
          console.warn("The gateway's agents are not followed; trying again", error)
        }
        if (!signal.aborted) await retry()
      }
    }
    const unlisten = setupRecorded(() => {
      if (!signal.aborted && shown) choose(shown)
    })
    void follow()
    return () => {
      stopped.abort()
      unlisten()
    }
  }
}
