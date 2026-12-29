export function itemKey(repository: string, number: number): string {
  return `${repository.toLowerCase()}#${number}`
}
