export const adrNumber = (name) => {
  const match = /^(\d{1,5})-[a-z0-9-]+\.md$/.exec(name)
  return match ? match[1] : null
}

const sameNumber = (number) => String(Number(number))

export const duplicateAdrNumbers = (entries) => {
  const byNumber = new Map()
  for (const [directory, names] of entries) {
    for (const name of names) {
      const number = adrNumber(name)
      if (!number) continue
      const key = sameNumber(number)
      const paths = byNumber.get(key) ?? []
      paths.push(`${directory}/${name}`)
      byNumber.set(key, paths)
    }
  }
  return [...byNumber.entries()]
    .filter(([, paths]) => paths.length > 1)
    .sort(([a], [b]) => Number(a) - Number(b))
    .map(([number, paths]) => ({ number, paths: [...paths].sort() }))
}
