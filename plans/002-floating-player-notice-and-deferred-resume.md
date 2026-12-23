# 002 — Float player notice overlay and defer video resume until scrim clears

- **Status**: DONE
- **Commit**: cc44bff
- **Severity**: HIGH
- **Category**: Interruptibility / Performance
- **Estimated scope**: 1 file (`src/routes/modules/[id]/+page.svelte`), ~90 lines changed

## Problem

Returning from a quiz checkpoint to the video feels blunt for two compounding reasons:

1. **Mid-transition ~40px vertical layout jump.** `{#if notice}` (`src/routes/modules/[id]/+page.svelte:539-560`) mounts as an in-flow `shrink-0` flex child directly above `<div class="relative flex min-h-0 flex-1 flex-col overflow-hidden">` (`L563`). When `submitQuiz()` sets `notice` and calls `closeQuiz()` in the same tick (`L354-L360`, `L373-L378`), the video stage and fading quiz overlay abruptly jump downward by ~40px mid-exit. Dismissing the notice (`L553`) or starting a refresher snaps the video stage back up ~40px.
2. **Video resumes unseen behind the opaque scrim.** In `submitQuiz()` (`L360-L364`, `L378-L385`), `videoEl.play()` fires synchronously at `t=0ms` alongside `closeQuiz()`, so playback and audio start while `.stage-scrim` (`180ms`) and `.stage-panel-card` (`160ms`) are still covering the video.

Current code excerpts:

```svelte
<!-- src/routes/modules/[id]/+page.svelte:539-563 — current -->
{#if notice}
	<div
		role="alert"
		class={`flex shrink-0 items-center justify-between gap-2 border-b px-3 py-1.5 text-[13px] font-medium sm:px-4 ${
			noticeTone === "compliant"
				? "border-compliant-border bg-compliant-bg text-compliant"
				: noticeTone === "critical"
					? "border-critical-border bg-critical-bg text-critical"
					: "border-info-border bg-info-bg text-info"
		}`}
	>
		<span class="min-w-0 flex-1">{notice}</span>
		<button
			type="button"
			onclick={() => (notice = "")}
			aria-label="Dismiss message"
			class="btn h-7 w-7 shrink-0 p-0 hover:bg-black/5"
		>
			<X class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
		</button>
	</div>
{/if}

<!-- Middle Stage -->
<div class="relative flex min-h-0 flex-1 flex-col overflow-hidden">
```

```ts
/* src/routes/modules/[id]/+page.svelte:360-364 — current */
closeQuiz();
if (videoEl) {
	videoEl.currentTime = result.restart_at_seconds;
	void videoEl.play();
}
```

```ts
/* src/routes/modules/[id]/+page.svelte:378-385 — current */
closeQuiz();
if (videoEl) {
	const nextTime = Math.min(videoEl.duration || checkpointAt, checkpointAt + 0.05);
	maxWatched = Math.max(maxWatched, nextTime);
	lastPlaybackTime = nextTime;
	current = nextTime;
	if (videoEl.currentTime >= checkpointAt - 0.05) videoEl.currentTime = nextTime;
	void videoEl.play();
}
```

## Target

1. **Floating notice inside the stage** (never shifts video height): render a persistently mounted overlay wrapper inside `<div class="relative flex min-h-0 flex-1 flex-col overflow-hidden">` at `z-30` (above `.stage-panel` at `z-20` so validation errors stay visible while the quiz is open, and visible over video when the quiz closes). Cache `renderedNotice` and `renderedNoticeTone` so text remains visible while fading out.

```css
/* target */
.stage-notice {
	opacity: 0;
	visibility: hidden;
	pointer-events: none;
	transform: translateY(-6px) scale(0.97);
	transition:
		opacity 150ms var(--ease-out),
		transform 150ms var(--ease-out),
		visibility 0ms linear 150ms;
}

.stage-notice[data-open="true"] {
	opacity: 1;
	visibility: visible;
	pointer-events: auto;
	transform: translateY(0) scale(1);
	transition:
		opacity 200ms var(--ease-out),
		transform 200ms var(--ease-out),
		visibility 0ms linear 0ms;

	@starting-style {
		opacity: 0;
		transform: translateY(-6px) scale(0.97);
	}
}
```

Reduced-motion rule inside `@media (prefers-reduced-motion: reduce)`:

```css
/* target */
.stage-notice {
	transform: none !important;
	transition:
		opacity 150ms ease,
		visibility 0ms linear 150ms !important;
}

.stage-notice[data-open="true"] {
	transform: none !important;
	transition:
		opacity 150ms ease,
		visibility 0ms linear 0ms !important;
}
```

2. **Invisible seek + deferred resume:** seek `videoEl.currentTime` immediately while `.stage-scrim` is still covering the frame, then call `void videoEl.play()` after `180ms` (`0ms` under `prefers-reduced-motion: reduce`), using a cancellable timer cleared by any user interaction (`openQuiz`, `togglePlay`, `onScrub`, `skip`, `refresher`, `onMount` teardown).

3. **Auto-dismiss for non-blocking success notices (optional safeguard):** keep dismiss `X` button always available; auto-clear `"compliant"` notices after `4500ms` (cancellable timer) so the floating pill does not cover the top of the video indefinitely, while keeping `"critical"` notices until dismissed or next quiz open.

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- Level-3 floating notification shadow from `DESIGN.md` / `src/lib/components/ToastHost.svelte:34`: `shadow-[0_10px_15px_-3px_rgba(15,23,42,0.10),0_4px_6px_-4px_rgba(15,23,42,0.05)]`.
- Interruptible overlay pattern in `src/routes/modules/[id]/+page.svelte:1073-1104` (`data-open` + `inert` + `visibility` transition delay).
- Semantic tones: `border-compliant-border bg-compliant-bg text-compliant`, `border-critical-border bg-critical-bg text-critical`, `border-info-border bg-info-bg text-info`.

## Steps

1. In `src/routes/modules/[id]/+page.svelte`, add cached notice state and timers alongside `notice` / `noticeTone` (`L36-L37`):
   ```ts
   let renderedNotice = $state("");
   let renderedNoticeTone = $state<"info" | "compliant" | "critical">("info");
   let noticeAutoTimer: ReturnType<typeof setTimeout> | null = null;
   let resumeTimer: ReturnType<typeof setTimeout> | null = null;
   ```
   Add helpers:
   ```ts
   function clearNoticeTimer() {
   	if (noticeAutoTimer) {
   		clearTimeout(noticeAutoTimer);
   		noticeAutoTimer = null;
   	}
   }

   function showNotice(
   	message: string,
   	tone: "info" | "compliant" | "critical",
   	autoDismissMs = 0,
   ) {
   	clearNoticeTimer();
   	noticeTone = tone;
   	notice = message;
   	renderedNoticeTone = tone;
   	renderedNotice = message;
   	if (autoDismissMs > 0) {
   		noticeAutoTimer = setTimeout(() => {
   			notice = "";
   			noticeAutoTimer = null;
   		}, autoDismissMs);
   	}
   }

   function clearNotice() {
   	clearNoticeTimer();
   	notice = "";
   }

   function cancelPendingResume() {
   	if (resumeTimer) {
   		clearTimeout(resumeTimer);
   		resumeTimer = null;
   	}
   }

   function resumeVideoAfterOverlay(targetTime?: number) {
   	cancelPendingResume();
   	if (!videoEl) return;
   	if (typeof targetTime === "number") {
   		videoEl.currentTime = targetTime;
   	}
   	const delayMs =
   		typeof window !== "undefined" &&
   		window.matchMedia("(prefers-reduced-motion: reduce)").matches
   			? 0
   			: 180;
   	if (delayMs === 0) {
   		void videoEl.play();
   		return;
   	}
   	resumeTimer = setTimeout(() => {
   		resumeTimer = null;
   		if (!quizOpen && !videoEnded && videoEl) {
   			void videoEl.play();
   		}
   	}, delayMs);
   }
   ```
2. Replace direct `notice = ...` assignments in `submitQuiz()`, `markVideoWatched()`, and `refresher()` with `showNotice(...)` / `clearNotice()`:
   - Validation error (`L332-L333`): `showNotice("Complete each highlighted question before submitting this checkpoint.", "critical")`
   - Submit start (`L338`): `clearNotice()`
   - Restart (`L354-L355`): `showNotice("Not passed. This segment will play again from the start. One try left.", "critical")`
   - Pass (`L373-L377`): `showNotice("Checkpoint passed. Continuing playback.", "compliant", 4500)`
   - Cross (`L373-L377`): `showNotice("Not passed. This checkpoint is marked with a cross. The video can continue.", "critical")`
   - Catch (`L388-L389`): `showNotice(err instanceof Error ? err.message : "Could not submit this checkpoint", "critical")`
   - `markVideoWatched()` (`L408-L413`): `showNotice(..., "compliant", 4500)` / `showNotice(..., "critical")`
   - `refresher()` (`L423`): `clearNotice()`
3. Replace direct `videoEl.currentTime = ...; void videoEl.play();` after `closeQuiz()` in `submitQuiz()` with `resumeVideoAfterOverlay(result.restart_at_seconds)` (restart path) and `resumeVideoAfterOverlay(videoEl && videoEl.currentTime >= checkpointAt - 0.05 ? nextTime : undefined)` (continue path).
4. Call `cancelPendingResume()` in `openQuiz()`, `togglePlay()`, `onScrub()`, `skip()`, `refresher()`, and call both `cancelPendingResume()` and `clearNoticeTimer()` in `onMount` cleanup (`L187-L190`).
5. Remove the in-flow `{#if notice} ... {/if}` block (`L539-L560`) above `<div class="relative flex min-h-0 flex-1 flex-col overflow-hidden">`.
6. Inside `<div class="relative flex min-h-0 flex-1 flex-col overflow-hidden">` (`L563`), add the floating notice container (right after the `{#if error} ... {:else}` branches or as the first child inside the stage div):
   ```svelte
   <div
   	class="pointer-events-none absolute inset-x-0 top-3 z-30 flex justify-center px-3 sm:px-4"
   >
   	<div
   		role="alert"
   		data-open={notice ? "true" : "false"}
   		inert={!notice}
   		class={`stage-notice flex w-full max-w-2xl items-center justify-between gap-2.5 rounded-lg border px-3.5 py-2 text-[13px] font-medium shadow-[0_10px_15px_-3px_rgba(15,23,42,0.10),0_4px_6px_-4px_rgba(15,23,42,0.05)] ${
   			renderedNoticeTone === "compliant"
   				? "border-compliant-border bg-compliant-bg text-compliant"
   				: renderedNoticeTone === "critical"
   					? "border-critical-border bg-critical-bg text-critical"
   					: "border-info-border bg-info-bg text-info"
   		}`}
   	>
   		<span class="min-w-0 flex-1">{renderedNotice}</span>
   		<button
   			type="button"
   			onclick={clearNotice}
   			aria-label="Dismiss message"
   			class="btn h-7 w-7 shrink-0 p-0 hover:bg-black/5"
   		>
   			<X class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
   		</button>
   	</div>
   </div>
   ```
7. Add the `.stage-notice` and reduced-motion CSS from Target into `<style>` in `src/routes/modules/[id]/+page.svelte`.

## Boundaries

- Do NOT modify any file other than `src/routes/modules/[id]/+page.svelte`.
- Do NOT alter `.stage-panel-card` transitions (owned by Plan `001`) or the Checkpoints drawer / header progress UI (owned by Plan `003`).
- Do NOT add new dependencies.
- If executed after Plan `001`, keep Plan `001`'s `180ms` submit feedback beat intact and call `resumeVideoAfterOverlay(...)` inside the post-beat close step. If lines have drifted unexpectedly, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run lint` — expect 0 Biome errors.
  - Run `npm run build` — expect clean build.
- **Feel check**:
  - Submit a passing checkpoint and a failing (restart) checkpoint at normal speed and at `10%` DevTools animation speed:
    - Confirm the video frame never shifts vertically when the green/red notice enters or dismisses (0px layout jump).
    - Confirm the video frame jump on restart happens while the scrim is still dark, and playback starts cleanly right as the scrim finishes clearing (~180ms).
    - Confirm rapid clicks on Play/Pause or Scrubber during the 180ms window do not fight the deferred resume timer.
    - Confirm validation errors (submitting without picking an answer) remain clearly visible above the quiz card without shifting the quiz card downward.
  - Toggle `prefers-reduced-motion: reduce`: confirm notice fades in/out without vertical movement and video resumes without delay.
- **Done when**: Zero vertical layout jump on notice show/dismiss, video never starts playing unseen behind an opaque scrim, and all mechanical checks pass.
