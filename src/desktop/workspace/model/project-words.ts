import { isDefaultChannel } from "./gateway-id"

export function inProjectWords(projectId: string, name: string): string {
  return isDefaultChannel(projectId) ? "no project" : name
}

export function forProjectWords(projectId: string, name: string): string {
  return isDefaultChannel(projectId) ? "work in no project" : name
}
