import { isBuiltin } from "node:module"
import { posix } from "node:path"

const SOURCE = "packages/nessa-client/src/"
const PACKAGE = "@nessa/client"
const ROOT = "the package's root"
const CONTRACT = ["domain", "generated", "protocol"]
const INSIDE = [...CONTRACT, "ports"]

export const CLIENT_FOLDERS = {
  generated: [],
  domain: ["generated"],
  protocol: ["domain", "generated"],
  ports: CONTRACT,
  application: INSIDE,
  transport: INSIDE,
  presentation: [...INSIDE, "application"],
  composition: "everything",
  entrances: "everything",
}

export const NOT_YET = {
  "application/product-connect-flow.ts": ["transport"],
  "presentation/nessa-client.ts": ["composition"],
  "transport/attachment-upload.ts": ["application"],
  "transport/local-credential-source.ts": ["application"],
  "transport/local-gateway-endpoint.ts": ["application"],
  "transport/mcp-resource-fetch.ts": ["application"],
  "transport/socket.ts": ["application"],
  "transport/wire-session.ts": ["application"],
}

const own = (table, key) => (Object.hasOwn(table, key) ? table[key] : undefined)

function folderImported(target) {
  const [folder, ...rest] = target.split("/")
  return rest.length > 0 || own(CLIENT_FOLDERS, folder) ? folder : ROOT
}

function writtenName(source) {
  if (source?.type === "Literal") return source.value
  if (source?.type === "TemplateLiteral" && source.expressions.length === 0)
    return source.quasis[0].value.cooked
  return undefined
}

export const clientLayers = {
  meta: {
    type: "problem",
    docs: {
      description:
        "The client's folders depend inward: domain, ports, application, then the groups. Only entrances wire a transport in.",
    },
    messages: {
      crosses:
        "{{from}}/ does not import {{to}}/. It may import: {{allowed}}. Say what it needs as an interface in ports/, and wire the real one in entrances/.",
      node: "Only transport/ and entrances/ import {{specifier}}: the rest also runs in a page. Take it through an interface in ports/.",
      computed:
        "Only transport/ and entrances/ import a name that is worked out while running: no check can read it. Write the name out, or take it through an interface in ports/.",
      unplaced:
        "{{from}} has no place in the client. Use a folder that has one, or give it one in scripts/eslint/client-layers.mjs.",
      gone: "This file no longer imports {{to}}/. Take it off NOT_YET in scripts/eslint/client-layers.mjs.",
    },
    schema: [
      {
        type: "object",
        properties: { notYet: { type: "object" } },
        additionalProperties: false,
      },
    ],
  },
  create(context) {
    const filename = context.filename.replaceAll("\\", "/")
    const at = filename.lastIndexOf(SOURCE)
    if (at < 0) return {}
    const path = filename.slice(at + SOURCE.length)
    if (path === "index.ts") return {}
    const from = path.split("/")[0]
    const allowed = own(CLIENT_FOLDERS, from)
    const waiting = own(context.options[0]?.notYet ?? NOT_YET, path) ?? []
    const used = new Set()

    function check(node, source) {
      if (!source || allowed === undefined || allowed === "everything") return
      const specifier = writtenName(source)
      if (specifier === undefined) {
        if (from !== "transport") context.report({ node, messageId: "computed" })
        return
      }
      if (isBuiltin(specifier)) {
        if (from !== "transport")
          context.report({ node, messageId: "node", data: { specifier } })
        return
      }
      const isPackage = specifier === PACKAGE || specifier.startsWith(`${PACKAGE}/`)
      if (!specifier.startsWith(".") && !isPackage) return
      const place = `${posix.join(SOURCE, isPackage ? "." : posix.join(posix.dirname(path), specifier))}/`
      if (!place.startsWith(SOURCE)) return
      const target = place.slice(SOURCE.length).replace(/\/+$/u, "")
      const to = folderImported(target)
      if (to === from || allowed.includes(to)) return
      used.add(to)
      if (waiting.includes(to)) return
      const names = allowed.length > 0 ? allowed.map((name) => `${name}/`) : ["nothing"]
      context.report({
        node,
        messageId: "crosses",
        data: { from, to, allowed: names.join(", ") },
      })
    }

    return {
      Program(node) {
        if (allowed === undefined)
          context.report({ node, messageId: "unplaced", data: { from } })
      },
      ImportDeclaration: (node) => check(node, node.source),
      ExportNamedDeclaration: (node) => check(node, node.source),
      ExportAllDeclaration: (node) => check(node, node.source),
      ImportExpression: (node) => check(node, node.source),
      "CallExpression[callee.object.type='MetaProperty']"(node) {
        if (allowed !== undefined && allowed !== "everything" && from !== "transport")
          context.report({ node, messageId: "computed" })
      },
      TSImportType: (node) =>
        check(node, node.source ?? node.argument?.literal ?? node.argument),
      TSExternalModuleReference: (node) => check(node, node.expression),
      "Program:exit"(node) {
        for (const to of waiting)
          if (!used.has(to)) context.report({ node, messageId: "gone", data: { to } })
      },
    }
  },
}
