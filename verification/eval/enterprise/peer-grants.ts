export type DirectoryGrantRow = {
  readonly receiverId: string
  readonly path?: string
  readonly capabilities: readonly string[]
}

export type DirectoryGrantsPage = {
  readonly grants: readonly DirectoryGrantRow[]
  readonly next?: string
}

export type DirectoryGrantsWire = {
  request(
    method: "directory.grants",
    params: { readonly after?: string },
  ): Promise<DirectoryGrantsPage>
}

export async function findDirectoryGrant(
  wire: DirectoryGrantsWire,
  matches: (row: DirectoryGrantRow) => boolean,
): Promise<DirectoryGrantRow | undefined> {
  let after: string | undefined
  for (;;) {
    const page = await wire.request("directory.grants", after ? { after } : {})
    const match = page.grants.find(matches)
    if (match || page.next === undefined) return match
    if (
      typeof page.next !== "string" ||
      !page.next ||
      (after && Buffer.compare(Buffer.from(after), Buffer.from(page.next)) >= 0)
    )
      throw new Error("directory.grants returned an invalid continuation")
    after = page.next
  }
}
