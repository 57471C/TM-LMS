# 008 — Replace `@keyframes` modal animation with interruptible enter/exit transitions

- **Status**: TODO
- **Commit**: 33bd813
- **Severity**: MEDIUM
- **Category**: Interruptibility & Accessibility
- **Estimated scope**: 1 file (`src/lib/components/Modal.svelte`), ~95 lines changed

## Problem

`src/lib/components/Modal.svelte` currently uses `{#if open}` with an entry-only `@keyframes tm-modal-in`:

```svelte
<!-- src/lib/components/Modal.svelte:47-67 — current -->
{#if open}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-2.5 sm:p-4 backdrop-blur-[2px]"
		role="dialog"
		aria-modal="true"
		aria-labelledby="tm-modal-title"
	>
		...
		<div
			bind:this={panelEl}
			tabindex="-1"
			class={`relative z-10 flex w-full ${maxWidth} max-h-[94vh] flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-[0_25px_50px_-12px_rgba(2,22,61,0.25)] outline-none`}
			style="animation: tm-modal-in 200ms var(--ease-out) forwards; transform-origin: center;"
		>
```

```css
/* src/lib/components/Modal.svelte:98-108 — current */
<style>
	@keyframes tm-modal-in {
		from {
			opacity: 0;
			transform: scale(0.95);
		}
		to {
			opacity: 1;
			transform: scale(1);
		}
	}
</style>
```

Four issues:
1. Backdrop (`bg-black/60 backdrop-blur-[2px]`) snaps on instantaneously with no opacity transition.
2. Closing (`open = false`) unmounts DOM immediately with zero exit transition.
3. `@keyframes` restarts from zero on rapid re-open instead of retargeting mid-motion.
4. No component-level `@media (prefers-reduced-motion: reduce)` opacity fallback (previously relied on global `0.01ms !important`, which nukes the fade completely).

*(Note: `transform-origin: center` on centered modals is correct and exempt per `AUDIT.md` §3 — keep it.)*

## Target

Keep the modal mounted during its `150ms` exit transition via a cancellable unmount timer (`mounted` + `visible` state driven by `$effect` on `open`) while using CSS transitions + `@starting-style` on both backdrop and panel:

- **Open (`open === true`)**: cancel any pending unmount timer, set `mounted = true`, `visible = true` (`data-open="true"`). Backdrop fades `0 → 1` (`180ms var(--ease-out)`), panel scales `0.95 → 1` + fades `0 → 1` (`200ms var(--ease-out)`), with `@starting-style` providing the first-mount start state.
- **Close (`open === false`)**: set `visible = false` (`data-open="false"`, `inert`), backdrop and panel transition out over `150ms var(--ease-out)`, then unmount `mounted = false` after `160ms`. If `open` flips back `true` within `160ms`, cancel unmount and retarget smoothly from current mid-exit state.
- **Reduced motion**: drop `transform` on panel, keep `opacity 150ms ease` on both backdrop and panel (with `@starting-style { opacity: 0; }`).

```css
/* target in src/lib/components/Modal.svelte <style> */
.modal-backdrop {
	opacity: 0;
	transition: opacity 150ms var(--ease-out);
}

.modal-backdrop[data-open="true"] {
	opacity: 1;
	transition: opacity 180ms var(--ease-out);
}

.modal-panel {
	opacity: 0;
	transform: scale(0.95);
	transform-origin: center;
	transition:
		opacity 150ms var(--ease-out),
		transform 150ms var(--ease-out);
}

.modal-backdrop[data-open="true"] .modal-panel {
	opacity: 1;
	transform: scale(1);
	transition:
		opacity 200ms var(--ease-out),
		transform 200ms var(--ease-out);
}

@starting-style {
	.modal-backdrop[data-open="true"] {
		opacity: 0;
	}

	.modal-backdrop[data-open="true"] .modal-panel {
		opacity: 0;
		transform: scale(0.95);
	}
}

@media (prefers-reduced-motion: reduce) {
	.modal-backdrop,
	.modal-backdrop[data-open="true"] {
		transition: opacity 150ms ease;
	}

	.modal-panel,
	.modal-backdrop[data-open="true"] .modal-panel {
		transform: none;
		transition: opacity 150ms ease;
	}

	@starting-style {
		.modal-backdrop[data-open="true"],
		.modal-backdrop[data-open="true"] .modal-panel {
			opacity: 0;
			transform: none;
		}
	}
}
```

## Repo conventions to follow

- `DESIGN.md` specifies modals enter `scale(0.95)` + `opacity: 0` over `200ms` and exit over `150ms` with `transform-origin: center` and `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`.
- Exemplar interruptible overlay pattern: `src/routes/modules/[id]/+page.svelte` (`.stage-scrim` + `.stage-panel-card` with `data-open`, `inert`, and `@starting-style`).

## Steps

1. In `src/lib/components/Modal.svelte`, add mounted/unmount timer state below `panelEl` (`L25`):
   ```ts
   let mounted = $state(false);
   let unmountTimer: ReturnType<typeof setTimeout> | null = null;

   $effect(() => {
   	if (open) {
   		if (unmountTimer) {
   			clearTimeout(unmountTimer);
   			unmountTimer = null;
   		}
   		mounted = true;
   		return;
   	}
   	if (!mounted) return;
   	unmountTimer = setTimeout(() => {
   		unmountTimer = null;
   		mounted = false;
   	}, 160);
   	return () => {
   		if (unmountTimer) {
   			clearTimeout(unmountTimer);
   			unmountTimer = null;
   		}
   	};
   });
   ```
2. Change `{#if open}` (`L47`) to `{#if mounted}`.
3. On the outer backdrop `<div role="dialog" ...>` (`L48-L53`), add `data-open={open ? "true" : "false"}`, `inert={!open}`, and class `modal-backdrop` (keep existing positioning, `bg-black/60`, and `backdrop-blur-[2px]`).
4. On the modal panel `<div bind:this={panelEl} ...>` (`L62-L67`), remove the inline `style="animation: tm-modal-in 200ms var(--ease-out) forwards; transform-origin: center;"` and add class `modal-panel`.
5. Replace `<style>` (`L98-L109`) with the exact Target CSS above (deleting `@keyframes tm-modal-in`).

## Boundaries

- Do NOT modify any caller of `Modal.svelte`.
- Do NOT alter `Escape` key closing, focus restoration (`$effect` on `open && panelEl`), or modal header/footer styling.
- Do NOT add new dependencies.
- If `src/lib/components/Modal.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - Open any modal (e.g. Admin Module Editor or Confirm dialog) at normal speed and `10%` DevTools animation speed:
    - Confirm backdrop fades smoothly (`180ms`) instead of flashing on while panel scales from `0.95 → 1` (`200ms`).
    - Press `Esc` or click Close: confirm panel scales back to `0.95` and fades out (`150ms`) along with the backdrop before unmounting.
    - Re-open immediately during close: confirm transition smoothly reverses from current scale/opacity without snapping back to `0.95`.
  - Toggle `prefers-reduced-motion: reduce`: confirm pure `150ms ease` opacity fade in/out with zero scale movement.
- **Done when**: `@keyframes tm-modal-in` is gone, backdrop and panel transition cleanly on both enter and exit, rapid toggle retargets smoothly, and mechanical checks pass.
