import { Refusal, type ProjectTools } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { gatewayTools, type ToolsClient } from "./tools-gateway"

it("[PROJTOOLS-003|test|a-project-of-someone-else] has the person's usual ways in a project that isn't theirs", async () => {
  const asked: unknown[] = []
  const usual = { suggestions: true } as ProjectTools
  const refusal = (code: string) =>
    new Refusal("projectTools.get", code, "no", { message: code, listed: true })
  const tools = (code: string) =>
    gatewayTools(async () => ({
      projects: {
        getProjectTool: async (params: { projectId?: string }) => {
          asked.push(params)
          if (params.projectId !== undefined) throw refusal(code)
          return usual
        },
      } as unknown as ToolsClient["projects"],
    }))
  const place = { gatewayId: "local", projectId: "theirs" }
  await expect(tools("project_not_found").read(place)).resolves.toBe(usual)
  expect(asked).toEqual([{ projectId: "theirs" }, {}])
  await expect(tools("unavailable").read(place)).rejects.toThrow("unavailable")
})
