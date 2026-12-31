import { expect, it } from "vitest"
import { panelPullPlace } from "./pull-place"

it("keeps a card's place while the panel connects again (CHATVIEW-034)", async () => {
  type Client = NonNullable<ReturnType<Parameters<typeof panelPullPlace>[0]>>
  const on = (gatewayId: string) => ({ productSession: { gatewayId } }) as Client
  let client: Client | null = null
  const placeOf = panelPullPlace(() => client)
  expect(placeOf("s1").gateway).toBe("none")
  client = on("g1")
  expect(placeOf("s1").gateway).toBe("g1")
  client = null
  expect(placeOf("s1").gateway).toBe("g1")
  await expect(
    placeOf("s1").read({ repository: "nessalabs/nessa-agent", number: 3 }),
  ).rejects.toThrow("not connected")
  client = on("g2")
  expect(placeOf("s1").gateway).toBe("g2")
})
