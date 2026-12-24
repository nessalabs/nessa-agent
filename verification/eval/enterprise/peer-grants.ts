import type { PersonClient } from "../src/index.ts"

export type FolderGrant = Awaited<
  ReturnType<PersonClient["sharing"]["listFolderGrants"]>
>["grants"][number]

export type GrantLister = {
  readonly sharing: Pick<PersonClient["sharing"], "listFolderGrants">
}

export async function findDirectoryGrant(
  { sharing }: GrantLister,
  matches: (row: FolderGrant) => boolean,
): Promise<FolderGrant | undefined> {
  let after: string | undefined
  for (;;) {
    const page = await sharing.listFolderGrants(after ? { after } : {})
    const match = page.grants.find(matches)
    if (match || page.next === undefined) return match
    if (
      !page.next ||
      (after && Buffer.compare(Buffer.from(after), Buffer.from(page.next)) >= 0)
    )
      throw new Error("the folder grants returned an invalid continuation")
    after = page.next
  }
}
