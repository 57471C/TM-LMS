# 007 — Add interruptible enter/exit transitions to `ToastHost`

- **Status**: TODO
- **Commit**: 33bd813
- **Severity**: MEDIUM
- **Category**: Interruptibility & Physicality
- **Estimated scope**: 2 files (`src/lib/toast.svelte.ts`, `src/lib/components/ToastHost.svelte`), ~65 lines changed

## Problem

`ToastHost.svelte:29-36` mounts and removes toast cards directly inside `{#each toast.items as item (item.id)}` with zero enter or exit transition. Toasts teleport in and vanish abruptly, and rapid push/dismiss causes the stack to snap.

Current code excerpts:

```ts
/* src/lib/toast.svelte.ts:3-8, 28-35 — current */
export type ToastItem = {
	id: number;
	title: string;
	subtitle?: string;
	tone: ToastTone;
};
...
	dismiss(id: number) {
		const timer = this.timers.get(id);
		if (timer) {
			clearTimeout(timer);
			this.timers.delete(id);
		}
		this.items = this.items.filter((item) => item.id !== id);
	}
```

```svelte
<!-- src/lib/components/ToastHost.svelte:29-35 — current -->
	{#each toast.items as item (item.id)}
		<div
			role="status"
			onmouseenter={() => toast.pause(item.id)}
			onmouseleave={() => toast.resume(item.id)}
			class="pointer-events-auto flex items-start gap-3 rounded-lg border border-border-subtle bg-surface p-3.5 shadow-[0_10px_15px_-3px_rgba(15,23,42,0.10),0_4px_6px_-4px_rgba(15,23,42,0.05)]"
		>
```

## Target

Use CSS transitions + `@starting-style` (no `@keyframes`, so interruptions retarget cleanly from current state):

- **Store (`src/lib/toast.svelte.ts`)**: add `closing?: boolean` to `ToastItem`. Calling `dismiss(id)` cancels the auto-dismiss timer, marks the item `closing: true` (idempotent if already closing), and removes it after `200ms` (`160ms` under reduced motion). Guard `pause`/`resume` so closing toasts cannot be rescheduled.
- **Toast card (`src/lib/components/ToastHost.svelte`)**:
  - Enter: `@starting-style { opacity: 0; transform: translateY(10px) scale(0.96); }` → `opacity: 1; transform: translateY(0) scale(1);` over `320ms var(--ease-out)` (crisp, responsive, under 400ms Sonner budget in `AUDIT.md` §2).
  - Exit (`[data-closing="true"]`): `opacity: 0; transform: translateY(4px) scale(0.97); pointer-events: none;` over `180ms var(--ease-out)`.
  - Reduced motion (`@media (prefers-reduced-motion: reduce)`): remove `transform`, keep `opacity 150ms ease` on enter (`@starting-style { opacity: 0; }`) and exit.

```css
/* target in src/lib/components/ToastHost.svelte <style> */
.toast-card {
	opacity: 1;
	transform: translateY(0) scale(1);
	transition:
		opacity 320ms var(--ease-out),
		transform 320ms var(--ease-out);
}

.toast-card[data-closing="true"] {
	opacity: 0;
	transform: translateY(4px) scale(0.97);
	pointer-events: none;
	transition:
		opacity 180ms var(--ease-out),
		transform 180ms var(--ease-out);
}

@starting-style {
	.toast-card {
		opacity: 0;
		transform: translateY(10px) scale(0.96);
	}
}

@media (prefers-reduced-motion: reduce) {
	.toast-card,
	.toast-card[data-closing="true"] {
		transform: none;
		transition: opacity 150ms ease;
	}

	@starting-style {
		.toast-card {
			opacity: 0;
			transform: none;
		}
	}
}
```

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- Exemplar `@starting-style` + `data-*` CSS transition pattern: `src/routes/modules/[id]/+page.svelte` (`.stage-notice` and `.stage-panel-card`).
- Never use `@keyframes` on stacking/rapidly-triggered toasts (`AUDIT.md` §4).

## Steps

1. In `src/lib/toast.svelte.ts`:
   - Add `closing?: boolean;` to `ToastItem` (`L3-L8`).
   - Add `private exitTimers = new Map<number, ReturnType<typeof setTimeout>>();` alongside `timers`.
   - Update `dismiss(id: number)`:
     ```ts
     dismiss(id: number) {
     	const timer = this.timers.get(id);
     	if (timer) {
     		clearTimeout(timer);
     		this.timers.delete(id);
     	}
     	const target = this.items.find((item) => item.id === id);
     	if (!target || target.closing) return;
     	this.items = this.items.map((item) =>
     		item.id === id ? { ...item, closing: true } : item,
     	);
     	const exitMs =
     		typeof window !== "undefined" &&
     		window.matchMedia("(prefers-reduced-motion: reduce)").matches
     			? 160
     			: 200;
     	const exitTimer = setTimeout(() => {
     		this.exitTimers.delete(id);
     		this.items = this.items.filter((item) => item.id !== id);
     	}, exitMs);
     	this.exitTimers.set(id, exitTimer);
     }
     ```
   - Update `resume(id: number)` to ignore items where `item.closing === true`.
2. In `src/lib/components/ToastHost.svelte:30-35`:
   - Add `data-closing={item.closing ? "true" : "false"}` and class `toast-card` to the `<div role="status">` toast container.
   - Add `<style>` block with the exact Target CSS above.

## Boundaries

- Do NOT modify any caller of `toast.push(...)`.
- Do NOT change toast visual styling, positioning (`bottom-10 right-5`), or `visibilitychange` pause/resume behavior.
- Do NOT add new dependencies.
- If `src/lib/toast.svelte.ts` or `src/lib/components/ToastHost.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run lint` — expect 0 Biome errors (`src/lib/toast.svelte.ts` is checked by Biome).
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Trigger 2–3 toasts in quick succession (e.g. saving settings in Admin or invoking `toast.push` via dev console) at normal speed and `10%` DevTools animation speed:
    - Confirm each toast glides up cleanly from `translateY(10px) scale(0.96)` without restarting siblings.
    - Click the `X` dismiss button on a toast mid-entrance: confirm it smoothly reverses out (`opacity: 0; translateY(4px) scale(0.97)`) and does not snap.
    - Hover a toast before auto-dismiss and move pointer away: confirm pause/resume still works and never resurrects a closing toast.
  - Toggle `prefers-reduced-motion: reduce`: confirm pure `150ms ease` opacity fade in/out with zero vertical movement.
- **Done when**: Toasts enter and exit smoothly via interruptible CSS transitions, rapid dismissal never snaps or throws, and all mechanical checks pass.
