export function updaterArtifacts(
  productName: string,
  version: string,
  target: string,
): readonly { readonly key: string; readonly built: string; readonly published: string }[]
