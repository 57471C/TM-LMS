# 003 — Remove Checkpoints drawer and add compact top-bar step-dot progress counter

- **Status**: DONE
- **Commit**: cc44bff
- **Severity**: MEDIUM
- **Category**: Physicality & origin / Purpose & frequency
- **Estimated scope**: 1 file (`src/routes/modules/[id]/+page.svelte`), ~120 lines deleted, ~70 lines added

## Problem

The Checkpoints slide-over drawer (`src/routes/modules/[id]/+page.svelte:488-500`, `974-1057`) teleports in and out via bare `{#if drawerOpen}` with zero transition or interruptibility, and is unnecessary learner chrome:
- Learners cannot click checkpoints in the drawer to seek (seeking is locked).
- `Sign and Finish` and `Take Refresher Again` are already in the bottom control bar (`L702-L722`) and completion overlay (`L946-L962`).
- Detailed Pass/Fail results are already shown on `/modules/[id]/sign`.

Instead of animating a drawer learners don't need, removing the drawer and replacing the top-right header pill (`L477-L501`) with a compact Tap-Into-Safety-style step-dot progress indicator gives learners an at-a-glance sense of progress without clutter.

Current code excerpts:

```ts
/* src/routes/modules/[id]/+page.svelte:43, 120, 179-185 — current */
let drawerOpen = $state(false);
...
drawerOpen = false;
...
const onKeydown = (event: KeyboardEvent) => {
	if (event.key === "Escape" && drawerOpen) {
		drawerOpen = false;
	}
};
```

```svelte
<!-- src/routes/modules/[id]/+page.svelte:477-501 — current -->
<div class="flex shrink-0 items-center gap-1.5">
	<span class="rounded-full border border-navy-tint-border bg-navy-tint px-2.5 py-1 font-mono text-[11px] font-semibold text-navy tabular-nums">
		{#if totalCheckpoints === 0}
			{gatesDone ? "Video Watched" : "Watch to End"}
		{:else if gatesDone}
			All {totalCheckpoints} Done
		{:else}
			<span class="sm:hidden">CP {Math.min(completedCheckpoints + 1, totalCheckpoints)}/{totalCheckpoints}</span>
			<span class="hidden sm:inline">Checkpoint {Math.min(completedCheckpoints + 1, totalCheckpoints)} of {totalCheckpoints}</span>
		{/if}
	</span>
	{#if totalCheckpoints > 0 || play.has_completion || gatesDone}
		<button
			type="button"
			onclick={() => (drawerOpen = !drawerOpen)}
			aria-expanded={drawerOpen}
			class={`btn btn-secondary h-[38px] shrink-0 px-2.5 text-[12px] ${
				drawerOpen ? "border-navy-tint-border bg-navy-tint text-navy" : ""
			}`}
		>
			<ListChecks class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
			<span class="hidden sm:inline">{totalCheckpoints > 0 ? "Checkpoints" : "Status"}</span>
		</button>
	{/if}
</div>
```

```svelte
<!-- src/routes/modules/[id]/+page.svelte:974-1057 — current (to remove) -->
<!-- Checkpoints Slide-Over Drawer -->
{#if drawerOpen}
	<button
		type="button"
		class="absolute inset-0 z-30 cursor-default bg-ink/25"
		aria-label="Close checkpoints"
		onclick={() => (drawerOpen = false)}
	></button>
	<aside ...>
		...
	</aside>
{/if}
```

## Target

1. **Delete all Checkpoints drawer code** (`drawerOpen`, `Escape` handler, `segmentStatus()`, `ListChecks` import, drawer toggle button, `{#if drawerOpen}` backdrop and `<aside>`).
2. **Compact step-dot progress indicator** in the top bar right slot (`L477-L501`):
   - **Modules with `1` to `8` checkpoints:** render `totalCheckpoints + 1` dots (1 per checkpoint + 1 final Sign-Off dot) beside a compact tabular counter (`Step X of Y` on `sm+`, `X/Y` on narrow screens, or `Complete` when `cycleCompleted`).
     - Checkpoint passed (`segment_results[pos] === "tick"`): `border-compliant bg-compliant` (filled green dot).
     - Checkpoint not passed (`segment_results[pos] === "cross"`): `border-critical bg-critical` (filled red dot).
     - Current active checkpoint (`!gatesDone && pos === play.unlocked_segment`): `border-navy bg-navy-tint` with centered `h-1.5 w-1.5 rounded-full bg-navy` inner dot.
     - Upcoming checkpoint: `border-border bg-surface` (hollow outline).
     - Final Sign-Off dot: `border-compliant bg-compliant` when `cycleCompleted`; active navy ring + inner dot when `canSignOff`; hollow `border-border bg-surface` while `!gatesDone`.
   - **Watch-only modules (`totalCheckpoints === 0`):** render 2 dots (Watch + Sign-Off):
     - Dot 1 (Watch): filled green (`border-compliant bg-compliant`) when `gatesDone`; active navy ring + inner dot when `!gatesDone`.
     - Dot 2 (Sign-Off): filled green when `cycleCompleted`; active navy ring + inner dot when `canSignOff`; hollow outline when `!gatesDone`.
   - **Overflow guard (`totalCheckpoints > 8`):** fall back to the compact text pill (`Checkpoint X of N` / `All N Done`) so a long module never crowds a 600px–1024px tablet header.
3. **Dot transition styling:**

```css
/* target */
.step-dot {
	transition:
		background-color 200ms var(--ease-out),
		border-color 200ms var(--ease-out),
		transform 200ms var(--ease-out);
}

.step-dot-core {
	transition:
		opacity 200ms var(--ease-out),
		transform 200ms var(--ease-out);
}

@media (prefers-reduced-motion: reduce) {
	.step-dot {
		transform: none !important;
		transition:
			background-color 150ms ease,
			border-color 150ms ease !important;
	}

	.step-dot-core {
		transform: none !important;
		transition: opacity 150ms ease !important;
	}
}
```

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- Compliance semantic colors in `src/app.css:35-65` (`--color-compliant`, `--color-critical`, `--color-navy`, `--color-navy-tint`, `--color-border`, `--color-surface`).
- `tabular-nums` rule from `DESIGN.md` on every step counter.
- Clean unused imports/helpers created by deletion (`ListChecks`, `StatusTone`, `segmentStatus`) so Biome and `svelte-check` stay zero-warning.

## Steps

1. In `src/routes/modules/[id]/+page.svelte`:
   - Remove `ListChecks` from the `lucide-svelte` import (`L11`).
   - Check if `type StatusTone` (`L20`) is still used anywhere in the file; remove `type StatusTone` from the `StatusBadge` import if unused.
   - Remove `let drawerOpen = $state(false);` (`L43`) and `drawerOpen = false;` from `openQuiz()` (`L120`).
   - Remove `onKeydown`, `document.addEventListener("keydown", onKeydown)`, and `document.removeEventListener("keydown", onKeydown)` from `onMount()` (`L179-L190`).
   - Remove `segmentStatus()` (`L418-L424`).
   - Remove the entire `<!-- Checkpoints Slide-Over Drawer -->` block (`L974-L1057`).
2. Add derived step helpers near `progressPct` (`L72-L85`):
   ```ts
   type StepDotState = "passed" | "failed" | "current" | "upcoming";
   type StepDot = { key: string; label: string; state: StepDotState };

   const stepDots = $derived.by((): StepDot[] => {
   	if (!play || play.segments.length > 8) return [];
   	if (play.segments.length === 0) {
   		return [
   			{
   				key: "watch",
   				label: gatesDone ? "Video watched" : "Watch video",
   				state: gatesDone ? "passed" : "current",
   			},
   			{
   				key: "sign",
   				label: cycleCompleted
   					? "Signed off"
   					: canSignOff
   						? "Sign-off ready"
   						: "Sign-off",
   				state: cycleCompleted ? "passed" : canSignOff ? "current" : "upcoming",
   			},
   		];
   	}
   	const dots: StepDot[] = play.segments.map((segment) => {
   		const result = play.segment_results[String(segment.position)];
   		const state: StepDotState =
   			result === "tick"
   				? "passed"
   				: result === "cross"
   					? "failed"
   					: !gatesDone && play.unlocked_segment === segment.position
   						? "current"
   						: "upcoming";
   		return {
   			key: segment.id,
   			label: `Checkpoint ${segment.position + 1}: ${segment.title}`,
   			state,
   		};
   	});
   	dots.push({
   		key: "sign",
   		label: cycleCompleted ? "Signed off" : canSignOff ? "Sign-off ready" : "Sign-off",
   		state: cycleCompleted ? "passed" : canSignOff ? "current" : "upcoming",
   	});
   	return dots;
   });

   const totalSteps = $derived(totalCheckpoints === 0 ? 2 : totalCheckpoints + 1);
   const currentStep = $derived(
   	cycleCompleted
   		? totalSteps
   		: gatesDone
   			? totalSteps
   			: totalCheckpoints === 0
   				? 1
   				: Math.min(completedCheckpoints + 1, totalCheckpoints),
   );
   ```
3. Replace the header right-side `<div class="flex shrink-0 items-center gap-1.5">` block (`L477-L501`) with:
   ```svelte
   <div
   	role="group"
   	aria-label={cycleCompleted ? "Module complete" : `Step ${currentStep} of ${totalSteps}`}
   	class="flex shrink-0 items-center gap-2"
   >
   	{#if stepDots.length > 0}
   		<div class="flex items-center gap-1.5" aria-hidden="true">
   			{#each stepDots as dot (dot.key)}
   				<span
   					title={dot.label}
   					class={`step-dot relative flex h-3 w-3 items-center justify-center rounded-full border-2 ${
   						dot.state === "passed"
   							? "border-compliant bg-compliant"
   							: dot.state === "failed"
   								? "border-critical bg-critical"
   								: dot.state === "current"
   									? "border-navy bg-navy-tint scale-110"
   									: "border-border bg-surface"
   					}`}
   				>
   					<span
   						class={`step-dot-core h-1.5 w-1.5 rounded-full bg-navy ${
   							dot.state === "current" ? "scale-100 opacity-100" : "scale-75 opacity-0"
   						}`}
   					></span>
   				</span>
   			{/each}
   		</div>
   		<span class="font-mono text-[11px] font-semibold text-ink-secondary tabular-nums">
   			{#if cycleCompleted}
   				Done
   			{:else}
   				<span class="sm:hidden">{currentStep}/{totalSteps}</span>
   				<span class="hidden sm:inline">Step {currentStep} of {totalSteps}</span>
   			{/if}
   		</span>
   	{:else}
   		<span class="rounded-full border border-navy-tint-border bg-navy-tint px-2.5 py-1 font-mono text-[11px] font-semibold text-navy tabular-nums">
   			{#if gatesDone}
   				All {totalCheckpoints} Done
   			{:else}
   				<span class="sm:hidden">CP {Math.min(completedCheckpoints + 1, totalCheckpoints)}/{totalCheckpoints}</span>
   				<span class="hidden sm:inline">Checkpoint {Math.min(completedCheckpoints + 1, totalCheckpoints)} of {totalCheckpoints}</span>
   			{/if}
   		</span>
   	{/if}
   </div>
   ```
4. Add `.step-dot`, `.step-dot-core`, and their `@media (prefers-reduced-motion: reduce)` rules from Target into `<style>` in `src/routes/modules/[id]/+page.svelte`.

## Boundaries

- Do NOT modify any file other than `src/routes/modules/[id]/+page.svelte`.
- Do NOT remove `Sign and Finish` or `Take Refresher Again` from the bottom footer bar or completion overlay.
- Do NOT remove checkpoint dots from the bottom video scrubber.
- Do NOT add new dependencies.
- If lines in `src/routes/modules/[id]/+page.svelte` have drifted unexpectedly, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors (and zero unused imports/variables).
  - Run `npm run lint` — expect 0 Biome errors.
  - Run `npm run build` — expect clean build.
- **Feel check**:
  - Open a module with 2–4 checkpoints: confirm top bar shows `N + 1` clean dots with the active dot outlined in navy + inner dot, and no `Checkpoints` button or drawer exists.
  - Pass a checkpoint and fail a checkpoint (on second try): confirm the finished dot smoothly fills green or red over `200ms var(--ease-out)` while the active ring + inner dot advances to the next dot.
  - Open a 0-checkpoint watch-only module: confirm 2 dots (`Watch` + `Sign-Off`) render cleanly and advance when watched.
  - Check tablet width (`600px`–`768px`): confirm header does not wrap awkwardly or overflow horizontally.
  - Toggle `prefers-reduced-motion: reduce`: confirm dot color/opacity changes smoothly without `scale` movement.
- **Done when**: Drawer code is completely removed, compact step dots render for 0–8 checkpoints (and fall back cleanly for >8), dot transitions feel crisp, and all mechanical checks pass.
