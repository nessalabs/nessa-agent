import {
  following,
  NessaRpcError,
  type FollowOptions,
  type KeptPagesFollowed,
} from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import { FakeFollowGateway } from "../../../../packages/nessa-client/src/ports/follow-link-fake"
import { gatewayKeptPages, type KeepsPages } from "./kept-pages"

type Link = FakeFollowGateway<KeptPagesFollowed, unknown>

const tempo = {
  artifactId: "tempo",
  version: 1,
  title: "Tempo",
  digest: "sha256:one",
  size: 40,
}
const settled = () => new Promise<void>((resolve) => setTimeout(resolve))

function gateway() {
  const opens: Link[] = []
  const timing = { after: () => () => undefined, chance: () => 0 }
  const artifacts = {
    addKeptPage: vi.fn(async () => ({})),
    removeKeptPage: vi.fn(async () => ({})),
    followKeptPages: (options: FollowOptions = {}) => {
      const link: Link = new FakeFollowGateway()
      opens.push(link)
      return following(link, timing, options)
    },
  } satisfies KeepsPages["artifacts"]
  return { client: { artifacts }, opens }
}

it("shows each list the gateway tells, and nothing once it is left (CHATVIEW-026)", async () => {
  const { client, opens } = gateway()
  const show = vi.fn()
  const stop = gatewayKeptPages(() => client, settled).follow(show)
  await settled()
  opens[0]?.tell({ whole: true, change: { pages: [tempo] } })
  await settled()
  expect(show).toHaveBeenLastCalledWith([tempo])
  stop()
  opens[0]?.tell({ whole: true, change: { pages: [] } })
  await settled()
  expect(show).toHaveBeenCalledTimes(1)
})

it("follows once a gateway is there (CHATVIEW-026)", async () => {
  const { client, opens } = gateway()
  let here: typeof client | null = null
  const stop = gatewayKeptPages(() => here, settled).follow(vi.fn())
  await settled()
  expect(opens).toHaveLength(0)
  here = client
  await settled()
  await settled()
  expect(opens).toHaveLength(1)
  stop()
})

it.each([
  ["kept_page_limit_reached", "full"],
  ["artifact_not_found", "gone"],
  ["unavailable", "failed"],
])("answers %s with %s (CHATVIEW-027)", async (code, said) => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const { client } = gateway()
  client.artifacts.addKeptPage.mockRejectedValue(new NessaRpcError(code, "refused"))
  const source = gatewayKeptPages(() => client, settled)
  expect(await source.add(tempo)).toBe(said)
  expect(await source.remove("tempo")).toBe("done")
  expect(client.artifacts.removeKeptPage).toHaveBeenCalledWith({ artifactId: "tempo" })
  expect(await gatewayKeptPages(() => null, settled).add(tempo)).toBe("failed")
  vi.restoreAllMocks()
})
