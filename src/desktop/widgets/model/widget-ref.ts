export interface WidgetRef {
  readonly plugin: string
  readonly id: string
}

export function sameWidget(a: WidgetRef, b: WidgetRef): boolean {
  return a.plugin === b.plugin && a.id === b.id
}
