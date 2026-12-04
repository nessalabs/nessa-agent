const UI_SOURCE = /^(src\/.*\.(tsx|css)|[^/]+\.html|nessa-ui-revision)$/

export const isUiSource = (path) => UI_SOURCE.test(path)
