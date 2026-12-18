const generalPrefix = "~general"

export function generalSpaceOf(id: string): string {
  return `${generalPrefix}/${id}`
}

export function isGeneral(project: string): boolean {
  return project.startsWith(`${generalPrefix}/`)
}
