import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { startFakeBoat } from "../enterprise/fake-boat.ts"
import { repoRoot } from "../src/capabilities.ts"
import { gatewayExecutable } from "../src/gateway-env.ts"
import { chosenAgents, WORKS_ON_A_NEW_MACHINE } from "./agents.ts"
import { boatMachines } from "./boat.ts"
import { boxesIn, endBox, prepareBoxCloud, setBoxes } from "./boxes.ts"
import { GITHUB_EVENTS, pretendGithub, type GithubEvent } from "./github.ts"
import { json, listens, objectOf, type Answer } from "./http.ts"
import { LAMBDA_KEY, lambdaCloud } from "./lambda.ts"
import { PretendMachines } from "./machines.ts"
import { MODAL_KEY, modalCloud } from "./modal.ts"
import { pricesWith, wouldHaveCost, type PriceList } from "./prices.ts"
import { modalProgram, sshProgram, withIp } from "./programs.ts"
import { settingsIn, type OutsideSettings } from "./settings.ts"
import { pretendVoice, VOICE_KEY, type ToolCall } from "./voice.ts"

export const SERVICES = ["github", "boat", "modal", "lambda", "prices", "voice"] as const
export type Service = (typeof SERVICES)[number]

export type OutsidePlan = {
  readonly folder: string
  readonly settings: string
  readonly gatewayData: string
  readonly realAgents: boolean
  readonly website: string
  readonly control: number
  readonly ports: Readonly<Record<Service, number>>
  readonly addresses: Readonly<Record<Service, string>>
}

export type OutsideEnvironment = {
  readonly gateway: Readonly<Record<string, string>>
  readonly website: Readonly<Record<string, string>>
}

function toolIn(wanted: unknown): ToolCall | undefined {
  if (typeof wanted !== "object" || wanted === null) return undefined
  const { name, arguments: given = {} } = wanted as Partial<ToolCall>
  return { name: String(name), arguments: given }
}

const SIGN_IN_SECONDS = 3600
const LOOK_EVERY_MS = 300
const PRICES = join(repoRoot, "crates/nessa-compute/prices.json")

export async function startOutside(plan: OutsidePlan, nowMs: () => number) {
  const { folder, ports, addresses } = plan
  mkdirSync(folder, { recursive: true, mode: 0o700 })
  const settings = settingsIn(plan.settings)
  const machines = new PretendMachines(
    join(folder, "machines"),
    nowMs,
    () => settings().machines,
  )
  const released = JSON.parse(readFileSync(PRICES, "utf8")) as PriceList
  const prices = () => pricesWith(released, settings().prices)

  const agents = await chosenAgents({
    folder: join(folder, "agents"),
    gatewayData: plan.gatewayData,
    real: plan.realAgents,
  })
  const github = await pretendGithub({
    port: ports.github,
    address: addresses.github,
    website: plan.website,
    folder,
  })
  const boat = await startFakeBoat({
    port: ports.boat,
    address: addresses.boat,
    expiresIn: SIGN_IN_SECONDS,
    wallNow: nowMs,
    signedIn: boatMachines(machines),
  })
  const modal = await listens(ports.modal, modalCloud(machines))
  const lambda = await listens(ports.lambda, lambdaCloud(machines, prices))
  const priceList = await listens(ports.prices, () => json(200, prices()))
  const voice = await pretendVoice(ports.voice, nowMs)

  const voiceFile = join(folder, "voice.json")
  const voiceAddress = withIp(addresses.voice)
  writeFileSync(
    voiceFile,
    JSON.stringify({
      apiBase: voiceAddress,
      callUrl: voiceAddress.replace(/^http/, "ws"),
      transport: "scripted",
    }),
  )
  const boxes = join(folder, "boxes")
  const standIns = {
    NESSA_GITHUB_APP: github.app(join(folder, "github.json")),
    NESSA_BOAT_APP: boat.app(join(folder, "boat.json")),
    NESSA_VOICE_REALTIME: voiceFile,
    NESSA_COMPUTE_LAMBDA_API: `${addresses.lambda}/api/v1`,
    NESSA_COMPUTE_MODAL_NODE: modalProgram(folder, addresses.modal),
    NESSA_COMPUTE_PRICES_URL: `${addresses.prices}/prices.json`,
    NESSA_SSH_PROGRAM: sshProgram(folder, addresses.lambda),
  }
  prepareBoxCloud({
    root: boxes,
    nessa: gatewayExecutable(undefined, process.env, repoRoot),
    agentsOf: plan.realAgents ? undefined : join(plan.gatewayData, "dev"),
    environment: standIns,
  })
  let boxesSet: OutsideSettings | undefined
  const setTheBoxes = () => {
    if (settings() === boxesSet) return
    boxesSet = settings()
    setBoxes(boxes, boxesSet)
  }
  setTheBoxes()
  const looking = setInterval(setTheBoxes, LOOK_EVERY_MS)
  const environment: OutsideEnvironment = {
    gateway: {
      ...standIns,
      NESSA_CLOUD_BOX_HOST: boxes,
      GIT_CEILING_DIRECTORIES: plan.gatewayData,
    },
    website: github.website,
  }
  const environmentFile = join(folder, "environment.json")
  writeFileSync(`${environmentFile}.new`, JSON.stringify(environment, null, 2), {
    mode: 0o600,
  })
  renameSync(`${environmentFile}.new`, environmentFile)

  const state = () => ({
    keys: {
      modal: `${MODAL_KEY.id}, ${MODAL_KEY.secret}`,
      lambda: LAMBDA_KEY,
      voice: VOICE_KEY,
    },
    machines: [
      ...machines.running().map((machine) => ({
        id: machine.id,
        cloud: machine.cloud,
        shape: machine.shape,
        name: machine.name,
        state: machines.state(machine),
        madeAtMs: machine.madeAtMs,
      })),
      ...boxesIn(boxes).map(({ id, state, madeAtMs }) => ({
        id,
        cloud: "boat",
        shape: "box",
        name: "A machine for agents",
        state,
        madeAtMs,
      })),
    ],
    made: machines.all().length,
    wouldHaveCost: wouldHaveCost(machines.all(), prices(), nowMs()),
    calls: voice.calls(),
    agents: [...agents.keys()],
    events: GITHUB_EVENTS,
  })

  const act = async (body: string): Promise<Answer> => {
    const wanted = objectOf(body)
    switch (wanted.do) {
      case "github-event":
        if (!GITHUB_EVENTS.includes(wanted.event as GithubEvent)) break
        return json(200, await github.sends(wanted.event as GithubEvent))
      case "refuse-boat-sign-in":
        boat.deny()
        return json(200, {})
      case "say":
        return json(200, { calls: voice.says(String(wanted.words), toolIn(wanted.tool)) })
      case "stop-machine": {
        if (boxesIn(boxes).some(({ id }) => id === wanted.id)) {
          endBox(boxes, String(wanted.id))
          return json(200, {})
        }
        const machine = machines.running().find(({ id }) => id === wanted.id)
        if (machine === undefined) break
        machines.stop(machine.cloud, machine.id)
        return json(200, {})
      }
      case "next-turn": {
        const agent = agents.get(String(wanted.agent))
        if (agent === undefined || !Array.isArray(wanted.steps)) break
        await agent.queueTurn({ steps: wanted.steps as readonly object[] })
        return json(200, {})
      }
      case "next-turn-on-a-new-machine": {
        const agent = agents.get(String(wanted.agent))
        if (agent === undefined) break
        await agent.queueTurn({ steps: WORKS_ON_A_NEW_MACHINE })
        return json(200, {})
      }
    }
    return json(400, { error: "The stand-ins cannot do that" })
  }

  const control = await listens(plan.control, ({ method, url, body }) => {
    switch (`${method} ${url.pathname}`) {
      case "GET /health":
        return json(200, { ok: true })
      case "GET /state":
        setTheBoxes()
        return json(200, state())
      case "POST /do":
        return act(body)
      default:
        return json(404, {})
    }
  })

  return {
    environment,
    says: voice.says,
    async close() {
      clearInterval(looking)
      machines.endAll()
      for (const { id } of boxesIn(boxes)) endBox(boxes, id)
      voice.close()
      for (const server of [control, modal, lambda, priceList]) {
        server.closeAllConnections()
        server.close()
      }
      await Promise.all([github.close(), boat.close()])
    },
  }
}
