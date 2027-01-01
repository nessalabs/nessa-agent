import type { ProjectTool, ToolWay } from "@nessa/client/internal"

export const toolIds = [
  "services",
  "keys",
  "database",
  "api",
] as const satisfies readonly ProjectTool[]

export const toolLooks: Readonly<
  Record<ProjectTool, { readonly name: string; readonly detail: string }>
> = {
  services: {
    name: "Services",
    detail: "The servers an agent started.",
  },
  keys: { name: "Keys", detail: "The keys an agent may use." },
  database: {
    name: "Database",
    detail: "The tables of the project’s database.",
  },
  api: { name: "API", detail: "The requests of the project, to try." },
}

export const toolWays = [
  { id: "helps", label: "When it helps" },
  { id: "always", label: "Always" },
  { id: "off", label: "Off" },
] as const satisfies readonly { id: ToolWay; label: string }[]

const list = new Intl.ListFormat("en-GB", { type: "conjunction" })

export const toolNames = (tools: readonly ProjectTool[]): string =>
  list.format(toolIds.filter((id) => tools.includes(id)).map((id) => toolLooks[id].name))
