# 005 — Replace blanket `0.01ms !important` reduced-motion rule with movement-only reduction

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: MEDIUM
- **Category**: Accessibility
- **Estimated scope**: 2 files (`src/app.css`, `src/routes/modules/[id]/+page.svelte`), ~55 lines changed

## Problem

`src/app.css:294-312` contains a blanket `*` reduced-motion override that kills *all* transitions and animations across the entire app:

```css
/* src/app.css:294-312 — current */
@media (prefers-reduced-motion: reduce) {
	*,
	*::before,
	*::after {
		animation-duration: 0.01ms !important;
		animation-iteration-count: 1 !important;
		transition-duration: 0.01ms !important;
	}

	.btn:active:not(:disabled) {
		transform: none;
	}

	.module-card:active,
	.module-card:hover .module-card-media-inner,
	.module-card:hover .module-card-arrow {
		transform: none;
	}
}
```

Per `AUDIT.md` §6, reduced motion means fewer and gentler animations, **not zero** — keep opacity/color transitions that aid comprehension, remove position/scale movement. The current blanket rule causes three defects:
1. `animation-iteration-count: 1 !important` freezes `animate-spin` loading icons (`Loader2`, `RefreshCw`) after a single frame so spinners appear broken/stuck.
2. `transition-duration: 0.01ms !important` strips all opacity/color feedback on buttons, inputs, tabs, module card chips, and checkbox/radio selection indicators (`src/routes/modules/[id]/+page.svelte:1045-1065`).
3. Component-level reduced-motion blocks (`src/routes/modules/[id]/+page.svelte`) are forced to scatter `!important` on every opacity transition just to fight the global `*` rule.

## Target

1. In `src/app.css`, remove the `*, *::before, *::after` `0.01ms !important` blanket. Under `@media (prefers-reduced-motion: reduce)`:
   - Drop positional/scale `transform` movement on `.btn:active`, `.module-card:active`, `.module-card:hover .module-card-media-inner`, `.module-card:hover .module-card-arrow`.
   - Keep opacity/color transitions gentle (`150ms ease`) on `.btn`, `.field-input`, `.module-card`, `.module-card-title`, `.module-card-chip`.
   - Keep `.skeleton` opacity pulse gentle (`animation-duration: 2.5s`) instead of freezing it.
   - Leave Tailwind's `.animate-spin` running cleanly (optionally slowed to `1.5s linear infinite` so it stays readable without strobing).

```css
/* target in src/app.css */
@media (prefers-reduced-motion: reduce) {
	.btn {
		transition-property: background-color, border-color, color, opacity, box-shadow;
		transition-duration: 150ms;
		transition-timing-function: ease;
	}

	.btn:active:not(:disabled) {
		transform: none;
	}

	.field-input {
		transition-duration: 150ms;
		transition-timing-function: ease;
	}

	.module-card {
		transition-property: box-shadow, border-color, background-color;
		transition-duration: 150ms;
		transition-timing-function: ease;
	}

	.module-card:active,
	.module-card-media-inner,
	.module-card:hover .module-card-media-inner,
	.module-card-arrow,
	.module-card:hover .module-card-arrow {
		transform: none;
		transition: none;
	}

	.module-card-title,
	.module-card-chip {
		transition-duration: 150ms;
		transition-timing-function: ease;
	}

	.skeleton {
		animation-duration: 2.5s;
	}

	.animate-spin {
		animation-duration: 1.5s;
	}
}
```

2. In `src/routes/modules/[id]/+page.svelte`:
   - Add class hooks `quiz-check-icon` (on the `<Check>` icon inside multi-select choices) and `quiz-radio-dot` (on the inner radio `<span>`) so reduced motion removes their `scale-90`/`scale-95` movement while preserving a `150ms ease` opacity fade.
   - Remove now-unnecessary `!important` flags from the player's `@media (prefers-reduced-motion: reduce)` block (keeping clean `opacity 150ms ease` and `transform: none; filter: none;`).

## Repo conventions to follow

- Reduced-motion rules live at the bottom of `src/app.css` (`L294-L312`) and inside component `<style>` blocks (exemplar: `src/routes/modules/[id]/+page.svelte` `<style>`).
- Keep all opacity fallbacks at `150ms ease` (`0ms` delay).

## Steps

1. In `src/app.css:294-312`, replace the `@media (prefers-reduced-motion: reduce)` block with the exact Target CSS above.
2. In `src/routes/modules/[id]/+page.svelte`:
   - Add class `quiz-check-icon` to the `<Check>` icon inside multi-select choice options (~`L1045`).
   - Add class `quiz-radio-dot` to the inner radio dot `<span>` (~`L1062`).
   - Inside `<style>` `@media (prefers-reduced-motion: reduce)`, add:
     ```css
     .quiz-check-icon,
     .quiz-radio-dot {
     	transform: none;
     	transition: opacity 150ms ease;
     }
     ```
   - Remove the `!important` suffixes in the player's `@media (prefers-reduced-motion: reduce)` block (confirming specificity still overrides the default rules, since the media query sits below them).

## Boundaries

- Do NOT edit `Modal.svelte` or `ToastHost.svelte` in this plan (their reduced-motion transitions are implemented in Plans `007` and `008`).
- Do NOT alter hover media queries (`@media (hover: hover) and (pointer: fine)`).
- Do NOT add new dependencies.
- If `src/app.css` or `src/routes/modules/[id]/+page.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Enable `Emulate CSS media feature prefers-reduced-motion: reduce` in Chrome DevTools Rendering panel.
  - Trigger a loading state (e.g. StaffID submit or Check Again): confirm the spinner still rotates smoothly (not frozen after 1 frame).
  - Hover and tap dashboard buttons, module cards, and quiz choices: confirm zero scale/translate movement occurs, while subtle color/opacity transitions (`150ms ease`) remain responsive.
  - Open/close a quiz overlay: confirm clean `150ms ease` opacity fade with zero translate, scale, or blur.
- **Done when**: No `0.01ms !important` blanket exists in `src/app.css`, spinners stay active under reduced motion, all positional movement stops under reduced motion while opacity/color feedback remains, and mechanical checks pass.
