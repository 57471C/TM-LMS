# 009 — Align easing and tactile press feedback on tabs, quiz choices, and sign-off checkbox card

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: MEDIUM
- **Category**: Easing & Physicality
- **Estimated scope**: 3 files (`src/routes/+page.svelte`, `src/routes/modules/[id]/+page.svelte`, `src/routes/modules/[id]/sign/+page.svelte`), ~30 lines changed

## Problem

Three high-interaction learner controls feel slightly stiff or inconsistent compared to `.btn` (`scale(0.97)` over `150ms var(--ease-out)`):

1. **Dashboard status filter tabs (`src/routes/+page.svelte:432, 457, 480`)**: use bare Tailwind `transition-colors` (inherits default ease-in `cubic-bezier(0.4, 0, 0.2, 1)`) and omit `:active` press scale.
2. **Quiz choice cards (`src/routes/modules/[id]/+page.svelte:1023`)**: use `active:scale-[0.99]`, which is shallower than the `0.95–0.98` tactile range in `AUDIT.md` §3 and barely perceptible on workshop tablets.
3. **Sign-off acknowledgment checkbox card (`src/routes/modules/[id]/sign/+page.svelte:352`)**: large `44px+` clickable `<label>` has zero transition or `:active` press feedback.

Current code excerpts:

```svelte
<!-- src/routes/+page.svelte:432, 457, 480 — current (all 3 tabs) -->
class={`inline-flex h-[40px] items-center gap-2 rounded-[7px] border px-3.5 text-[13px] font-semibold transition-colors ${
	activeTab === "action"
		? "border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
		: "border-transparent text-ink-secondary hover:bg-surface/60 hover:text-ink"
}`}
```

```svelte
<!-- src/routes/modules/[id]/+page.svelte:1023 — current -->
class={`quiz-choice flex min-h-[52px] min-w-0 cursor-pointer items-start gap-3.5 rounded-lg border-2 px-4 py-3 transition-[background-color,border-color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.99] focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-navy ${
```

```svelte
<!-- src/routes/modules/[id]/sign/+page.svelte:352 — current -->
<label class="flex min-h-[44px] cursor-pointer items-start gap-3 rounded-lg border border-border-subtle bg-canvas p-3.5">
```

## Target

1. **Dashboard status tabs (`src/routes/+page.svelte`)**: add class `status-tab` and replace `transition-colors` with:
   ```text
   transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.97]
   ```
   Under `@media (prefers-reduced-motion: reduce)`: `.status-tab:active { transform: none; }`.
2. **Quiz choices (`src/routes/modules/[id]/+page.svelte:1023`)**: change `active:scale-[0.99]` → `active:scale-[0.98]` (large full-width cards stay subtle while staying inside the `0.95–0.98` range; reduced motion already sets `.quiz-choice:active { transform: none; }`).
3. **Sign-off acknowledgment card (`src/routes/modules/[id]/sign/+page.svelte:352`)**: add class `ack-card` with:
   ```text
   ack-card flex min-h-[44px] cursor-pointer items-start gap-3 rounded-lg border border-border-subtle bg-canvas p-3.5 transition-[background-color,border-color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.98]
   ```
   Plus hover-gated subtle highlight (`@media (hover: hover) and (pointer: fine) { .ack-card:hover { border-color: var(--color-border); background-color: var(--color-surface-alt); } }`) and reduced motion (`.ack-card:active { transform: none; }`).

## Repo conventions to follow

- `.btn` exemplar in `src/app.css:96-108`: `scale(0.97)`, `150ms–160ms var(--ease-out)`, hover gated with `@media (hover: hover) and (pointer: fine)`, `:active { transform: none; }` under `prefers-reduced-motion: reduce`.
- Never use `transition: all`; always list exact properties.

## Steps

1. In `src/routes/+page.svelte`:
   - On all three `role="tab"` buttons (`L432`, `L457`, `L480`), replace `transition-colors` with `status-tab transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.97]`.
   - Add a `<style>` block (if none exists) with:
     ```css
     @media (prefers-reduced-motion: reduce) {
     	.status-tab:active {
     		transform: none;
     	}
     }
     ```
2. In `src/routes/modules/[id]/+page.svelte:1023`, change `active:scale-[0.99]` to `active:scale-[0.98]`.
3. In `src/routes/modules/[id]/sign/+page.svelte`:
   - Update the acknowledgment `<label>` (`L352`) to add `ack-card transition-[background-color,border-color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.98]`.
   - Add a `<style>` block (if none exists) with:
     ```css
     @media (hover: hover) and (pointer: fine) {
     	.ack-card:hover {
     		border-color: var(--color-border);
     		background-color: var(--color-surface-alt);
     	}
     }

     @media (prefers-reduced-motion: reduce) {
     	.ack-card:active {
     		transform: none;
     	}
     }
     ```

## Boundaries

- Do NOT modify `.btn` or `.module-card` in `src/app.css`.
- Do NOT change tab filtering behavior, quiz selection logic, or signature validation.
- Do NOT add new dependencies.
- If cited lines have drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Click/tap each dashboard tab (`Action Needed`, `Current`, `All Modules`): confirm crisp press feedback (`scale(0.97)`) and snappy `var(--ease-out)` color shift matching `.btn`.
  - Tap quiz choices (mouse or tablet emulation): confirm subtle but clearly tactile `scale(0.98)` response without text jitter.
  - Tap the acknowledgment box on `/modules/[id]/sign`: confirm gentle `scale(0.98)` press and hover-gated border/tint on desktop pointer only (no sticky hover on touch).
  - Toggle `prefers-reduced-motion: reduce`: confirm all three controls drop `:active` scale while keeping color/border transition.
- **Done when**: All three interactive surfaces match the app's tactile press language and mechanical checks pass.
