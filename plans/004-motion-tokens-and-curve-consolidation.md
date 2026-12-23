# 004 — Consolidate motion curves and duration tokens in `src/app.css`

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: LOW
- **Category**: Cohesion & tokens
- **Estimated scope**: 2 files (`src/app.css`, `src/routes/modules/[id]/+page.svelte`), ~45 lines changed

## Problem

Only `--ease-out` exists in `src/app.css:67`. Missing shared tokens for `--ease-in-out`, `--ease-drawer`, and a duration scale led to 7 hand-typed durations (`140ms`, `150ms`, `160ms`, `180ms`, `200ms`, `220ms`, `240ms`) and mixed curves (`var(--ease-out)`, bare `ease`, Tailwind default `cubic-bezier(0.4, 0, 0.2, 1)`) across the app.

Current code excerpts:

```css
/* src/app.css:65-68 — current */
	--color-pending-border: #CBD5E1;

	--ease-out: cubic-bezier(0.23, 1, 0.32, 1);
}
```

```css
/* src/app.css:96-99, 147-149, 175-199 — current */
	.btn {
		...
		transition-property: background-color, border-color, color, transform, opacity, box-shadow;
		transition-duration: 160ms;
		transition-timing-function: var(--ease-out);
	}
	...
	.field-input {
		...
		transition-property: border-color, box-shadow, background-color;
		transition-duration: 150ms;
		transition-timing-function: var(--ease-out);
	}
	...
	.module-card {
		...
		transition-property: transform, box-shadow, border-color, background-color;
		transition-duration: 140ms, 160ms, 160ms, 160ms;
		transition-timing-function: var(--ease-out), ease, ease, ease;
	}
	...
	.module-card-media-inner {
		transform: scale(1);
		transition: transform 200ms var(--ease-out);
	}

	.module-card-title {
		transition: color 160ms ease;
	}

	.module-card-arrow {
		transition: transform 200ms var(--ease-out);
	}

	.module-card-chip {
		transition: background-color 160ms ease, border-color 160ms ease, color 160ms ease;
	}
```

## Target

Define shared easing and duration tokens in `@theme` in `src/app.css` (exact curves from `AUDIT.md` §2):

```css
/* target in src/app.css @theme */
	--ease-out: cubic-bezier(0.23, 1, 0.32, 1);
	--ease-in-out: cubic-bezier(0.77, 0, 0.175, 1);
	--ease-drawer: cubic-bezier(0.32, 0.72, 0, 1);

	--duration-fast: 150ms;
	--duration-base: 200ms;
	--duration-overlay: 240ms;
```

Align component rules in `src/app.css` to reference these tokens (preserving `ease` on pure color/hover shifts and `var(--ease-out)` on transforms/entrances):

```css
/* target */
	.btn {
		transition-property: background-color, border-color, color, transform, opacity, box-shadow;
		transition-duration: var(--duration-fast);
		transition-timing-function: var(--ease-out);
	}

	.field-input {
		transition-property: border-color, box-shadow, background-color;
		transition-duration: var(--duration-fast);
		transition-timing-function: var(--ease-out);
	}

	.module-card {
		transition-property: transform, box-shadow, border-color, background-color;
		transition-duration: var(--duration-fast);
		transition-timing-function: var(--ease-out), ease, ease, ease;
	}

	.module-card-media-inner {
		transform: scale(1);
		transition: transform var(--duration-base) var(--ease-out);
	}

	.module-card-title {
		transition: color var(--duration-fast) ease;
	}

	.module-card-arrow {
		transition: transform var(--duration-base) var(--ease-out);
	}

	.module-card-chip {
		transition:
			background-color var(--duration-fast) ease,
			border-color var(--duration-fast) ease,
			color var(--duration-fast) ease;
	}
```

Align `src/routes/modules/[id]/+page.svelte` `<style>` rules to use `var(--duration-fast)` (`150ms`), `var(--duration-base)` (`200ms`), and `var(--duration-overlay)` (`240ms`) where durations match (keeping explicit asymmetric exit/enter timings where `160ms`/`180ms`/`220ms` are intentionally staggered, or consolidating `160ms` → `var(--duration-fast)`, `200ms` → `var(--duration-base)`, `240ms` → `var(--duration-overlay)`).

## Repo conventions to follow

- All design tokens live in the `@theme` block of `src/app.css:10-68`.
- Existing exemplar: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);` at `src/app.css:67`.
- Never use `ease-in` on UI transitions; never exceed `300ms` on non-modal/non-toast UI controls.

## Steps

1. In `src/app.css:67`, add `--ease-in-out`, `--ease-drawer`, `--duration-fast`, `--duration-base`, and `--duration-overlay` immediately beneath `--ease-out`.
2. Update `.btn` (`L96-L99`), `.field-input` (`L147-L149`), `.module-card` (`L175-L178`), `.module-card-media-inner` (`L184-L187`), `.module-card-title` (`L189-L191`), `.module-card-arrow` (`L193-L195`), and `.module-card-chip` (`L197-L199`) in `src/app.css` to use `var(--duration-fast)` and `var(--duration-base)`.
3. In `src/routes/modules/[id]/+page.svelte` `<style>`, swap matching raw durations:
   - `.video-frame` `200ms` → `var(--duration-base)` and `[data-receded="true"]` `240ms` → `var(--duration-overlay)`
   - `.stage-panel-card` enter `240ms` → `var(--duration-overlay)` and `border-color 150ms` → `var(--duration-fast)`
   - `.stage-notice` exit `150ms` → `var(--duration-fast)` and enter `200ms` → `var(--duration-base)`
   - `.step-dot` and `.step-dot-core` `200ms` → `var(--duration-base)`
   - Keep `.stage-scrim` (`180ms`/`220ms`) and `.stage-panel` (`160ms`) delay-matched pairs verbatim so visibility delays stay synchronized with opacity durations.

## Boundaries

- Do NOT modify `@media (prefers-reduced-motion: reduce)` in this plan (owned by Plan `005`).
- Do NOT alter any markup or TypeScript logic.
- Do NOT add new dependencies.
- If `src/app.css` or `src/routes/modules/[id]/+page.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Inspect computed styles in DevTools on `.btn`, `.module-card`, and `.stage-panel-card` to confirm `--duration-fast` (`150ms`), `--duration-base` (`200ms`), and `--duration-overlay` (`240ms`) resolve without `invalid property value`.
  - Hover/tap dashboard buttons and cards and open/close a quiz overlay to confirm identical crispness and synchronized visibility timing.
- **Done when**: All motion tokens live in `src/app.css` `@theme`, duplicated raw durations in `src/app.css` and player `<style>` are consolidated, and mechanical checks pass.
