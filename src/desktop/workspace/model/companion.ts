export interface CompanionRef {
  readonly appId: string | null
  readonly view: string
}

export interface Companion extends CompanionRef {
  readonly at?: string
  readonly title: string
  readonly status?: string
}

export function companionKey({ appId, view }: CompanionRef): string {
  return `${appId ?? ""}/${view}`
}

export function companionNamed(
  companions: readonly Companion[] | undefined,
  ref: CompanionRef,
): Companion | undefined {
  const key = companionKey(ref)
  return companions?.find((each) => companionKey(each) === key)
}

export function companionLabel({ title, status }: Companion): string {
  return status === undefined ? title : `${title}, ${status}`
}
