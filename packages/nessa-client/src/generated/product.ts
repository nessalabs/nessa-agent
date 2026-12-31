/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export * from "./areas/shared/types.js"
export * from "./areas/people/types.js"
export * from "./areas/machines/types.js"
export * from "./areas/sessions/types.js"
export * from "./areas/work/types.js"
export * from "./areas/cloud/types.js"
export * from "./areas/desk/types.js"
export * from "./areas/services/types.js"
export * from "./areas/databases/types.js"
export * from "./areas/apis/types.js"
import {
  areaMethodGrants as peopleMethodGrants,
  areaMethodNames as peopleMethodNames,
  areaReadyMethods as peopleReadyMethods,
} from "./areas/people/methods.js"
import {
  areaMethodGrants as machinesMethodGrants,
  areaMethodNames as machinesMethodNames,
  areaReadyMethods as machinesReadyMethods,
} from "./areas/machines/methods.js"
import {
  areaMethodGrants as sessionsMethodGrants,
  areaMethodNames as sessionsMethodNames,
  areaReadyMethods as sessionsReadyMethods,
} from "./areas/sessions/methods.js"
import {
  areaMethodGrants as workMethodGrants,
  areaMethodNames as workMethodNames,
  areaReadyMethods as workReadyMethods,
} from "./areas/work/methods.js"
import {
  areaMethodGrants as cloudMethodGrants,
  areaMethodNames as cloudMethodNames,
  areaReadyMethods as cloudReadyMethods,
} from "./areas/cloud/methods.js"
import {
  areaMethodGrants as deskMethodGrants,
  areaMethodNames as deskMethodNames,
  areaReadyMethods as deskReadyMethods,
} from "./areas/desk/methods.js"
import {
  areaMethodGrants as servicesMethodGrants,
  areaMethodNames as servicesMethodNames,
  areaReadyMethods as servicesReadyMethods,
} from "./areas/services/methods.js"
import {
  areaMethodGrants as databasesMethodGrants,
  areaMethodNames as databasesMethodNames,
  areaReadyMethods as databasesReadyMethods,
} from "./areas/databases/methods.js"
import {
  areaMethodGrants as apisMethodGrants,
  areaMethodNames as apisMethodNames,
  areaReadyMethods as apisReadyMethods,
} from "./areas/apis/methods.js"
import { areaEventNames as sharedEventNames } from "./areas/shared/methods.js"
import { areaEventNames as peopleEventNames } from "./areas/people/methods.js"
import { areaEventNames as machinesEventNames } from "./areas/machines/methods.js"
import { areaEventNames as sessionsEventNames } from "./areas/sessions/methods.js"
import { areaEventNames as workEventNames } from "./areas/work/methods.js"
import { areaEventNames as cloudEventNames } from "./areas/cloud/methods.js"
import { areaEventNames as deskEventNames } from "./areas/desk/methods.js"
import { areaEventNames as servicesEventNames } from "./areas/services/methods.js"
import { areaEventNames as databasesEventNames } from "./areas/databases/methods.js"
import { areaEventNames as apisEventNames } from "./areas/apis/methods.js"

export const ProductMethod = {
  ...peopleMethodNames,
  ...machinesMethodNames,
  ...sessionsMethodNames,
  ...workMethodNames,
  ...cloudMethodNames,
  ...deskMethodNames,
  ...servicesMethodNames,
  ...databasesMethodNames,
  ...apisMethodNames,
} as const

export const ProductEvent = {
  ...sharedEventNames,
  ...peopleEventNames,
  ...machinesEventNames,
  ...sessionsEventNames,
  ...workEventNames,
  ...cloudEventNames,
  ...deskEventNames,
  ...servicesEventNames,
  ...databasesEventNames,
  ...apisEventNames,
} as const

export const productReadyMethods = [
  ...peopleReadyMethods,
  ...machinesReadyMethods,
  ...sessionsReadyMethods,
  ...workReadyMethods,
  ...cloudReadyMethods,
  ...deskReadyMethods,
  ...servicesReadyMethods,
  ...databasesReadyMethods,
  ...apisReadyMethods,
] as const

/** The grant each product method asks Cedar for, generated from protocol/product/manifest.json. null means another owner admits the method: the handshake or connection.get. What a person works with has a permission for each thing, such as sessions.change or issues.read; reading what is stored of a chat asks for sessions.history; administration has its own permission for each thing too, such as plugins.manage or machines.manage. */
export const productMethodGrants = {
  ...peopleMethodGrants,
  ...machinesMethodGrants,
  ...sessionsMethodGrants,
  ...workMethodGrants,
  ...cloudMethodGrants,
  ...deskMethodGrants,
  ...servicesMethodGrants,
  ...databasesMethodGrants,
  ...apisMethodGrants,
} as const
