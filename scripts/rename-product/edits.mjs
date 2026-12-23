const keyOf = ({ file, start, end }) => `${file}:${start}:${end}`

export function joinEdits(edits) {
  const byPlace = new Map()
  for (const edit of edits) {
    const known = byPlace.get(keyOf(edit))
    if (known && known.to !== edit.to)
      throw new Error(
        `${edit.file} at ${edit.start}: ${edit.from} would be ${known.to} and ${edit.to}`,
      )
    byPlace.set(keyOf(edit), known ?? edit)
  }
  const files = new Map()
  for (const edit of byPlace.values())
    files.set(edit.file, [...(files.get(edit.file) ?? []), edit])
  for (const [file, list] of files) {
    list.sort((one, other) => one.start - other.start || one.end - other.end)
    for (let index = 1; index < list.length; index += 1)
      if (list[index].start < list[index - 1].end)
        throw new Error(`${file} at ${list[index].start}: two edits overlap`)
  }
  return files
}

export function applyEdits(source, edits) {
  let result = ""
  let at = 0
  for (const { start, end, from, to } of edits) {
    if (source.slice(start, end) !== from)
      throw new Error(`expected ${from} at ${start}, found ${source.slice(start, end)}`)
    result += source.slice(at, start) + to
    at = end
  }
  return result + source.slice(at)
}
