export function pastedFiles(data: DataTransfer | null): File[] {
  if (!data || data.getData("text/plain")) return []
  const files = Array.from(data.files ?? [])
  if (files.length) return files
  return Array.from(data.items ?? []).flatMap((item) => {
    const file = item.kind === "file" ? item.getAsFile() : null
    return file ? [file] : []
  })
}
