# 006 — Convert player header progress bar and scrubber fills from `width` to GPU `scaleX`

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: HIGH
- **Category**: Performance & Easing
- **Estimated scope**: 1 file (`src/routes/modules/[id]/+page.svelte`), ~40 lines changed

## Problem

Three progress fills in `src/routes/modules/[id]/+page.svelte` animate or mutate layout `width`:

1. **Header progress bar (`L684-L689`)**: uses `transition-[width] duration-200` with `style="width: ${progressPct}%"`. Animating `width` triggers layout + paint + composite, AND omits a timing function so Tailwind applies its default ease-in curve (`cubic-bezier(0.4, 0, 0.2, 1)`).
2. **Scrubber watched & current fills (`L815-L825`)**: mutate `style="width: ...%"` on every `ontimeupdate` tick during live HTML5 video playback, causing repeated layout + paint passes on Android workshop tablets.

Current code excerpts:

```svelte
<!-- src/routes/modules/[id]/+page.svelte:684-689 — current -->
<div class="h-[3px] w-full bg-border-subtle">
	<div
		class={`h-full transition-[width] duration-200 ${gatesDone ? "bg-compliant" : "bg-navy"}`}
		style={`width: ${progressPct}%`}
	></div>
</div>
```

```svelte
<!-- src/routes/modules/[id]/+page.svelte:815-825 — current -->
<div class="pointer-events-none absolute inset-x-0 h-1.5 overflow-visible rounded-full bg-border-subtle">
	{#if !play.can_seek && duration > 0}
		<div
			class="absolute inset-y-0 left-0 rounded-full bg-navy/20"
			style={`width: ${Math.min(100, (maxWatched / duration) * 100)}%`}
		></div>
	{/if}
	<div
		class="absolute inset-y-0 left-0 rounded-full bg-navy"
		style={`width: ${duration > 0 ? Math.min(100, (current / duration) * 100) : 0}%`}
	></div>
```

## Target

Switch all three bars to `transform: scaleX(...)` with `transform-origin: left` (GPU-composited, zero layout invalidation):

1. **Header progress bar:**
   - Outer track has `overflow-hidden`.
   - Inner fill has `h-full w-full origin-left` with `style={`transform: scaleX(${progressPct / 100})`}`.
   - Timing:
     - Checkpoint modules (`totalCheckpoints > 0`): `transition: transform 200ms var(--ease-out), background-color 200ms ease` (discrete step jumps feel crisp).
     - Watch-only modules (`totalCheckpoints === 0`): `transition: transform 120ms linear, background-color 200ms ease` (constant playback progress uses `linear` per `AUDIT.md` §2).
2. **Scrubber watched & current fills:**
   - Wrap the two fill bars inside an inner `<div class="absolute inset-0 overflow-hidden rounded-full">` so rounded ends stay crisp while checkpoint dot markers remain in the outer `overflow-visible` container (so dots never clip vertically).
   - Both fill bars use `absolute inset-0 origin-left` + `style={`transform: scaleX(${ratio})`}` (clamped `0`–`1`), no transition (tracks `current` / `maxWatched` directly on scrub and playback without lag).
3. **Reduced motion (`@media (prefers-reduced-motion: reduce)`):**
   - Header progress bar updates immediately without transform easing while keeping `background-color 150ms ease`.

```css
/* target in src/routes/modules/[id]/+page.svelte <style> */
.header-progress-fill {
	transform-origin: left center;
	transition:
		transform 200ms var(--ease-out),
		background-color 200ms ease;
}

.header-progress-fill[data-continuous="true"] {
	transition:
		transform 120ms linear,
		background-color 200ms ease;
}

@media (prefers-reduced-motion: reduce) {
	.header-progress-fill,
	.header-progress-fill[data-continuous="true"] {
		transition: background-color 150ms ease;
	}
}
```

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);` (or `var(--duration-base)` if Plan `004` is already applied).
- Animate only `transform` and `opacity` (never `width`/`height`, per `DESIGN.md` and `AUDIT.md` §5).

## Steps

1. In `src/routes/modules/[id]/+page.svelte:684-689`, replace the header progress bar markup with:
   ```svelte
   <div class="h-[3px] w-full overflow-hidden bg-border-subtle">
   	<div
   		data-continuous={totalCheckpoints === 0 ? "true" : "false"}
   		class={`header-progress-fill h-full w-full ${gatesDone ? "bg-compliant" : "bg-navy"}`}
   		style={`transform: scaleX(${Math.max(0, Math.min(1, progressPct / 100))})`}
   	></div>
   </div>
   ```
2. In `src/routes/modules/[id]/+page.svelte:815-825`, wrap the two scrubber fills inside `<div class="absolute inset-0 overflow-hidden rounded-full">` and switch both from `width` to `transform: scaleX(...)`:
   ```svelte
   <div class="pointer-events-none absolute inset-x-0 h-1.5 overflow-visible rounded-full bg-border-subtle">
   	<div class="absolute inset-0 overflow-hidden rounded-full">
   		{#if !play.can_seek && duration > 0}
   			<div
   				class="absolute inset-0 origin-left bg-navy/20"
   				style={`transform: scaleX(${Math.max(0, Math.min(1, maxWatched / duration))})`}
   			></div>
   		{/if}
   		<div
   			class="absolute inset-0 origin-left bg-navy"
   			style={`transform: scaleX(${duration > 0 ? Math.max(0, Math.min(1, current / duration)) : 0})`}
   		></div>
   	</div>
   	{#if duration > 0}
   ```
   (Keep the existing `{#each play.segments as segment}` checkpoint dots untouched right below that inner wrapper.)
3. Add `.header-progress-fill` CSS and its `@media (prefers-reduced-motion: reduce)` rule from Target into `<style>` in `src/routes/modules/[id]/+page.svelte`.

## Boundaries

- Do NOT modify any file other than `src/routes/modules/[id]/+page.svelte`.
- Do NOT change the `<input type="range">` scrubber logic or checkpoint dot positioning (`left: ...%` is static once `duration` loads).
- Do NOT add new dependencies.
- If lines in `src/routes/modules/[id]/+page.svelte` have drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Open Chrome DevTools → Rendering → enable **Paint flashing** and play a training video for 10 seconds: confirm the scrubber track does NOT flash green on every `timeupdate` tick.
  - Drag the scrubber rapidly back and forth: confirm the navy fill stays tightly aligned with the thumb with zero lag and rounded ends do not stretch awkwardly.
  - Complete a checkpoint: confirm the top 3px header bar glides smoothly right using `var(--ease-out)` and turns compliant green on the final checkpoint.
  - Check a 0-checkpoint watch-only module: confirm the top bar advances evenly (`linear`) while watching.
- **Done when**: Zero `width:` progress animations remain in `src/routes/modules/[id]/+page.svelte`, scrubber paint flashing is eliminated during playback, and mechanical checks pass.
