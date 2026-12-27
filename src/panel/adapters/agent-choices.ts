import type { AgentsListResult, WindowClient } from "@nessa/client/internal"

export type FollowsAgents = { readonly agents: Pick<WindowClient["agents"], "follow"> }

export type ConversationChoices = {
  catalog: AgentsListResult
  chosenAgent: string | undefined
}

export type FollowConversationChoices = (
  show: (choices: ConversationChoices) => void,
) => () => void

export function followAgentChoices(
  client: () => FollowsAgents | null,
  retry: () => Promise<void>,
  chosenAgent: () => Promise<string | undefined>,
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
