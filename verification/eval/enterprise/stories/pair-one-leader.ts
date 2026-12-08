import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"

type Replica = {
  readonly slot: string
  readonly role: string
}

export default story(
  {
    rule: "EVALWORLD-017",
    scenario: "one-leader",
    needs: ["world.pair", "records.read"],
    world: { gateway: gateway.pair() },
  },
  async ({ world, abort }) => {
    const rows = await waitFor(
      () => world.records.read<Replica>("pair.replicas"),
      (read) =>
        read.length === 2 &&
        read.filter((row) => row.value.role === "leader").length === 1 &&
        read.every((row) => row.value.role !== "unknown"),
      abort,
      "one of the two replicas to lead",
    )
    assert.equal(rows.filter((row) => row.value.role === "leader").length, 1)
  },
)
