/* eslint-disable */
/* Generated from protocol/product/manifest.json and names.json. Do not edit. */
import {
  areaInternalMethods as peopleInternalMethods,
  areaPluginFollows as peoplePluginFollows,
  areaPluginGroups as peoplePluginGroups,
  areaProductGroups as peopleProductGroups,
} from "./areas/people/groups.js"
import {
  areaInternalMethods as machinesInternalMethods,
  areaPluginFollows as machinesPluginFollows,
  areaPluginGroups as machinesPluginGroups,
  areaProductGroups as machinesProductGroups,
} from "./areas/machines/groups.js"
import {
  areaInternalMethods as sessionsInternalMethods,
  areaPluginFollows as sessionsPluginFollows,
  areaPluginGroups as sessionsPluginGroups,
  areaProductGroups as sessionsProductGroups,
} from "./areas/sessions/groups.js"
import {
  areaInternalMethods as workInternalMethods,
  areaPluginFollows as workPluginFollows,
  areaPluginGroups as workPluginGroups,
  areaProductGroups as workProductGroups,
} from "./areas/work/groups.js"
import {
  areaInternalMethods as cloudInternalMethods,
  areaPluginFollows as cloudPluginFollows,
  areaPluginGroups as cloudPluginGroups,
  areaProductGroups as cloudProductGroups,
} from "./areas/cloud/groups.js"
import {
  areaInternalMethods as deskInternalMethods,
  areaPluginFollows as deskPluginFollows,
  areaPluginGroups as deskPluginGroups,
  areaProductGroups as deskProductGroups,
} from "./areas/desk/groups.js"
import {
  areaInternalMethods as servicesInternalMethods,
  areaPluginFollows as servicesPluginFollows,
  areaPluginGroups as servicesPluginGroups,
  areaProductGroups as servicesProductGroups,
} from "./areas/services/groups.js"
import {
  areaInternalMethods as databasesInternalMethods,
  areaPluginFollows as databasesPluginFollows,
  areaPluginGroups as databasesPluginGroups,
  areaProductGroups as databasesProductGroups,
} from "./areas/databases/groups.js"
import {
  areaInternalMethods as apisInternalMethods,
  areaPluginFollows as apisPluginFollows,
  areaPluginGroups as apisPluginGroups,
  areaProductGroups as apisProductGroups,
} from "./areas/apis/groups.js"

/** Every call of the client by its group, with the method it sends. */
export const productGroups = {
  ...peopleProductGroups,
  ...machinesProductGroups,
  ...sessionsProductGroups,
  ...workProductGroups,
  ...cloudProductGroups,
  ...deskProductGroups,
  ...servicesProductGroups,
  ...databasesProductGroups,
  ...apisProductGroups,
} as const

/** The calls a plugin may make: the methods that name a right, or that are every caller's. */
export const pluginGroups = {
  ...peoplePluginGroups,
  ...machinesPluginGroups,
  ...sessionsPluginGroups,
  ...workPluginGroups,
  ...cloudPluginGroups,
  ...deskPluginGroups,
  ...servicesPluginGroups,
  ...databasesPluginGroups,
  ...apisPluginGroups,
} as const

/** What a plugin may follow: the follows that name a right. */
export const pluginFollows = {
  ...peoplePluginFollows,
  ...machinesPluginFollows,
  ...sessionsPluginFollows,
  ...workPluginFollows,
  ...cloudPluginFollows,
  ...deskPluginFollows,
  ...servicesPluginFollows,
  ...databasesPluginFollows,
  ...apisPluginFollows,
} as const

/** The methods no group has, and what uses them. */
export const internalMethods = {
  ...peopleInternalMethods,
  ...machinesInternalMethods,
  ...sessionsInternalMethods,
  ...workInternalMethods,
  ...cloudInternalMethods,
  ...deskInternalMethods,
  ...servicesInternalMethods,
  ...databasesInternalMethods,
  ...apisInternalMethods,
} as const
