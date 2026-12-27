const directive =
  /^(?:@(?:ts-(?:check|nocheck|ignore|expect-error)|vitest-environment|jest-environment)\b|(?:prettier-ignore|eslint-(?:disable|enable)(?:-next-line|-line)?|@vite-ignore|istanbul ignore|c8 ignore|v8 ignore)\b|[#@]\s*(?:sourceMappingURL|sourceURL)=|[@#]__(?:PURE|NO_SIDE_EFFECTS)__\b|webpack(?:ChunkName|Mode|Prefetch|Preload|Ignore)\s*:|<reference\s+(?:path|types|lib)=|SPDX-License-Identifier:|@(?:license|preserve)\b)/u

export function isRequiredComment(comment) {
  return directive.test(comment.value.trimStart().replace(/^[*/]\s*/u, ""))
}

export const noProseComments = {
  meta: {
    type: "suggestion",
    schema: [],
    messages: {
      prose:
        "Remove this source comment. Put necessary rationale in the owning documentation and invariants in tests.",
    },
  },
  create(context) {
    return {
      Program() {
        for (const comment of context.sourceCode.getAllComments()) {
          if (comment.type !== "Shebang" && !isRequiredComment(comment)) {
            context.report({ loc: comment.loc, messageId: "prose" })
          }
        }
      },
    }
  },
}
