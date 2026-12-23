# 012 — Smooth StaffID sign-in to learner dashboard handoff

- **Status**: DONE
- **Commit**: 33bd813
- **Severity**: LOW
- **Category**: Missed opportunities
- **Estimated scope**: 1 file (`src/routes/+page.svelte`), ~40 lines changed

## Problem

When a learner enters their StaffID and submits the sign-in form (`src/routes/+page.svelte:319-345`), setting `staff = session` flips `{#if staff}` (`L348`) instantaneously from the centered sign-in card (`L691-L761`) into the full dashboard shell with zero entrance continuity.

Current code excerpts:

```ts
/* src/routes/+page.svelte:328-337 — current */
const session: StaffSession = {
	staff_id: result.staff_id,
	name: result.name,
	work_area: result.work_area,
};
staff = session;
activeTab = "action";
pageIndex = 0;
saveStaff(session);
await loadModules(session.staff_id);
```

```svelte
<!-- src/routes/+page.svelte:348-351 — current -->
{#if staff}
	<div class="space-y-5">
		<!-- Compact Worker Welcome & Summary Strip -->
		<section class="card-surface border-t-[3px] border-t-navy p-5 sm:p-6 shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
```

## Target

Animate the dashboard entrance ONLY after an active StaffID sign-in (`justSignedIn = true`, not on hard reloads when a session is already in `localStorage` so returning learners never wait through decorative motion):

- **Dashboard shell entry (`.dashboard-handoff`)**: `@starting-style { opacity: 0; transform: translateY(8px) scale(0.99); }` → `opacity: 1; transform: translateY(0) scale(1);` over `220ms var(--ease-out)`.
- **Sign-out reset**: reset `justSignedIn = false` inside the `tm-lms-staff-change` listener (`L299-L310`) so switching StaffID plays cleanly on the next sign-in.
- **Reduced motion**: drop `transform`, keep `opacity 150ms ease` (`@starting-style { opacity: 0; }`).

```css
/* target in src/routes/+page.svelte <style> */
.dashboard-handoff {
	opacity: 1;
	transform: translateY(0) scale(1);
	transition:
		opacity 220ms var(--ease-out),
		transform 220ms var(--ease-out);
}

@starting-style {
	.dashboard-handoff {
		opacity: 0;
		transform: translateY(8px) scale(0.99);
	}
}

@media (prefers-reduced-motion: reduce) {
	.dashboard-handoff {
		transform: none;
		transition: opacity 150ms ease;
	}

	@starting-style {
		.dashboard-handoff {
			opacity: 0;
			transform: none;
		}
	}
}
```

## Repo conventions to follow

- Global easing token in `src/app.css:67`: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1);`.
- One entrance per container, non-blocking, under `250ms` (`AUDIT.md` §2 & §7).

## Steps

1. In `src/routes/+page.svelte`, add `let justSignedIn = $state(false);` near `let staff = $state<StaffSession | null>(null);` (`L62`).
2. In `onMount`'s `onStaffChange` handler (`L299-L310`), set `justSignedIn = false;` when clearing state.
3. In `submit()` (`L333`), set `justSignedIn = true;` right before `staff = session;`.
4. On the dashboard wrapper `<div class="space-y-5">` (`L349`), apply the handoff class conditionally:
   ```svelte
   <div class={`space-y-5 ${justSignedIn ? "dashboard-handoff" : ""}`}>
   ```
5. Add the exact Target CSS into `<style>` in `src/routes/+page.svelte` (merging cleanly with `.status-tab` / `.tab-panel` rules if Plans `009`/`011` are already applied).

## Boundaries

- Do NOT modify `src/routes/+layout.svelte` sticky header rendering.
- Do NOT delay `loadModules(session.staff_id)` — data fetch still starts immediately in parallel with the 220ms entrance.
- Do NOT add new dependencies.
- If `src/routes/+page.svelte` has drifted from commit `33bd813`, STOP and report.

## Verification

- **Mechanical**:
  - Run `npm run check` — expect 0 errors.
  - Run `npm run build` — expect clean production build.
- **Feel check**:
  - From the signed-out `/` screen, enter a valid StaffID (e.g. `1001`) and submit at normal speed and `10%` DevTools animation speed:
    - Confirm the dashboard settles cleanly up (`translateY(8px) scale(0.99) → 0/1`) over `220ms` while skeleton cards load seamlessly inside it.
  - Hard-refresh `/` while already signed in: confirm the dashboard appears immediately with zero unnecessary handoff animation.
  - Toggle `prefers-reduced-motion: reduce` and sign in: confirm pure `150ms ease` opacity fade with zero translate or scale.
- **Done when**: Active StaffID sign-in transitions smoothly into the dashboard, hard reload stays instant, and mechanical checks pass.
