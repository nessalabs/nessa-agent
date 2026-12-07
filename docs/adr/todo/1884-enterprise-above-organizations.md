# 1884. An enterprise above organizations owns who a person is

## Purpose

Lets one company run several organizations that find each other's people and
share work, while each organization stays the boundary of its work, keys,
budgets and audit. A solo organization is an enterprise of one and works as
before. It builds on Track G guest sessions and phase 8 resource shares, and on
one gateway deployment per organization (ADR 1705).

- **Date:** 2026-12-07
- **Status:** proposed

## Context

Organization is the top of the tree today, and every cross-organization access
is refused. Saurav asked (2026-12-06) for a company layer above organizations,
with people searchable across it by default, organizations able to opt out,
and sharing between organizations of one company. Person facts live in each
organization's registry, and a hosted person id is a hash of (issuer, subject),
which differs between two AWS stacks with their own user pools and does not
exist for a personal gateway. So "one person across organizations" needs one
issuer of person ids.

## Decision

Add an enterprise authority (crate `nessa-enterprise`) that owns enterprise
membership of organizations, the sign-in source, and person records with ids it
mints. Each organization keeps membership, roles, teams, content, shares,
keys, budgets, audit and its own rule (Listed or Hidden, sharing in and out),
decides from a signed, versioned view of enterprise facts with a maximum age,
and publishes its members and rule back. Visitors from a sibling organization
are admitted on a short statement signed by their home organization, with the
principal qualified by that organization. The authority runs embedded in the
gateway for an enterprise of one and as `nessa enterprise serve` otherwise.
Contracts: `docs/design/enterprise-layer/contracts.md`.

## Alternatives considered

- **Organizations own people and publish them (Entra multi-tenant shape).**
  Keeps identity where it is today, but one person in two organizations stays
  two entries forever, and offboarding happens per organization. Lost because
  Nessa is in alpha with no data to carry, and the Slack Enterprise Grid shape
  matches the product.
- **Make the enterprise the tenant boundary.** Would move storage, keys, cells,
  budgets and audit up a level. Lost: the organization is already that
  boundary everywhere, and companies with stricter units need it.
- **Org-to-org trust links only.** Fits partners, but a company with several
  organizations would need a link between every pair. Kept for later, for
  organizations outside the enterprise.
- **Plain enterprise person id as a visitor's principal.** Simpler Cedar, but a
  sibling organization could then act as the resource organization's own
  owners. Lost in review.

## Consequences

Easier: company-wide people search, one sign-in and one offboarding, sharing
between organizations of one company, and the same code path for one or many
organizations. Harder: person facts move out of the organization registry
(the largest stream), visitors need a direct connection between hosted
gateways, and cross-organization work depends on the authority being reachable
within the view's maximum age. Watch for: customers who need organizations with
different sign-in providers in one company, which this decision refuses.
