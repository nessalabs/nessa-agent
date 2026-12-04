const UI_SOURCE = /^(src\/.*\.(tsx|css)|[^/]+\.html|nessa-ui-revision)$/
const NOT_SHOWN = /\.(test|stories)\.tsx$/

export const isUiSource = (path) => UI_SOURCE.test(path) && !NOT_SHOWN.test(path)
