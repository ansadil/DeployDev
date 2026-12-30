# JSDoc for all app + convex logic

**Applies to:** `convex/**/*.ts`, `app/**/*.{ts,tsx,vue}` — always loaded.

Require JSDoc file headers, function docs, and change logs under `app/**` and `convex/**`.

[JSDoc](https://jsdoc.app/) is the **standardized markup language** for annotating JavaScript/TypeScript in this system. Every module under `app/` and `convex/` must use the **new JSDoc file-header format**, document **all logic/functions**, and record a **header change log** on every edit.

## Mandatory coverage

Apply to **all** source under:

- `convex/**/*.ts` — queries, mutations, actions, internals, helpers, crons, HTTP, schema-adjacent logic, lib
- `app/**/*.{ts,tsx,vue}` — pages, components, composables, middleware, plugins, lib, utils, types with logic, server helpers

**Document all of the following** (exported **and** internal):

- `function` / `async function` declarations
- `const name = (…) =>` / `async (…) =>` logic helpers
- Convex `query` / `mutation` / `action` / `internal*` / `httpAction` handlers
- Composables (`useX`), middleware defaults, plugin setup factories
- Class methods and meaningful instance methods
- Non-trivial nested helpers inside modules (auth, RBAC, DB, I/O, parsing, mapping, validation)

**Skip only:**

- `convex/_generated/**`, `app/assets/**`
- Pure type/interface/enum-only files with **no** runtime logic
- One-line barrel re-exports (`export * from …`)
- Trivial one-liner property accessors with no behavior (optional)

## JSDoc basics

Per [Getting Started](https://jsdoc.app/about-getting-started) and [Block tags](https://jsdoc.app/about-block-inline-tags):

- Use `/** … */` only (`/*` / `/***` are ignored).
- Place each comment **immediately before** the symbol.
- Official tags from [jsdoc.app](https://jsdoc.app/); one block tag per line.
- Types in braces: `{string}`, `{Promise<number>}`, `{(string|string[])}`.

---

## 1) File header (required on every module)

`.ts`/`.tsx`: top of file (after `'use node'` / directives).  
`.vue`: first content inside `<script setup>` / `<script>`.

```typescript
/**
 * @file <one-line purpose>
 *
 * <2–4 sentences: responsibilities, key logic, constraints>
 *
 * @module <path relative to convex/ or app/>
 * @author Eng.Adel
 * @since YYYY-MM-DD
 * @lastModified YYYY-MM-DDTHH:mm:ssZ
 *
 * @changelog
 *   - YYYY-MM-DDTHH:mm:ssZ | by <who> | <what changed>
 */
```

| Tag | Spec | Notes |
| --- | --- | --- |
| `@file` | [tags-file](https://jsdoc.app/tags-file) | Canonical. `@fileoverview` only acceptable on legacy until edited. |
| `@module` | [tags-module](https://jsdoc.app/tags-module) | e.g. `compliance/jobs`, `composables/useAuth` |
| `@author` | [tags-author](https://jsdoc.app/tags-author) | `Eng.Adel` |
| `@since` | [tags-since](https://jsdoc.app/tags-since) | Created date |
| `@lastModified` | Project extension | ISO timestamp of latest meaningful edit |
| `@changelog` | Project extension | Ordered change log (newest first). **Required on every change.** |

Description text follows `@file` as free text — do **not** use a file-level `@description` tag.

### Change log rules (mandatory on every change)

On **any** create or edit of an `app/` or `convex/` file, update the file header:

1. Set `@lastModified` to the current time in ISO-8601 (`YYYY-MM-DDTHH:mm:ssZ` or with offset, e.g. `2026-09-26T08:46:00+03:00`).
2. **Prepend** a new `@changelog` line (newest first):

```text
 *   - <ISO-time> | by <who> | <what happened>
```

3. **`<who>`** must identify the actor, e.g. `AI Agent`, `Eng.Adel`, or the human author name if known.
4. **`<what happened>`** must be a short, specific summary of this change (what + why if useful). No vague text like “update” or “fix”.
5. Keep prior changelog entries; do not delete history. Cap at ~20 newest entries if the block grows too large (drop oldest).
6. Pure whitespace/formatting-only edits still need a changelog line if the file is touched as part of intentional work; skip only accidental untouched files.

Example after a fix:

```typescript
/**
 * @file Compliance job queries and mutations.
 *
 * Owns job CRUD and status transitions for compliance fulfillments.
 * Enforces RBAC via requirePermission and job access helpers.
 *
 * @module compliance/jobs
 * @author Eng.Adel
 * @since 2026-09-11
 * @lastModified 2026-09-26T08:46:00+03:00
 *
 * @changelog
 *   - 2026-09-26T08:46:00+03:00 | by ENG.Adel & AI Agent | Fixed reopenJob permission check to require job manager role
 *   - 2026-09-14T12:00:00+03:00 | by  ENG.Adel & AI Agent | Migrated header to @file JSDoc and documented handlers
 */
```

---

## 2) Function / logic documentation (required on all logic)

Immediately above each function / handler / composable / method:

| Tag | Spec | When |
| --- | --- | --- |
| Summary text | [Getting started](https://jsdoc.app/about-getting-started) | Always |
| `@param` | [tags-param](https://jsdoc.app/tags-param) | Every parameter (`[name]`, `[name=default]` when optional) |
| `@returns` | [tags-returns](https://jsdoc.app/tags-returns) | When a value is returned (incl. `Promise<…>`); use `@yields` for generators |
| `@throws` | [tags-throws](https://jsdoc.app/tags-throws) | Auth, validation, not-found, or other throw/reject paths |
| `@async` | [tags-async](https://jsdoc.app/tags-async) | Async functions and Convex handlers |
| `@private` | [tags-private](https://jsdoc.app/tags-private) | Internal/module-private helpers |
| `@example` | [tags-example](https://jsdoc.app/tags-example) | Optional for non-obvious public APIs |

Also when useful: `@public`, `@deprecated`, `@see`, `{@link …}`.

### Convex handler example

```typescript
/**
 * Lists compliance jobs for the resolved organization.
 *
 * @async
 * @param {object} args - Args validated by this function's `args` validator.
 * @param {string} [args.status] - Optional status filter.
 * @returns {Promise<object[]>} Visible job rows.
 * @throws {Error} When unauthenticated or missing permission.
 */
export const listJobs = query({
  args: { status: v.optional(v.string()) },
  handler: async (ctx, args) => { /* … */ },
})
```

### Internal helper example

```typescript
/**
 * Normalizes a requirement category for eligibility checks.
 *
 * @private
 * @param {string|null|undefined} category - Raw category from storage.
 * @returns {string} Normalized snake_case category.
 */
function normalizeCategory(category) {
  /* … */
}
```

### App composable example

```typescript
/**
 * Reactive fulfillments for the selected study.
 *
 * @param {import('vue').Ref<string|undefined>} studyId - Active study id.
 * @returns {{ fulfillments: import('vue').Ref<object[]>, loading: import('vue').Ref<boolean>, refresh: () => Promise<void> }}
 */
export function useFulfillments(studyId) {
  /* … */
}
```

---

## Agent hard rules

1. **Create or edit** any `app/` or `convex/` module → ensure **`@file` header**, **JSDoc on all logic/functions**, and a new **`@changelog` entry** (what / by whom / time) plus updated `@lastModified`.
2. Do not leave undocumented handlers, helpers, composables, or methods in files you modify.
3. On edits: keep `@param` / `@returns` / `@throws` accurate for changed functions.
4. Prefer TypeScript types **and** JSDoc `{Type}` for documented APIs.
5. No placeholder text (“utility”, “does stuff”, “update”). No secrets, credentials, or internal URLs in comments or changelog.
6. When migrating old headers, replace `@fileoverview` with `@file` and drop file-level `@description` / `@created` in favor of free-text + `@since`; add `@changelog` if missing.
7. Work is **not done** if a touched file lacks an updated changelog line for this change.

## Bad

```typescript
// ❌ Missing file header, function JSDoc, and changelog
export const listJobs = query({ /* … */ })
function helper(x) { return x }

// ❌ Header updated but no changelog / no time / no actor
/**
 * @file Jobs API
 * @lastModified 2026-09-26
 */

// ❌ Not JSDoc
/* @file … */
```
