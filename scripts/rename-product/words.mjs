import ts from "typescript"
import { tokenPatterns } from "./align.mjs"

const blank = (part) => part.replace(/[^\n]/g, " ")

function rustWords(text) {
  let result = ""
  let at = 0
  for (const { 0: token, index } of text.matchAll(tokenPatterns.rust)) {
    if (!/^(\/\/|\/\*|["']|b?(?:r#*)?"|b')/.test(token)) continue
    result += blank(text.slice(at, index)) + token
    at = index + token.length
  }
  return result + blank(text.slice(at))
}

const written = new Set([
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NoSubstitutionTemplateLiteral,
  ts.SyntaxKind.TemplateHead,
  ts.SyntaxKind.TemplateMiddle,
  ts.SyntaxKind.TemplateTail,
  ts.SyntaxKind.RegularExpressionLiteral,
  ts.SyntaxKind.JsxText,
])

function typescriptWords(file, text) {
  const tree = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, false)
  const code = []
  const visit = (node) => {
    if (written.has(node.kind)) return
    const children = node.getChildren(tree)
    if (children.length === 0) code.push([node.getStart(tree), node.getEnd()])
    for (const child of children) if (!ts.isJSDoc(child)) visit(child)
  }
  visit(tree)
  let result = ""
  let at = 0
  for (const [start, end] of code) {
    if (end <= at) continue
    result += text.slice(at, start) + blank(text.slice(start, end))
    at = end
  }
  return result + text.slice(at)
}

export function wordsOnly(file, text) {
  if (file.endsWith(".rs")) return rustWords(text)
  if (/\.(tsx?|mjs|js)$/.test(file)) return typescriptWords(file, text)
  return text
}
