export const pageOpenAt = 7
export const pageCloseAt = 3

export function nextPageMode(showingPage: boolean, lines: number): boolean {
  return showingPage ? lines > pageCloseAt : lines >= pageOpenAt
}

export function pageModeFor(
  showingPage: boolean,
  draft: string,
  measuredLines: () => number,
): boolean {
  const most = draft.length + 1
  const settled = showingPage ? most <= pageCloseAt : most < pageOpenAt
  return nextPageMode(showingPage, settled ? most : measuredLines())
}
