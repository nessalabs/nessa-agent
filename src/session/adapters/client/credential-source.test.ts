import { beforeEach, expect, it, vi } from "vitest"
import { isRetryableConnectionError } from "@nessa/client/internal"
import { HostRefusalError } from "../../../host/startup-refusals"

const host = vi.hoisted(() => ({
  hasNativeHost: vi.fn(() => true),
  loadAssignedGatewayEndpoint: vi.fn(),
  loadAssignedSurfaceCredential: vi.fn(),
}))

vi.mock("../../../host", () => host)

import { nativeCredentialSource, nativeGatewayEndpointSource } from "./credential-source"

beforeEach(() => vi.clearAllMocks())

it.each([
  ["prod", 7420],
  ["dev", 7421],
  ["ci", 7420],
  ["alpha", 7420],
] as const)(
  "retains the native %s stage address when no publication is available",
  async (stage, port) => {
    host.loadAssignedGatewayEndpoint.mockResolvedValue(undefined)
    await expect(nativeGatewayEndpointSource()?.load({ stage })).resolves.toBe(
      `ws://127.0.0.1:${port}`,
    )
  },
)

it("uses a verified native publication instead of the stage address", async () => {
  host.loadAssignedGatewayEndpoint.mockResolvedValue("ws://127.0.0.1:9137")
  await expect(nativeGatewayEndpointSource()?.load({ stage: "prod" })).resolves.toBe(
    "ws://127.0.0.1:9137",
  )
})

it("binds native credential release to the endpoint selected for this attempt", async () => {
  host.loadAssignedSurfaceCredential.mockResolvedValue("private")

  await expect(
    nativeCredentialSource()?.load({
      stage: "prod",
      url: "ws://127.0.0.1:42177",
      clientId: "nessa-panel",
    }),
  ).resolves.toBe("private")

  expect(host.loadAssignedSurfaceCredential).toHaveBeenCalledWith(
    "prod",
    "ws://127.0.0.1:42177",
  )
})

it.each([
  ["not-listening", true],
  ["not-ready", false],
  ["not-provisioned", false],
] as const)(
  "spec GWSTART-006: a gateway the host reports as %s is worth another try: %s",
  async (reason, retried) => {
    const refusal = new HostRefusalError(reason)
    host.loadAssignedGatewayEndpoint.mockRejectedValue(refusal)
    host.loadAssignedSurfaceCredential.mockRejectedValue(refusal)
    for (const asked of [
      nativeGatewayEndpointSource()?.load({ stage: "prod" }),
      nativeCredentialSource()?.load({
        stage: "prod",
        url: "ws://127.0.0.1:7420",
        clientId: "nessa-panel",
      }),
    ]) {
      const error = await asked?.then(
        () => undefined,
        (caught: unknown) => caught,
      )
      expect(isRetryableConnectionError(error)).toBe(retried)
      if (!retried) expect(error).toBe(refusal)
    }
  },
)
