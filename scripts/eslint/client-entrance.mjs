import { relative } from "node:path"

const PUBLIC = "@nessa/client"
const OURS = `${PUBLIC}/internal`
const APPS = /^(?:src|verification)\//u

export const clientEntrance = {
  meta: {
    type: "problem",
    docs: {
      description: "Our apps use one entrance of the client, and nobody else does.",
    },
    messages: {
      apps: `Import from "${OURS}" here. Our own apps use that one entrance, so a test replaces the client in one place.`,
      others: `"${OURS}" is for our own apps. Use "${PUBLIC}", or ask for what is missing there.`,
    },
    schema: [],
  },
  create(context) {
    const ours = APPS.test(relative(context.cwd, context.filename).replaceAll("\\", "/"))
    const check = (node, source) => {
      const name = source?.type === "TSLiteralType" ? source.literal.value : source?.value
      if (ours && name === PUBLIC) context.report({ node, messageId: "apps" })
      if (!ours && name === OURS) context.report({ node, messageId: "others" })
    }
    return {
      ImportDeclaration: (node) => check(node, node.source),
      ExportNamedDeclaration: (node) => check(node, node.source),
      ExportAllDeclaration: (node) => check(node, node.source),
      ImportExpression: (node) => check(node, node.source),
      TSImportType: (node) => check(node, node.source ?? node.argument),
    }
  },
}
