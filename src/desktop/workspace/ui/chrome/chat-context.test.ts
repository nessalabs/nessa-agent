import { describe, expect, it } from "vitest"
import { folderName } from "../../model/folder-name"
import { publishedKeys, tokens } from "./chat-context"

describe("Chat context's words", () => {
  it("names a folder by the last part of its path", () => {
    expect(folderName("/Users/me/Documents/NessaLabs/nessa-agent")).toBe("nessa-agent")
    expect(folderName("C:\\\\code\\\\nessa-agent\\\\")).toBe("nessa-agent")
    expect(folderName("/")).toBe("/")
  })

  it("says a token count as people do", () => {
    expect(tokens(950)).toBe("950")
    expect(tokens(200_000)).toBe("200K")
    expect(tokens(1_000_000)).toBe("1M")
    expect(tokens(1_500_000)).toBe("1.5M")
  })

  it("lists each artifact once, its newest record, under a key no window of records moves", () => {
    const plan = { artifactId: "a1", name: "plan.md", digest: "sha256:a" }
    const again = { artifactId: "a1", name: "plan.md", digest: "sha256:c" }
    const shot = { artifactId: "a2", name: "shot.png", digest: "sha256:b" }
    const keyed = publishedKeys([again, plan, shot])
    expect(keyed.map(({ key }) => key)).toEqual(["a1", "a2"])
    expect(keyed[0]?.file).toBe(again)
    const versions = Array.from({ length: 65 }, (_, n) => ({
      artifactId: "a3",
      name: "report.md",
      digest: `sha256:${n}`,
    }))
    expect(publishedKeys(versions.slice(0, 64))).toEqual([
      { file: versions[0], key: "a3" },
    ])
    expect(publishedKeys(versions.slice(1))).toEqual([{ file: versions[1], key: "a3" }])
  })

  it("gives a name published again after it was deleted a key of its own", () => {
    const deleted = { artifactId: "a1", name: "plan.md" }
    const again = { artifactId: "a9", name: "plan.md" }
    expect(publishedKeys([again]).map(({ key }) => key)).not.toEqual(
      publishedKeys([deleted]).map(({ key }) => key),
    )
  })
})
