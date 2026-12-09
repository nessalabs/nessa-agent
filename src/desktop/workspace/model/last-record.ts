export type LastRecord<S> =
  | { readonly id: string; readonly kind: "draft" }
  | { readonly id: string; readonly kind: "session"; readonly session: S }

export function lastRecord<S>(
  previous: LastRecord<S> | null,
  id: string,
  live: { readonly session: S | undefined; readonly draft: boolean },
): LastRecord<S> | null {
  if (live.session !== undefined) return { id, kind: "session", session: live.session }
  if (live.draft) return { id, kind: "draft" }
  return previous
}

export function rememberedSession<S>(
  record: LastRecord<S> | null,
  id: string,
): S | undefined {
  return record?.id === id && record.kind === "session" ? record.session : undefined
}

export function homeShown<S>(
  record: LastRecord<S> | null,
  id: string,
  live: { readonly draft: boolean; readonly paneSession: string },
): boolean {
  if (id === "" || record?.id !== id || record.kind !== "draft") return false
  return live.draft || live.paneSession === ""
}
