import {
  chmodSync,
  linkSync,
  mkdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { join } from "node:path"

export const QUOKKA = "quokka"
export const QUOKKA_MODEL = "quokka-one"

export type CatalogAgent = {
  readonly name: string
  readonly program: string
  readonly arguments: readonly string[]
}

export type StandIn = {
  readonly control: string
  queueTurn(turn: unknown): Promise<void>
}

export function shellQuoted(value: string): string {
  return `'${value.replaceAll("'", `'"'"'`)}'`
}

export async function standInProgram(
  controlDir: string,
  program: string,
): Promise<StandIn> {
  const { ControlFile, mockAgent } = await import("@nessalabs/mock-agents")
  const control = join(controlDir, "..", "agents", `catalog-${program}`)
  mkdirSync(control, { recursive: true })
  const launched = mockAgent(QUOKKA, { control, assumeSignedIn: true })
  const [cli, , ...flags] = launched.args
  const programs = join(controlDir, "programs")
  mkdirSync(programs, { recursive: true })
  const path = join(programs, program)
  const script = [
    "#!/bin/sh",
    `exec ${[launched.command, cli].map(shellQuoted).join(" ")} "$@" ${flags.map(shellQuoted).join(" ")}`,
    "",
  ].join("\n")
  writeFileSync(`${path}.part`, script)
  chmodSync(`${path}.part`, 0o755)
  renameSync(`${path}.part`, path)
  return {
    control,
    async queueTurn(turn) {
      const next = join(control, ControlFile.NextTurn)
      const part = `${next}.${process.pid}.part`
      writeFileSync(part, `${JSON.stringify(turn)}\n`)
      try {
        linkSync(part, next)
      } finally {
        rmSync(part, { force: true })
      }
    },
  }
}

function entry(agent: CatalogAgent) {
  return {
    name: agent.name,
    kind: "standard-acp",
    displayName: "Quokka",
    program: agent.program,
    arguments: agent.arguments,
    harness: "Quokka ACP",
    catalogProvider: agent.name,
    defaultModel: QUOKKA_MODEL,
    signIn: { terminal: `${agent.program} sign-in` },
    offeredAtSetup: false,
    mark: null,
  }
}

function model(agent: CatalogAgent) {
  return {
    provider: agent.name,
    modelId: QUOKKA_MODEL,
    displayName: "Quokka One",
    input: { text: true, image: false, audio: false },
    output: { text: true, image: false, audio: false },
    toolUse: true,
    reasoning: null,
    fastMode: false,
    maxContextWindowTokens: 400000,
    maxOutputTokens: 32000,
    knowledgeCutoff: "2026-01",
    documentationUrl: "https://example.invalid/quokka-one",
  }
}

function rules(agent: CatalogAgent) {
  return {
    detection: {
      names: [agent.program],
      fallbackPaths: { macos: [], linux: [] },
      versionArguments: ["--version"],
      versionPattern: "([0-9]+\\.[0-9]+\\.[0-9]+)",
    },
    bands: [
      {
        adapter: "direct",
        minCliVersion: "1.0.0",
        maxTestedCliVersion: "1.0.0",
        enforceMaxTested: false,
        blockedCliVersions: [],
      },
    ],
    display: {
      installCommand: { macos: "quokka install", linux: "quokka install" },
      updateCommand: { macos: "quokka update", linux: "quokka update" },
    },
  }
}

export function publishCatalogAgents(
  controlDir: string,
  agents: readonly CatalogAgent[],
) {
  const path = join(controlDir, "catalog-agents.json")
  const layer = {
    agents: agents.map(entry),
    models: agents.map(model),
    runtimes: Object.fromEntries(agents.map((agent) => [agent.name, rules(agent)])),
  }
  writeFileSync(`${path}.part`, `${JSON.stringify(layer)}\n`)
  renameSync(`${path}.part`, path)
}
