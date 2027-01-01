import {
  channelRules,
  ProjectTool,
  ToolWay,
  WorkStep,
  type Project,
  type ProjectTools,
  type ReplyStyles,
  type StepAgents,
} from "../../generated/product.js"
import { canonicalBase64 } from "../passive-read-validate.js"

export function channel({ place }: Project): void {
  const { twins, homeBox } = place
  if (
    twins.some((twin, index) => index > 0 && (twins[index - 1]?.box ?? "") >= twin.box) ||
    (homeBox !== null && !twins.some((twin) => twin.box === homeBox))
  )
    throw new Error("Invalid channel")
}

export function channelPage(
  page: { items: Project[]; complete: boolean; next?: string },
  after: string | undefined,
): void {
  if (
    page.complete === (page.next !== undefined) ||
    (page.next !== undefined && page.next === after)
  )
    throw new Error("Invalid channel list response")
  page.items.forEach(channel)
}

export function folderPiece({ data }: { data: string }): void {
  try {
    canonicalBase64(data, channelRules.copyChunkBytes, true)
  } catch {
    throw new Error("Invalid channel read response")
  }
}

export function replyStyles(answer: ReplyStyles): void {
  const choices = [
    answer.nessa.coordinator,
    answer.nessa.session,
    answer.project?.coordinator,
    answer.project?.session,
    answer.effective.coordinator,
    answer.effective.session,
  ]
  if (
    (answer.projectId === undefined) !== (answer.project === undefined) ||
    choices.some(
      (choice) =>
        choice !== undefined &&
        (choice.mode === "custom"
          ? choice.text === undefined
          : (choice.mode !== "plain" && choice.mode !== "off") ||
            choice.text !== undefined),
    )
  )
    throw new TypeError("Invalid reply styles")
}

const tools = Object.values(ProjectTool)

export function projectTools(answer: ProjectTools): void {
  const { projectId, usual, project, effective, suggestion } = answer
  const isWrong = tools.some(
    (tool) => effective[tool] !== (project?.[tool] ?? usual[tool] ?? ToolWay.Helps),
  )
  const suggested = suggestion?.tools ?? []
  if (
    isWrong ||
    (projectId === undefined) !== (project === undefined) ||
    (projectId === undefined && suggestion !== undefined) ||
    new Set(suggested).size !== suggested.length
  )
    throw new TypeError("Invalid project tools")
}

const steps: readonly string[] = Object.values(WorkStep)

export function stepAgents(answer: StepAgents): void {
  if (answer.steps.some(({ step }, place) => step !== steps[place]))
    throw new TypeError("Invalid step agents")
}
