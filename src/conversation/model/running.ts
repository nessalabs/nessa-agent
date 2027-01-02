import type { AssistantTurn } from "./types"

export const isRunningTurn = ({ status }: Pick<AssistantTurn, "status">): boolean =>
  status === undefined || status === "queued" || status === "running"
