/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import {
  areaEventPayloads as sharedEventPayloads,
  areaShapeSources as sharedShapeSources,
  type AreaShapeName as SharedShapeName,
} from "./areas/shared/shapes.js"
import {
  areaEventPayloads as peopleEventPayloads,
  areaMethodChanges as peopleMethodChanges,
  areaMethodErrors as peopleMethodErrors,
  areaMethodResults as peopleMethodResults,
  areaShapeSources as peopleShapeSources,
  type AreaShapeName as PeopleShapeName,
} from "./areas/people/shapes.js"
import {
  areaEventPayloads as machinesEventPayloads,
  areaMethodChanges as machinesMethodChanges,
  areaMethodErrors as machinesMethodErrors,
  areaMethodResults as machinesMethodResults,
  areaShapeSources as machinesShapeSources,
  type AreaShapeName as MachinesShapeName,
} from "./areas/machines/shapes.js"
import {
  areaEventPayloads as sessionsEventPayloads,
  areaMethodChanges as sessionsMethodChanges,
  areaMethodErrors as sessionsMethodErrors,
  areaMethodResults as sessionsMethodResults,
  areaShapeSources as sessionsShapeSources,
  type AreaShapeName as SessionsShapeName,
} from "./areas/sessions/shapes.js"
import {
  areaEventPayloads as workEventPayloads,
  areaMethodChanges as workMethodChanges,
  areaMethodErrors as workMethodErrors,
  areaMethodResults as workMethodResults,
  areaShapeSources as workShapeSources,
  type AreaShapeName as WorkShapeName,
} from "./areas/work/shapes.js"
import {
  areaEventPayloads as cloudEventPayloads,
  areaMethodChanges as cloudMethodChanges,
  areaMethodErrors as cloudMethodErrors,
  areaMethodResults as cloudMethodResults,
  areaShapeSources as cloudShapeSources,
  type AreaShapeName as CloudShapeName,
} from "./areas/cloud/shapes.js"
import {
  areaEventPayloads as deskEventPayloads,
  areaMethodChanges as deskMethodChanges,
  areaMethodErrors as deskMethodErrors,
  areaMethodResults as deskMethodResults,
  areaShapeSources as deskShapeSources,
  type AreaShapeName as DeskShapeName,
} from "./areas/desk/shapes.js"
import {
  areaEventPayloads as servicesEventPayloads,
  areaMethodChanges as servicesMethodChanges,
  areaMethodErrors as servicesMethodErrors,
  areaMethodResults as servicesMethodResults,
  areaShapeSources as servicesShapeSources,
  type AreaShapeName as ServicesShapeName,
} from "./areas/services/shapes.js"
import {
  areaEventPayloads as databasesEventPayloads,
  areaMethodChanges as databasesMethodChanges,
  areaMethodErrors as databasesMethodErrors,
  areaMethodResults as databasesMethodResults,
  areaShapeSources as databasesShapeSources,
  type AreaShapeName as DatabasesShapeName,
} from "./areas/databases/shapes.js"
import {
  areaEventPayloads as apisEventPayloads,
  areaMethodChanges as apisMethodChanges,
  areaMethodErrors as apisMethodErrors,
  areaMethodResults as apisMethodResults,
  areaShapeSources as apisShapeSources,
  type AreaShapeName as ApisShapeName,
} from "./areas/apis/shapes.js"

/** The name of a schema definition in productShapeSources. */
export type ProductShapeName =
  | SharedShapeName
  | PeopleShapeName
  | MachinesShapeName
  | SessionsShapeName
  | WorkShapeName
  | CloudShapeName
  | DeskShapeName
  | ServicesShapeName
  | DatabasesShapeName
  | ApisShapeName

/** A keyword the client's answer checker reads (protocol/product-shape.ts). */
export type ProductShapeKeyword =
  | "$ref"
  | "type"
  | "const"
  | "enum"
  | "properties"
  | "required"
  | "additionalProperties"
  | "items"
  | "minItems"
  | "maxItems"
  | "uniqueItems"
  | "minLength"
  | "maxLength"
  | "pattern"
  | "x-utf8MaxBytes"
  | "minimum"
  | "maximum"
  | "allOf"
  | "anyOf"
  | "oneOf"
  | "not"
  | "if"
  | "then"
  | "else"

/** The schema definitions each product method answers with. */
export const productMethodResults: Readonly<Record<string, readonly string[]>> = {
  ...peopleMethodResults,
  ...machinesMethodResults,
  ...sessionsMethodResults,
  ...workMethodResults,
  ...cloudMethodResults,
  ...deskMethodResults,
  ...servicesMethodResults,
  ...databasesMethodResults,
  ...apisMethodResults,
}

/** The schema definition of each change a follow tells. */
export const productMethodChanges = {
  ...peopleMethodChanges,
  ...machinesMethodChanges,
  ...sessionsMethodChanges,
  ...workMethodChanges,
  ...cloudMethodChanges,
  ...deskMethodChanges,
  ...servicesMethodChanges,
  ...databasesMethodChanges,
  ...apisMethodChanges,
} as const

/** The codes a method adds to the ones any method may be refused with (sharedRefusals). A method missing here has not listed its codes yet. */
export const productMethodErrors: Readonly<Record<string, readonly string[]>> = {
  ...peopleMethodErrors,
  ...machinesMethodErrors,
  ...sessionsMethodErrors,
  ...workMethodErrors,
  ...cloudMethodErrors,
  ...deskMethodErrors,
  ...servicesMethodErrors,
  ...databasesMethodErrors,
  ...apisMethodErrors,
}

/** The schema definition each product event carries. */
export const productEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  ...sharedEventPayloads,
  ...peopleEventPayloads,
  ...machinesEventPayloads,
  ...sessionsEventPayloads,
  ...workEventPayloads,
  ...cloudEventPayloads,
  ...deskEventPayloads,
  ...servicesEventPayloads,
  ...databasesEventPayloads,
  ...apisEventPayloads,
}

/** The schema definitions an answer or event leads to, and those the client reads by name (namedByClient in scripts/product-protocol/answer-shapes.mjs), as JSON text, annotations left out; references name a definition. Parsed on first use (protocol/product-shape.ts). */
export const productShapeSources: Readonly<Record<ProductShapeName, string>> = {
  ...sharedShapeSources,
  ...peopleShapeSources,
  ...machinesShapeSources,
  ...sessionsShapeSources,
  ...workShapeSources,
  ...cloudShapeSources,
  ...deskShapeSources,
  ...servicesShapeSources,
  ...databasesShapeSources,
  ...apisShapeSources,
}

/** One schema node of a definition in productShapeSources. */
export type ProductShapeType =
  "object" | "array" | "string" | "integer" | "boolean" | "null"

export type ProductShapeNode = {
  readonly $ref?: string
  readonly type?: ProductShapeType | readonly ProductShapeType[]
  readonly const?: unknown
  readonly enum?: readonly unknown[]
  readonly properties?: Readonly<Record<string, ProductShapeNode>>
  readonly required?: readonly string[]
  readonly additionalProperties?: false
  readonly items?: ProductShapeNode
  readonly minItems?: number
  readonly maxItems?: number
  readonly uniqueItems?: boolean
  readonly minLength?: number
  readonly maxLength?: number
  readonly pattern?: string
  readonly "x-utf8MaxBytes"?: number
  readonly minimum?: number
  readonly maximum?: number
  readonly allOf?: readonly ProductShapeNode[]
  readonly anyOf?: readonly ProductShapeNode[]
  readonly oneOf?: readonly ProductShapeNode[]
  readonly not?: ProductShapeNode
  readonly if?: ProductShapeNode
  readonly then?: ProductShapeNode
  readonly else?: ProductShapeNode
}
