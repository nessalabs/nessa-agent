import * as React from "react"

import type { NessaPage } from "@nessa/client"

export interface Host {
  readonly client: NessaPage["client"]
  readonly projectId: string
}

export function useHost(nessa: NessaPage | undefined): Host | undefined {
  const [projectId, setProjectId] = React.useState(nessa?.context?.projectId)
  React.useEffect(
    () => nessa?.onContext((context) => setProjectId(context.projectId)),
    [nessa],
  )
  return React.useMemo(
    () =>
      nessa && projectId !== undefined ? { client: nessa.client, projectId } : undefined,
    [nessa, projectId],
  )
}

export function askForHelp({ client, projectId }: Host, title: string): Promise<unknown> {
  return client.issues.create({ projectId, title, startLead: {} })
}

export function saveStudySheet(
  { client, projectId }: Host,
  sheet: { readonly name: string; readonly content: string },
  requestId: string,
): Promise<unknown> {
  return client.artifacts.create(
    {
      projectId,
      name: sheet.name,
      mediaType: "text/markdown",
      content: sheet.content,
    },
    { requestId },
  )
}
