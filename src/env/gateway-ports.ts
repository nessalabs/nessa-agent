import table from "../../protocol/defaults/gateway-ports.json"

export type Stage = keyof typeof table.stages

const stages: Readonly<Record<Stage, number>> = table.stages

function isStage(named: string): named is Stage {
  return Object.hasOwn(stages, named)
}

export function parseStage(value: string | undefined): Stage {
  const named = (value ?? "").trim()
  if (named === "") return "dev"
  if (!isStage(named))
    throw new Error(
      `NESSA_STAGE=${named} is not a stage. ` +
        `The server accepts exactly: ${Object.keys(stages).join(", ")}.`,
    )
  return named
}

export function gatewayPort(stage: Stage): number {
  if (!isStage(stage)) throw new Error(`No gateway port for stage ${stage}`)
  return stages[stage]
}

export function gatewayOrigin(stage: Stage): string {
  return `http://127.0.0.1:${gatewayPort(stage)}`
}
