import { describe, expect, it } from "vitest"
import { sharedBoard, sharedBoardOf } from "./board-key"

describe("board keys", () => {
  it("names another owner's board on a gateway and reads it back", () => {
    for (const owner of [
      { kind: "person", id: "p1" },
      { kind: "group", id: "team:a@b" },
    ] as const)
      for (const gatewayId of ["local", "gw-2"]) {
        const key = sharedBoard(owner, gatewayId)
        expect(sharedBoardOf(key)).toEqual({ owner, gatewayId })
        for (const project of ["chan_1", "a#b@c:d"])
          expect(sharedBoardOf(sharedBoard(owner, gatewayId, project))).toEqual({
            owner,
            gatewayId,
            project,
          })
      }
  })

  it("reads a project's own board as no other owner", () => {
    expect(sharedBoardOf("default")).toBeUndefined()
    expect(sharedBoardOf("gw:remote:c1")).toBeUndefined()
    expect(sharedBoardOf("shared:robot:x@local")).toBeUndefined()
  })
})
