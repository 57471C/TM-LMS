# Animation Improvement Plans

Generated from the user-side motion audit of TM-LMS using Emil Kowalski's animation philosophy (`AUDIT.md`).

## Plan Index

| # | Plan | Severity | Status | Scope |
| --- | --- | --- | --- | --- |
| 001 | [Smooth first-checkpoint entrance, blur crossfade, and submit beat](001-quiz-overlay-entrance-and-submit-beat.md) | HIGH | DONE | `src/routes/modules/[id]/+page.svelte` |
| 002 | [Float player notice overlay and defer video resume until scrim clears](002-floating-player-notice-and-deferred-resume.md) | HIGH | DONE | `src/routes/modules/[id]/+page.svelte` |
| 003 | [Remove Checkpoints drawer and add compact top-bar step-dot progress counter](003-replace-checkpoints-drawer-with-step-dots.md) | MEDIUM | DONE | `src/routes/modules/[id]/+page.svelte` |
| 004 | [Consolidate motion curves and duration tokens in `src/app.css`](004-motion-tokens-and-curve-consolidation.md) | LOW | DONE | `src/app.css`, `src/routes/modules/[id]/+page.svelte` |
| 005 | [Replace blanket `0.01ms !important` reduced-motion rule with movement-only reduction](005-non-destructive-reduced-motion.md) | MEDIUM | DONE | `src/app.css`, `src/routes/modules/[id]/+page.svelte` |
| 006 | [Convert player header progress bar and scrubber fills from `width` to GPU `scaleX`](006-gpu-composited-progress-and-scrubber-bars.md) | HIGH | DONE | `src/routes/modules/[id]/+page.svelte` |
| 007 | [Add interruptible enter/exit transitions to `ToastHost`](007-interruptible-toast-transitions.md) | MEDIUM | DONE | `src/lib/toast.svelte.ts`, `src/lib/components/ToastHost.svelte` |
| 008 | [Replace `@keyframes` modal animation with interruptible enter/exit transitions](008-interruptible-modal-transitions.md) | MEDIUM | DONE | `src/lib/components/Modal.svelte` |
| 009 | [Align easing and tactile press feedback on tabs, quiz choices, and sign-off checkbox card](009-tactile-press-feedback-and-tab-easing.md) | MEDIUM | DONE | `src/routes/+page.svelte`, `src/routes/modules/[id]/+page.svelte`, `src/routes/modules/[id]/sign/+page.svelte` |
| 010 | [Add restrained completion entrance and checkmark reveal on Sign-Off](010-signoff-completion-celebration.md) | LOW | DONE | `src/routes/modules/[id]/sign/+page.svelte` |
| 011 | [Add capped non-blocking card stagger and tab view crossfade on dashboard](011-dashboard-card-stagger-and-tab-crossfade.md) | LOW | DONE | `src/routes/+page.svelte` |
| 012 | [Smooth StaffID sign-in to learner dashboard handoff](012-staff-signin-to-dashboard-handoff.md) | LOW | DONE | `src/routes/+page.svelte` |

## Recommended Execution Order & Dependencies

Remaining `TODO` plans execute cleanly in numerical order: **004 → 005 → 006 → 007 → 008 → 009 → 010 → 011 → 012**.

- **Foundation first (`004` → `005`):** `004` adds shared motion tokens in `src/app.css`; `005` removes the blanket `0.01ms !important` reduced-motion override so every subsequent component's `150ms ease` reduced-motion fade works without `!important` workarounds.
- **Player & shared overlay tracks (`006`, `007`, `008`):** `007` (`ToastHost`) and `008` (`Modal`) touch completely disjoint files and can run in parallel with each other or with `006` (player progress/scrubber bars).
- **Tactile & polish tracks (`009` → `010`, `011`, `012`):**
  - `009` touches `+page.svelte`, `modules/[id]/+page.svelte`, and `sign/+page.svelte` — run it before `010` (`sign/+page.svelte`) and before `011`/`012` (`+page.svelte`) so `<style>` blocks merge cleanly without conflicts.
  - Run `011` and `012` sequentially since both edit `src/routes/+page.svelte`.
