/* eslint-disable */
/* Generated from protocol/product/v1.json. Do not edit. */
import type { ProductShapeNode } from "./product-shapes.js"

/** The schema definitions and fields the client reads before it has connected, so before it has loaded product-shapes.ts (shapesReadEarly in scripts/product-protocol/answer-shapes.mjs). */
export const earlyShapes = {
  "CopiesFindParams.artifactIds": {
    type: ["array"],
    minItems: 1,
    maxItems: 100,
    uniqueItems: true,
    items: { type: ["string"], minLength: 32, maxLength: 32, pattern: "^[0-9a-f]{32}$" },
  },
  "InvitesCreateParams.displayName": { type: ["string"], minLength: 1, maxLength: 64 },
  "InvitesCreateParams.email": {
    type: ["string"],
    minLength: 3,
    maxLength: 254,
    "x-utf8MaxBytes": 254,
  },
  "LocalPageHeader.name": { type: ["string"], minLength: 1, maxLength: 256 },
  "LocalPageHeader.value": { type: ["string"], maxLength: 16384 },
  "LocalPagesRequestParams.body": { type: ["string"], maxLength: 43692 },
  "LocalPagesRequestParams.headers": {
    type: ["array"],
    maxItems: 64,
    items: {
      type: ["object"],
      additionalProperties: false,
      properties: {
        name: { type: ["string"], minLength: 1, maxLength: 256 },
        value: { type: ["string"], maxLength: 16384 },
      },
      required: ["name", "value"],
    },
  },
  "LocalPagesRequestParams.path": {
    type: ["string"],
    minLength: 1,
    maxLength: 8192,
    pattern: "^/",
  },
  "PageFirst.name": {
    type: ["string"],
    minLength: 1,
    maxLength: 30,
    pattern: "^[a-z0-9]+(-[a-z0-9]+)*$",
  },
  "OwnerAsk.askId": {
    type: ["string"],
    minLength: 32,
    maxLength: 32,
    pattern: "^[0-9a-f]{32}$",
  },
  "OwnerDecisionOutcome.reason": {
    type: ["string"],
    maxLength: 1024,
    "x-utf8MaxBytes": 1024,
  },
  "OwnerDecisionOutcome.text": {
    type: ["string"],
    maxLength: 1024,
    "x-utf8MaxBytes": 1024,
  },
  "Project.projectId": {
    type: ["string"],
    minLength: 7,
    maxLength: 13,
    pattern: "^(default|ch_[a-z2-7]{10})$",
  },
  SessionExpectedSelection: {
    type: ["object"],
    additionalProperties: false,
    properties: {
      agent: { type: ["string"], minLength: 1, maxLength: 32, "x-utf8MaxBytes": 32 },
      model: { type: ["string"], minLength: 1, maxLength: 256, "x-utf8MaxBytes": 256 },
    },
    required: ["agent", "model"],
  },
  SessionViewPress: {
    type: ["object"],
    additionalProperties: false,
    properties: {
      viewId: {
        type: ["string"],
        minLength: 32,
        maxLength: 32,
        pattern: "^[0-9a-f]{32}$",
      },
      version: {
        type: ["string"],
        minLength: 3,
        maxLength: 21,
        pattern: "^[1-9][0-9]{0,9}\\.(0|[1-9][0-9]{0,9})$",
      },
      action: {
        type: ["string"],
        minLength: 1,
        maxLength: 32,
        pattern: "^[a-z0-9_-]{1,32}$",
      },
      words: { type: ["string"], minLength: 1, maxLength: 4000, "x-utf8MaxBytes": 16000 },
    },
    required: ["viewId", "version", "action"],
  },
} as const satisfies Readonly<Record<string, ProductShapeNode>>
