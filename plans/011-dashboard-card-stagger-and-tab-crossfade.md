# 011 — Add capped non-blocking card stagger and tab view crossfade on dashboard

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: LOW
- **Category**: Cohesion & tokens / Missed opportunities
- **Estimated scope**: 1 file (`src/routes/+page.svelte`), ~60 lines changed

## Problem

In `src/routes/+page.svelte`:
1. When module data finishes loading (`L522-L543` → `L595-L607`), up to 24 module cards snap into the grid simultaneously with no entrance or stagger (`AUDIT.md` §7 recommends a `30–80ms` non-blocking stagger on group entrances).
2. Switching status tabs (`Action Needed` / `Current` / `All Modules`, `L431, 456, 479`) swaps between the compliant banner (`L545`), empty state (`L568`), and card grid (`L595`) instantaneously with zero crossfade.

Current code excerpts:

```svelte
<!-- src/routes/+page.svelte:544-545, 567-568, 594-603 — current -->
		{:else if activeTab === "action" && actionModules.length === 0 && classifiedModules.length > 0}
			<div class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-compliant-border bg-compliant-bg px-6 py-7">
...
		{:else if filteredEntries.length === 0}
			<div class="card-surface flex flex-wrap items-center justify-between gap-4 p-6">
...
		{:else}
			<ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each visibleEntries as entry (entry.item.id)}
					...
					<li class="flex min-w-0">
```

## Target

1. **Tab view crossfade (`.tab-panel`)**: wrap the post-loading view branches (`activeTab === "action"` compliant banner, empty state, and module grid) in `{#key `${activeTab}:${pageIndex}`}` inside a `.tab-panel` container using `@starting-style` (`opacity: 0; transform: translateY(4px)` → `180ms var(--ease-out)`).
2. **Non-blocking capped card stagger (`.module-card-item`)**: each `<li>` in the grid sets inline `--stagger-index: ${Math.min(index, 8)}` so cards 0–8 stagger by `35ms` (`0ms` to `280ms` max total delay) and cards 9–23 join at `280ms` rather than trailing for a full second. Stagger uses `opacity` + `translateY(6px)` (`200ms var(--ease-out)`) via `@starting-style` and NEVER blocks pointer events (`pointer-events` remains active throughout).
3. **Reduced motion**: drop all `transform` and stagger delays (`transition-delay: 0ms`), keeping a crisp `150ms ease` opacity fade on `.tab-panel` only (cards appear immediately with the panel).

```css
/* target in src/routes/+page.svelte <style> */
.tab-panel {
	opacity: 1;
	transform: translateY(0);
	transition:
		opacity 180ms var(--ease-out),
		transform 180ms var(--ease-out);
}

.module-card-item {
	opacity: 1;
	transform: translateY(0);
	transition:
		opacity 200ms var(--ease-out) calc(var(--stagger-index, 0) * 35ms),
		transform 200ms var(--ease-out) calc(var(--stagger-index, 0) * 35ms);
}

@starting-style {
	.tab-panel {
		opacity: 0;
		transform: translateY(4px);
	}

	.module-card-item {
		opacity: 0;
		transform: translateY(6px);
	}
}

@media (prefers-reduced-motion: reduce) {
	.tab-panel {
		transform: none;
		transition: opacity 150ms ease;
	}

	.module-card-item {
		transform: none;
		transition: none;
	}

	@starting-style {
		.tab-panel {
			opacity: 0;
			transform: none;
		}

		.module-card-item {
			opacity: 1;
			transform: none;
		}
	}
}
```

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- Stagger range `30–80ms` (`35ms` chosen for crispness on a dashboard), never blocking interaction (`AUDIT.md` §7).
- Do NOT animate individual card properties via a CSS variable on the parent (each `<li>` carries its own `--stagger-index` for its own `transition-delay`, not driving child transforms — `AUDIT.md` §5).

## Steps

1. In `src/routes/+page.svelte`, keep `{#if error}` and `{:else if loading && !data}` outside `{#key}`. Wrap the three loaded tab-content branches (`L544-L685`, including the pagination bar) inside:
   ```svelte
   {:else}
   	{#key `${activeTab}:${pageIndex}`}
   		<div class="tab-panel space-y-4">
   			{#if activeTab === "action" && actionModules.length === 0 && classifiedModules.length > 0}
   				...
   			{:else if filteredEntries.length === 0}
   				...
   			{:else}
   				<ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
   					{#each visibleEntries as entry, index (entry.item.id)}
   						...
   						<li
   							class="module-card-item flex min-w-0"
   							style={`--stagger-index: ${Math.min(index, 8)}`}
   						>
   ```
2. Add the exact Target CSS into `<style>` in `src/routes/+page.svelte` (preserving `.status-tab` rules if Plan `009` is already applied).

## Boundaries

- Do NOT modify `ModuleThumbnail.svelte` or `.module-card` hover/active styles in `src/app.css`.
- Do NOT animate the skeleton cards themselves (keep skeleton shimmer as-is).
- Do NOT add new dependencies.
- If `src/routes/+page.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Reload dashboard and switch between `Action Needed`, `Current`, and `All Modules` at normal speed and `10%` DevTools animation speed:
    - Confirm cards settle smoothly in a tight wave (`35ms` apart, capped at card 9) without delaying clicks — click a card mid-stagger and confirm navigation triggers immediately.
    - Confirm switching between a card grid and the `"All training is up to date"` or empty state fades cleanly (`180ms`) instead of teleporting.
  - Toggle `prefers-reduced-motion: reduce`: confirm zero stagger and zero vertical translate, with a gentle `150ms ease` panel opacity fade.
- **Done when**: Dashboard loads and tab switches feel crisp and cohesive without feeling slow, clicks work immediately during stagger, and mechanical checks pass.
