import { relative } from "node:path"

const PUBLIC = "@nessa/client"
const OURS = `${PUBLIC}/internal`
const TESTING = `${PUBLIC}/testing`
const TESTS = /(?:\.test\.tsx?|\/testing\/[^/]+|\/testing\.tsx?)$/u
const APPS = /^(?:src|verification)\//u

function nameIn(source) {
  if (source?.type === "TSLiteralType") return source.literal.value
  if (source?.type === "TemplateLiteral" && source.expressions.length === 0)
    return source.quasis[0].value.cooked
  return source?.value
}

const LOADS = /^(?:require|mock|unmock|doMock|doUnmock|importActual|importMock)$/u

export const clientEntrance = {
  meta: {
    type: "problem",
    docs: {
      description: "Our apps use one entrance of the client, and nobody else does.",
    },
    messages: {
      apps: `Import from "${OURS}" here. Our own apps use that one entrance, so a test replaces the client in one place.`,
      others: `"${OURS}" is for our own apps. Use "${PUBLIC}", or ask for what is missing there.`,
      tests: `"${TESTING}" is a stand-in for tests. Take "${OURS}" here.`,
    },
    schema: [],
  },
  create(context) {
    const path = relative(context.cwd, context.filename).replaceAll("\\", "/")
    const ours = APPS.test(path)
    const check = (node, source) => {
      const name = nameIn(source)
      if (ours && name === PUBLIC) context.report({ node, messageId: "apps" })
      if (!ours && name === OURS) context.report({ node, messageId: "others" })
      if (name === TESTING && !TESTS.test(path))
        context.report({ node, messageId: "tests" })
    }
    return {
      ImportDeclaration: (node) => check(node, node.source),
      ExportNamedDeclaration: (node) => check(node, node.source),
      ExportAllDeclaration: (node) => check(node, node.source),
      ImportExpression: (node) => check(node, node.source),
      TSExternalModuleReference: (node) => check(node, node.expression),
      CallExpression: (node) => {
        const called = node.callee.property?.name ?? node.callee.name
        if (LOADS.test(called ?? "")) check(node, node.arguments[0])
      },
      TSImportType: (node) => check(node, node.source ?? node.argument),
    }
  },
}
