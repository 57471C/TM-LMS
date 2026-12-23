# 010 — Add restrained completion entrance and checkmark reveal on Sign-Off

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: LOW
- **Category**: Missed opportunities (delight on rare milestone)
- **Estimated scope**: 1 file (`src/routes/modules/[id]/sign/+page.svelte`), ~50 lines changed

## Problem

Submitting a worker signature and issuing a WHS certificate is a rare, high-emotion completion milestone (`AUDIT.md` §1 & §8), yet `{:else if result}` (`src/routes/modules/[id]/sign/+page.svelte:221-257`) swaps in statically with zero entrance motion or icon feedback.

Current code excerpt:

```svelte
<!-- src/routes/modules/[id]/sign/+page.svelte:221-235 — current -->
	{:else if result}
		<div class="space-y-5">
			<section class="rounded-lg border border-compliant-border bg-compliant-bg p-5 sm:p-6">
				<div class="flex items-start gap-3">
					<CheckCircle2 class="mt-0.5 h-6 w-6 shrink-0 text-compliant" strokeWidth={2} aria-hidden="true" />
					<div class="min-w-0 flex-1 space-y-1">
						<h1 class="font-display text-[22px] font-bold text-compliant">
							Training Module Complete
						</h1>
```

## Target

Add a restrained, authoritative entrance matching Triple M's crisp industrial personality (no confetti or bouncy overshoot):

- **Completion card (`.completion-card`)**: `@starting-style { opacity: 0; transform: translateY(8px) scale(0.97); }` → `opacity: 1; transform: translateY(0) scale(1);` over `240ms var(--ease-out)`.
- **Checkmark badge (`.completion-icon`)**: subtle `scale(0.86)` + `opacity: 0` → `scale(1)` + `opacity: 1` over `240ms var(--ease-out)` with `60ms` delay (one choreographed follow-through beat after the card lands).
- **Reduced motion**: drop `transform` and delay; keep a clean `150ms ease` opacity fade (`@starting-style { opacity: 0; }`).

```css
/* target in src/routes/modules/[id]/sign/+page.svelte <style> */
.completion-card {
	opacity: 1;
	transform: translateY(0) scale(1);
	transition:
		opacity 240ms var(--ease-out),
		transform 240ms var(--ease-out);
}

.completion-icon {
	opacity: 1;
	transform: scale(1);
	transition:
		opacity 240ms var(--ease-out) 60ms,
		transform 240ms var(--ease-out) 60ms;
}

@starting-style {
	.completion-card {
		opacity: 0;
		transform: translateY(8px) scale(0.97);
	}

	.completion-icon {
		opacity: 0;
		transform: scale(0.86);
	}
}

@media (prefers-reduced-motion: reduce) {
	.completion-card,
	.completion-icon {
		transform: none;
		transition: opacity 150ms ease;
		transition-delay: 0ms;
	}

	@starting-style {
		.completion-card,
		.completion-icon {
			opacity: 0;
			transform: none;
		}
	}
}
```

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- Never use `scale(0)`; keep entrance scale at `0.97` for the card and `0.86` for the small 40px icon badge.
- Stay restrained — Triple M is an industrial WHS compliance portal (`DESIGN.md`).

## Steps

1. In `src/routes/modules/[id]/sign/+page.svelte:223-226`:
   - Add class `completion-card` to `<section class="completion-card rounded-lg border border-compliant-border bg-compliant-bg p-5 sm:p-6">`.
   - Wrap `<CheckCircle2>` in a crisp compliant badge circle carrying `completion-icon`:
     ```svelte
     <div class="completion-icon flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-compliant-border bg-surface text-compliant">
     	<CheckCircle2 class="h-5 w-5" strokeWidth={2.2} aria-hidden="true" />
     </div>
     ```
2. Add the exact Target CSS into `<style>` in `src/routes/modules/[id]/sign/+page.svelte` (merging cleanly with `.ack-card` rules if Plan `009` is already applied).

## Boundaries

- Do NOT modify signature canvas drawing, PDF generation, or `/api/completions` submission logic.
- Do NOT add external animation libraries or decorative confetti.
- If `src/routes/modules/[id]/sign/+page.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Complete sign-off on a module and observe the transition from the form to `"Training Module Complete"` at normal speed and `10%` DevTools animation speed:
    - Confirm the green completion card settles gently up from `translateY(8px) scale(0.97)` over `240ms`.
    - Confirm the checkmark badge follows `60ms` later with a crisp `scale(0.86 → 1)` settle.
  - Toggle `prefers-reduced-motion: reduce`: confirm pure `150ms ease` opacity fade with zero translate or scale.
- **Done when**: Completion milestone enters with restrained polish, feels earned without feeling playful/bouncy, and mechanical checks pass.
