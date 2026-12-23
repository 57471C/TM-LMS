# Animation Improvement Plans

Generated from the user-side motion audit of TM-LMS (`cc44bff`) using Emil Kowalski's animation philosophy (`AUDIT.md`).

## Plan Index

| # | Plan | Severity | Status | Scope |
| --- | --- | --- | --- | --- |
| 001 | [Smooth first-checkpoint entrance, blur crossfade, and submit beat](001-quiz-overlay-entrance-and-submit-beat.md) | HIGH | DONE | `src/routes/modules/[id]/+page.svelte` |
| 002 | [Float player notice overlay and defer video resume until scrim clears](002-floating-player-notice-and-deferred-resume.md) | HIGH | DONE | `src/routes/modules/[id]/+page.svelte` |
| 003 | [Remove Checkpoints drawer and add compact top-bar step-dot progress counter](003-replace-checkpoints-drawer-with-step-dots.md) | MEDIUM | DONE | `src/routes/modules/[id]/+page.svelte` |

## Recommended Execution Order & Dependencies

Execute in numerical order: **001 → 002 → 003**.

- All three plans edit `src/routes/modules/[id]/+page.svelte`, so run them sequentially (not in parallel) to avoid merge conflicts.
- **002 builds on 001's `submitQuiz()` flow:** `001` introduces the `180ms` pass/fail confirmation beat before `closeQuiz()`, and `002` plugs `resumeVideoAfterOverlay(...)` + `showNotice(...)` into that post-beat handoff so the quiz fades, notice floats without layout jump, and video resumes right as the scrim clears.
- **003 is independent** of `001` and `002` (header + drawer removal only) and is cleanest applied last once `submitQuiz()` is settled.
