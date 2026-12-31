import { answeringPorts } from "../model/service"
import type { ServicesSource } from "./ports"

export async function portsThatAnswer(
  source: ServicesSource,
  sessionId: string,
): Promise<readonly number[] | undefined> {
  const listed = await source.list(sessionId)
  if (listed.ok) return answeringPorts(listed.value)
  return listed.why === "not_offered" ? [] : undefined
}
