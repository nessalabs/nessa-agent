import { answeringPorts } from "../model/service"
import type { ServicesSource } from "./ports"

export async function portsThatAnswer(
  source: ServicesSource,
  sessionId: string,
): Promise<readonly number[]> {
  const listed = await source.list(sessionId)
  return listed.ok ? answeringPorts(listed.value) : []
}
