import type {
  ClientGroups,
  SessionWorktreeSetup,
  SessionWorktreeSetupCause,
  SessionWorktreeSetupOutcome,
} from "@nessa/client/internal"
import type { SetupSource } from "../../application/ports"
import type { ChatIds } from "../../model/chat-place"
import type { ChatSetup, SetupAnswer, SetupTrouble } from "../../model/chat-setup"

export type SetupCalls = {
  readonly sessions: Pick<
    ClientGroups["sessions"],
    "getSetup" | "answerSetup" | "retrySetup" | "closeSetup"
  >
}

const troubles: Record<SessionWorktreeSetupCause, SetupTrouble> = {
  tool_missing: "tool-missing",
  lock_file_old: "lock-file-old",
  no_network: "no-network",
  disk_full: "disk-full",
  took_too_long: "took-too-long",
  nessa_stopped: "nessa-stopped",
  unknown: "unknown",
}

const answers: Record<SessionWorktreeSetupOutcome, SetupAnswer> = {
  done: "done",
  nothing_to_ask: "changed-meanwhile",
  other_commands: "changed-meanwhile",
  not_failed: "changed-meanwhile",
  turned_off: "turned-off",
}

function shown({ state, commands, step, cause, said }: SessionWorktreeSetup): ChatSetup {
  if (state !== "failed") return { state, commands }
  return {
    state,
    commands,
    at: step ?? 0,
    trouble: troubles[cause ?? "unknown"],
    said: said ?? "",
  }
}

export function setupGateway(
  connected: (gatewayId: string) => Promise<SetupCalls>,
  { runsOn }: Pick<ChatIds, "runsOn">,
  newId: () => string,
): SetupSource {
  const reach = async (id: string) => {
    const { gatewayId, rawId } = runsOn(id)
    return { sessions: (await connected(gatewayId)).sessions, sessionId: rawId }
  }
  return {
    async read(id) {
      const { sessions, sessionId } = await reach(id)
      const { setup } = await sessions.getSetup({ sessionId })
      return setup ? shown(setup) : null
    },
    async step(id, step) {
      try {
        const { sessions, sessionId } = await reach(id)
        const asked = { sessionId, requestId: newId() }
        const { outcome } = await (step.kind === "answer"
          ? sessions.answerSetup({
              ...asked,
              commands: [...step.commands],
              allows: step.allows,
            })
          : step.kind === "again"
            ? sessions.retrySetup(asked)
            : sessions.closeSetup(asked))
        return answers[outcome]
      } catch (error) {
        console.warn("A chat's setup was not changed as asked", error)
        return "not-taken"
      }
    },
  }
}
