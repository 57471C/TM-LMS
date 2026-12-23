# 001 — Smooth first-checkpoint entrance, blur crossfade, and submit beat

- **Status**: DONE
- **Commit**: cc44bff
- **Severity**: HIGH
- **Category**: Physicality & origin / Cohesion & tokens
- **Estimated scope**: 1 file (`src/routes/modules/[id]/+page.svelte`), ~60 lines changed

## Problem

Three issues make entering and leaving a quiz checkpoint feel blunt even after recent choreography work:

1. **First checkpoint card teleports.** `renderedQuizSegment` starts as `null` (`src/routes/modules/[id]/+page.svelte:45`). When `openQuiz()` runs for Checkpoint 1 (`src/routes/modules/[id]/+page.svelte:118-128`), it sets `renderedQuizSegment = active` and `quizOpen = true` in the same reactive flush. `{#if renderedQuizSegment}` (`src/routes/modules/[id]/+page.svelte:771-773`) mounts `<form class="stage-panel-card">` already inside `.stage-panel[data-open="true"]`. Without `@starting-style`, the browser has no pre-entry computed style to transition from, so Checkpoint 1 snaps in at full opacity/scale while only Checkpoints 2+ animate.
2. **Shallow scale and unmasked crossfade.** `.stage-panel-card` (`src/routes/modules/[id]/+page.svelte:1106-1120`) starts at `scale(0.985)` (shallower than the `0.9–0.97` physicality range) and fades without subtle `filter: blur(2px)` masking over the dimmed video frame.
3. **Abrupt post-submit exit.** In `submitQuiz()` (`src/routes/modules/[id]/+page.svelte:353-386`), `closeQuiz()` executes immediately on API response with no brief visual confirmation beat showing pass/fail before clearing back to video.

Current code excerpts:

```ts
/* src/routes/modules/[id]/+page.svelte:45 — current */
let renderedQuizSegment = $state<PlaySegment | null>(null);
```

```ts
/* src/routes/modules/[id]/+page.svelte:118-128 — current */
function openQuiz() {
	if (!active || quizOpen) return;
	drawerOpen = false;
	videoEnded = false;
	renderedQuizSegment = active;
	quizOpen = true;
	picks = {};
	questionErrors = {};
	quizScrollEl?.scrollTo({ top: 0 });
	videoEl?.pause();
}
```

```svelte
<!-- src/routes/modules/[id]/+page.svelte:771-778 — current -->
{#if renderedQuizSegment}
	<form
		class="stage-panel-card card-surface my-auto w-full max-w-3xl space-y-5 border-2 border-navy p-5 shadow-[0_18px_48px_rgba(2,22,61,0.38)] sm:p-6"
		onsubmit={(event) => {
			event.preventDefault();
			void submitQuiz();
		}}
	>
```

```css
/* src/routes/modules/[id]/+page.svelte:1106-1120 — current */
.stage-panel-card {
	opacity: 0;
	transform: translateY(8px) scale(0.985);
	transition:
		opacity 160ms var(--ease-out),
		transform 160ms var(--ease-out);
}

.stage-panel[data-open="true"] .stage-panel-card {
	opacity: 1;
	transform: translateY(0) scale(1);
	transition:
		opacity 240ms var(--ease-out) 35ms,
		transform 240ms var(--ease-out) 35ms;
}
```

## Target

1. `.stage-panel-card` transitions `opacity`, `transform`, and `filter` with `@starting-style` so first mount animates identically to subsequent opens:

```css
/* target */
.stage-panel-card {
	opacity: 0;
	transform: translateY(8px) scale(0.96);
	filter: blur(2px);
	transition:
		opacity 160ms var(--ease-out),
		transform 160ms var(--ease-out),
		filter 160ms var(--ease-out),
		border-color 150ms var(--ease-out);
}

.stage-panel[data-open="true"] .stage-panel-card {
	opacity: 1;
	transform: translateY(0) scale(1);
	filter: blur(0px);
	transition:
		opacity 240ms var(--ease-out) 35ms,
		transform 240ms var(--ease-out) 35ms,
		filter 240ms var(--ease-out) 35ms,
		border-color 150ms var(--ease-out);

	@starting-style {
		opacity: 0;
		transform: translateY(8px) scale(0.96);
		filter: blur(2px);
	}
}
```

2. Reduced-motion keeps the opacity fade (including on first mount) and removes movement and blur:

```css
/* target inside @media (prefers-reduced-motion: reduce) */
.stage-panel-card,
.stage-panel[data-open="true"] .stage-panel-card {
	transform: none !important;
	filter: none !important;
	transition: opacity 150ms ease !important;
	transition-delay: 0ms !important;
}

.stage-panel[data-open="true"] .stage-panel-card {
	@starting-style {
		opacity: 0;
	}
}
```

3. On `/answer` resolution in `submitQuiz()`, show a `180ms` visual pass/fail confirmation beat (`0ms` when `window.matchMedia("(prefers-reduced-motion: reduce)").matches`) on the quiz card border, header `StatusBadge`, and submit button before calling `closeQuiz()`:
   - Pass (`result.action !== "restart" && result.segment_result === "tick"`): card border shifts to `border-compliant`, header badge switches to `tone="compliant" label="Passed"`, submit button shows `CheckCircle2` + `"Passed"`.
   - Fail (`result.action === "restart"` or `result.segment_result === "cross"`): card border shifts to `border-critical`, header badge switches to `tone="critical" label={result.action === "restart" ? "Retry Required" : "Not Passed"}`, submit button shows `"Not Passed"`.
   - Keep `pending = true` during the `180ms` beat so double-submission is impossible, then close the quiz and release `pending = false`. Clear the feedback state on `openQuiz()`, `refresher()`, and `onMount` cleanup.

## Repo conventions to follow

- Global easing token lives in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- Exemplar overlay CSS transitions live in `src/routes/modules/[id]/+page.svelte:1073-1120` (`.stage-scrim` and `.stage-panel` using `data-open="true"|"false"` and `inert`).
- Semantic colors from `src/app.css`: `border-compliant`, `border-critical`, `StatusBadge` tones `"info" | "compliant" | "critical"`.
- Keep all UI durations under `300ms`; never use `scale(0)` or `transition: all`.

## Steps

1. In `src/routes/modules/[id]/+page.svelte`, add reactive state and a timer handle near `renderedQuizSegment` (`L45`):
   ```ts
   let submitFeedback = $state<"pass" | "fail-restart" | "fail-cross" | null>(null);
   let submitBeatTimer: ReturnType<typeof setTimeout> | null = null;
   ```
   Add a small helper:
   ```ts
   function clearSubmitBeat() {
   	if (submitBeatTimer) {
   		clearTimeout(submitBeatTimer);
   		submitBeatTimer = null;
   	}
   }

   function prefersReducedMotion(): boolean {
   	return (
   		typeof window !== "undefined" &&
   		window.matchMedia("(prefers-reduced-motion: reduce)").matches
   	);
   }
   ```
2. Call `clearSubmitBeat(); submitFeedback = null;` inside `openQuiz()` (`L118-L128`), inside `refresher()` (`L401-L407`), and call `clearSubmitBeat()` inside the `onMount` cleanup function (`L187-L190`).
3. In `submitQuiz()` (`L353-L390`), wrap the post-response close + playback handoff in a `180ms` beat (or `0ms` if `prefersReducedMotion()`):
   - Keep `pending = true` until the beat completes (move `pending = false` into a `finish()` callback for success paths, while still setting `pending = false` in `catch`).
   - For `result.action === "restart"`: update `play.unlocked_segment`, `maxWatched`, `lastPlaybackTime`, `current`, set `submitFeedback = "fail-restart"`, wait `beatMs = prefersReducedMotion() ? 0 : 180`, then set `noticeTone`, `notice`, call `closeQuiz()`, update `videoEl.currentTime` / `videoEl.play()`, and set `pending = false`.
   - For pass/cross: update `play.segment_results` and `play.unlocked_segment`, set `submitFeedback = result.segment_result === "tick" ? "pass" : "fail-cross"`, wait `beatMs`, then set `noticeTone`, `notice`, call `closeQuiz()`, advance `videoEl`, and set `pending = false`.
   - Guard the timer callback with `if (!quizOpen) return;` so manual close (admin) or `refresher()` cannot be overwritten.
4. Update `<form class="stage-panel-card ...">` (`L772-L778`):
   - Switch border class based on `submitFeedback`: `submitFeedback === "pass" ? "border-compliant" : submitFeedback ? "border-critical" : "border-navy"`.
   - Update the header `<StatusBadge>` (`L790`) to reflect `submitFeedback`:
     - `"pass"` → `tone="compliant" label="Passed"`
     - `"fail-restart"` → `tone="critical" label="Retry Required"`
     - `"fail-cross"` → `tone="critical" label="Not Passed"`
     - `null` → `tone="info" label="Quiz Required"`
   - Update the submit button (`L902-L915`) to display `CheckCircle2` + `"Passed"` when `submitFeedback === "pass"`, `"Not Passed"` when `submitFeedback === "fail-restart" || submitFeedback === "fail-cross"`, spinner + `"Checking…"` while `pending` without feedback, and `"Submit Checkpoint"` otherwise.
5. Update `.stage-panel-card` and its `@media (prefers-reduced-motion: reduce)` block (`L1106-L1160`) to the exact Target CSS above.

## Boundaries

- Do NOT modify any file other than `src/routes/modules/[id]/+page.svelte`.
- Do NOT move the `{#if notice}` banner or change `videoEl.play()` post-close delay in this plan (handled in Plan `002`).
- Do NOT touch the Checkpoints drawer or header progress indicator (handled in Plan `003`).
- Do NOT add new npm dependencies.
- If lines in `src/routes/modules/[id]/+page.svelte` have drifted from commit `cc44bff`, STOP and report instead of improvising.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run lint` — expect 0 Biome errors.
  - Run `npm run build` — expect clean Vite/SvelteKit build.
- **Feel check**:
  - Open a module with checkpoints in Chrome DevTools at `10%` animation playback speed (Animations panel).
  - Trigger **Checkpoint 1** (fresh page load): confirm the quiz card glides up from `translateY(8px) scale(0.96)` with a soft `2px` blur settling to sharp, rather than snapping in.
  - Submit a passing answer and a failing answer: confirm the card border + badge show a crisp `180ms` green/red confirmation beat before the card fades and blurs out smoothly.
  - Toggle `prefers-reduced-motion: reduce` in DevTools Rendering panel: confirm first-open and close both do a clean `150ms ease` opacity fade with zero translate, scale, or blur, and the submit beat skips straight to close (`0ms`).
- **Done when**: Checkpoint 1 animates identically to Checkpoints 2+, blur crossfade has no double-exposed sharpness artifact, submit beat is visible without feeling sluggish, and all mechanical checks pass.
