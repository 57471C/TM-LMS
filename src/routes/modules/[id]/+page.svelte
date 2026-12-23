<script lang="ts">
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import {
		ArrowLeft,
		ArrowRight,
		Check,
		CheckCircle2,
		Info,
		Loader2,
		Maximize2,
		Minimize2,
		Pause,
		Play,
		RotateCcw,
		RotateCw,
		X,
	} from "lucide-svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import {
		formatTime,
		learnerModuleTitle,
		type AnswerResponse,
		type PlaySegment,
		type PlayState,
	} from "$lib/player";
	import { loadStaff, type StaffSession } from "$lib/staff";

	const moduleId = $derived(page.params.id ?? "");

	let staff = $state<StaffSession | null>(null);
	let play = $state<PlayState | null>(null);
	let error = $state("");
	let notice = $state("");
	let renderedNotice = $state("");
	let renderedNoticeTone = $state<"info" | "compliant" | "critical">("info");
	let submitFeedback = $state<"pass" | "fail-restart" | "fail-cross" | null>(null);
	let submitBeatTimer: ReturnType<typeof setTimeout> | null = null;
	let noticeAutoTimer: ReturnType<typeof setTimeout> | null = null;
	let resumeTimer: ReturnType<typeof setTimeout> | null = null;
	let pending = $state(false);
	let quizOpen = $state(false);
	let stageEl = $state<HTMLDivElement | null>(null);
	let isFullscreen = $state(false);
	let fullscreenSupported = $state(false);
	let videoEnded = $state(false);
	let renderedQuizSegment = $state<PlaySegment | null>(null);
	let quizScrollEl = $state<HTMLDivElement | null>(null);
	let paused = $state(true);
	let picks = $state<Record<string, number[]>>({});
	let questionErrors = $state<Record<string, string>>({});
	let current = $state(0);
	let maxWatched = $state(0);
	let duration = $state(0);
	let videoEl = $state<HTMLVideoElement | null>(null);
	let lastPlaybackTime = 0;
	let lastSave = 0;
	let started = false;

	const active = $derived(
		play?.segments.find((segment) => segment.position === play?.unlocked_segment) ?? null,
	);
	const gatesDone = $derived(
		!!play &&
			(play.segments.length > 0
				? play.unlocked_segment >= play.segments.length
				: play.unlocked_segment >= 1),
	);
	const cycleCompleted = $derived(play?.cycle_completed === true);
	const canSignOff = $derived(gatesDone && !cycleCompleted);
	const quizShowing = $derived(quizOpen && !!renderedQuizSegment);
	const completeShowing = $derived(gatesDone && videoEnded && !quizOpen);
	const overlayActive = $derived(quizShowing || completeShowing);
	const totalCheckpoints = $derived(play?.segments.length ?? 0);
	const completedCheckpoints = $derived(
		play ? Math.min(play.unlocked_segment, play.segments.length) : 0,
	);
	const progressPct = $derived(
		totalCheckpoints > 0
			? Math.round((completedCheckpoints / totalCheckpoints) * 100)
			: gatesDone
				? 100
				: duration > 0
					? Math.min(99, Math.round((maxWatched / duration) * 100))
					: 0,
	);

	type StepDotState = "passed" | "failed" | "current" | "upcoming";
	type StepDot = { key: string; label: string; state: StepDotState };

	const stepDots = $derived.by((): StepDot[] => {
		const currentPlay = play;
		if (!currentPlay || currentPlay.segments.length > 8) return [];
		if (currentPlay.segments.length === 0) {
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
		const dots: StepDot[] = currentPlay.segments.map((segment) => {
			const result = currentPlay.segment_results[String(segment.position)];
			const state: StepDotState =
				result === "tick"
					? "passed"
					: result === "cross"
						? "failed"
						: !gatesDone && currentPlay.unlocked_segment === segment.position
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

	function prefersReducedMotion(): boolean {
		return (
			typeof window !== "undefined" &&
			window.matchMedia("(prefers-reduced-motion: reduce)").matches
		);
	}

	function clearSubmitBeat() {
		if (submitBeatTimer) {
			clearTimeout(submitBeatTimer);
			submitBeatTimer = null;
		}
	}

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
		const delayMs = prefersReducedMotion() ? 0 : 180;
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

	function allowedTime(): number {
		if (!play) return 0;
		if (play.can_seek) {
			return Number.isFinite(duration) && duration > 0 ? duration : Number.POSITIVE_INFINITY;
		}
		const gateLimit = active
			? active.gate_seconds
			: Number.isFinite(duration) && duration > 0
				? duration
				: Number.POSITIVE_INFINITY;
		return Math.min(maxWatched, gateLimit);
	}

	async function toggleFullscreen() {
		if (!stageEl || typeof document === "undefined") return;
		try {
			if (document.fullscreenElement === stageEl) {
				await document.exitFullscreen();
			} else {
				await stageEl.requestFullscreen();
			}
		} catch {}
	}

	function dismissCompleteOverlay() {
		videoEnded = false;
	}

	function closeQuiz() {
		clearSubmitBeat();
		quizOpen = false;
	}

	function openQuiz() {
		if (!active || quizOpen) return;
		clearSubmitBeat();
		cancelPendingResume();
		clearNotice();
		submitFeedback = null;
		videoEnded = false;
		renderedQuizSegment = active;
		quizOpen = true;
		picks = {};
		questionErrors = {};
		quizScrollEl?.scrollTo({ top: 0 });
		videoEl?.pause();
	}

	function selectSingle(questionId: string, index: number) {
		picks[questionId] = [index];
		if (questionErrors[questionId]) {
			const next = { ...questionErrors };
			delete next[questionId];
			questionErrors = next;
		}
	}

	function toggleMulti(questionId: string, index: number) {
		const currentPicks = picks[questionId] ?? [];
		picks[questionId] = currentPicks.includes(index)
			? currentPicks.filter((value) => value !== index)
			: [...currentPicks, index].sort((a, b) => a - b);
		if (questionErrors[questionId]) {
			const next = { ...questionErrors };
			delete next[questionId];
			questionErrors = next;
		}
	}

	async function boot() {
		staff = loadStaff();
		if (!staff) {
			window.location.href = "/";
			return;
		}
		if (started || !moduleId) return;
		started = true;
		pending = true;
		error = "";
		try {
			play = await api<PlayState>(`/api/modules/${moduleId}/start`, {
				method: "POST",
				body: JSON.stringify({ staff_id: staff.staff_id, refresher: false }),
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not open the module";
		} finally {
			pending = false;
		}
	}

	onMount(() => {
		fullscreenSupported =
			typeof document !== "undefined" && Boolean(document.fullscreenEnabled);
		const onFullscreenChange = () => {
			isFullscreen = document.fullscreenElement === stageEl;
		};
		document.addEventListener("fullscreenchange", onFullscreenChange);
		void boot();
		return () => {
			document.removeEventListener("fullscreenchange", onFullscreenChange);
			clearSubmitBeat();
			clearNoticeTimer();
			cancelPendingResume();
		};
	});

	function onLoaded() {
		if (!videoEl || !play) return;
		videoEnded = false;
		duration = videoEl.duration || 0;
		const gateLimit = active
			? active.gate_seconds
			: duration > 0
				? duration
				: Number.POSITIVE_INFINITY;
		const startAt = play.can_seek
			? Math.min(play.position_seconds, duration || play.position_seconds)
			: Math.min(play.position_seconds, gateLimit);
		maxWatched = startAt;
		lastPlaybackTime = startAt;
		current = startAt;
		if (startAt > 0.2) videoEl.currentTime = startAt;
		if (!play.can_seek && active && startAt >= active.gate_seconds - 0.05) {
			openQuiz();
		}
	}

	function clampPlayback() {
		if (!videoEl || !play || play.can_seek) return;
		if (videoEl.playbackRate !== 1) videoEl.playbackRate = 1;
		const allowed = allowedTime();
		if (videoEl.currentTime > allowed + 0.15) {
			videoEl.currentTime = allowed;
			current = allowed;
			lastPlaybackTime = allowed;
			if (active && allowed >= active.gate_seconds - 0.05) {
				videoEl.pause();
				openQuiz();
			}
		}
	}

	function onTime() {
		if (!videoEl || !play) return;
		if (!play.can_seek) {
			if (videoEl.playbackRate !== 1) videoEl.playbackRate = 1;
			const gateLimit = active
				? active.gate_seconds
				: Number.isFinite(duration) && duration > 0
					? duration
					: Number.POSITIVE_INFINITY;
			if (
				!videoEl.paused &&
				videoEl.currentTime > maxWatched &&
				videoEl.currentTime - lastPlaybackTime <= 1.5
			) {
				maxWatched = Math.min(videoEl.currentTime, gateLimit);
			} else if (videoEl.currentTime > maxWatched + 0.35) {
				const clamped = Math.min(maxWatched, gateLimit);
				videoEl.currentTime = clamped;
				current = clamped;
				lastPlaybackTime = clamped;
				return;
			}
			if (active && !quizOpen && videoEl.currentTime >= active.gate_seconds - 0.05) {
				maxWatched = Math.max(maxWatched, active.gate_seconds);
				videoEl.currentTime = Math.min(videoEl.currentTime, active.gate_seconds);
				current = videoEl.currentTime;
				lastPlaybackTime = videoEl.currentTime;
				videoEl.pause();
				openQuiz();
				return;
			}
		}
		current = videoEl.currentTime;
		lastPlaybackTime = videoEl.currentTime;
		const now = Date.now();
		if (now - lastSave > 5000 && staff) {
			lastSave = now;
			void api("/api/progress", {
				method: "POST",
				body: JSON.stringify({
					staff_id: staff.staff_id,
					module_id: play.module_id,
					position_seconds: play.can_seek
						? videoEl.currentTime
						: Math.min(videoEl.currentTime, allowedTime()),
				}),
			}).catch(() => {});
		}
	}

	function onScrub(event: Event) {
		if (!videoEl || !play || quizOpen) return;
		cancelPendingResume();
		const input = event.currentTarget as HTMLInputElement;
		const value = Number(input.value);
		const next = play.can_seek ? value : Math.min(value, allowedTime());
		if (!play.can_seek && value > next) input.value = String(next);
		videoEl.currentTime = next;
		current = next;
		lastPlaybackTime = next;
	}

	function togglePlay() {
		if (!videoEl || quizOpen) return;
		cancelPendingResume();
		if (videoEnded) {
			videoEnded = false;
			if (duration > 0 && videoEl.currentTime >= duration - 0.25) {
				videoEl.currentTime = 0;
			}
		}
		if (videoEl.paused) void videoEl.play();
		else videoEl.pause();
	}

	function skip(delta: number) {
		if (!videoEl || !play || quizOpen) return;
		cancelPendingResume();
		const target = Math.max(0, videoEl.currentTime + delta);
		const next = play.can_seek ? target : Math.min(target, allowedTime());
		videoEl.currentTime = next;
		current = next;
		lastPlaybackTime = next;
		if (!play.can_seek && active && next >= active.gate_seconds - 0.05) openQuiz();
	}

	async function submitQuiz() {
		if (!play || !active || !staff || !quizOpen) return;
		const nextErrors: Record<string, string> = {};
		for (const question of active.questions) {
			const expected = Math.max(1, question.select_count ?? 1);
			const chosen = picks[question.id] ?? [];
			if (expected === 1 && chosen.length !== 1) {
				nextErrors[question.id] = "Select an answer.";
			} else if (expected > 1 && chosen.length !== expected) {
				if (chosen.length === 0) {
					nextErrors[question.id] = `Select ${expected} answers.`;
				} else if (chosen.length < expected) {
					nextErrors[question.id] = `Select ${expected - chosen.length} more (${expected} required).`;
				} else {
					nextErrors[question.id] = `Too many selected — pick exactly ${expected}.`;
				}
			}
		}
		if (Object.keys(nextErrors).length > 0) {
			questionErrors = nextErrors;
			showNotice(
				"Complete each highlighted question before submitting this checkpoint.",
				"critical",
			);
			return;
		}
		questionErrors = {};
		pending = true;
		clearNotice();
		try {
			const result = await api<AnswerResponse>(`/api/modules/${play.module_id}/answer`, {
				method: "POST",
				body: JSON.stringify({
					staff_id: staff.staff_id,
					segment_id: active.id,
					answers: active.questions.map((question) => ({
						question_id: question.id,
						choice_indices: picks[question.id] ?? [],
					})),
				}),
			});
			const checkpointAt = active.gate_seconds;
			const segmentPosition = active.position;
			const beatMs = prefersReducedMotion() ? 0 : 180;
			if (result.action === "restart") {
				play.unlocked_segment = result.unlocked_segment;
				maxWatched = result.restart_at_seconds;
				lastPlaybackTime = result.restart_at_seconds;
				current = result.restart_at_seconds;
				submitFeedback = "fail-restart";
				const finishRestart = () => {
					submitBeatTimer = null;
					pending = false;
					if (!quizOpen) return;
					showNotice(
						"Not passed. This segment will play again from the start. One try left.",
						"critical",
					);
					closeQuiz();
					resumeVideoAfterOverlay(result.restart_at_seconds);
				};
				if (beatMs === 0) finishRestart();
				else submitBeatTimer = setTimeout(finishRestart, beatMs);
				return;
			}
			play.segment_results = {
				...play.segment_results,
				[String(segmentPosition)]: result.segment_result ?? "cross",
			};
			play.unlocked_segment = result.unlocked_segment;
			const passed = result.segment_result === "tick";
			submitFeedback = passed ? "pass" : "fail-cross";
			const finishContinue = () => {
				submitBeatTimer = null;
				pending = false;
				if (!quizOpen) return;
				showNotice(
					passed
						? "Checkpoint passed. Continuing playback."
						: "Not passed. This checkpoint is marked with a cross. The video can continue.",
					passed ? "compliant" : "critical",
					passed ? 4500 : 0,
				);
				closeQuiz();
				if (videoEl) {
					const nextTime = Math.min(videoEl.duration || checkpointAt, checkpointAt + 0.05);
					maxWatched = Math.max(maxWatched, nextTime);
					lastPlaybackTime = nextTime;
					current = nextTime;
					resumeVideoAfterOverlay(
						videoEl.currentTime >= checkpointAt - 0.05 ? nextTime : undefined,
					);
				}
			};
			if (beatMs === 0) finishContinue();
			else submitBeatTimer = setTimeout(finishContinue, beatMs);
		} catch (err) {
			pending = false;
			submitFeedback = null;
			showNotice(
				err instanceof Error ? err.message : "Could not submit this checkpoint",
				"critical",
			);
		}
	}

	async function markVideoWatched(forceAdmin = false) {
		if (!play || !staff || play.segments.length > 0 || gatesDone || pending) return;
		if (!forceAdmin && !play.can_seek && duration > 0 && maxWatched < duration - 2) {
			return;
		}
		pending = true;
		try {
			await api(`/api/modules/${play.module_id}/watched`, {
				method: "POST",
				body: JSON.stringify({ staff_id: staff.staff_id }),
			});
			play.unlocked_segment = 1;
			videoEnded = true;
			showNotice(
				"Video complete. Continue below to sign and finish this module.",
				"compliant",
				4500,
			);
		} catch (err) {
			showNotice(
				err instanceof Error ? err.message : "Could not record video completion",
				"critical",
			);
		} finally {
			pending = false;
		}
	}

	async function refresher() {
		if (!staff || !moduleId) return;
		clearSubmitBeat();
		cancelPendingResume();
		clearNotice();
		submitFeedback = null;
		pending = true;
		error = "";
		videoEnded = false;
		closeQuiz();
		try {
			play = await api<PlayState>(`/api/modules/${moduleId}/start`, {
				method: "POST",
				body: JSON.stringify({ staff_id: staff.staff_id, refresher: true }),
			});
			maxWatched = 0;
			lastPlaybackTime = 0;
			current = 0;
			if (videoEl) {
				videoEl.currentTime = 0;
				void videoEl.play();
			}
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not start the refresher";
		} finally {
			pending = false;
		}
	}
</script>

<div
	bind:this={stageEl}
	class="flex h-dvh flex-col overflow-hidden bg-canvas text-ink"
>
	<!-- Slim White Top Bar -->
	<header class="shrink-0 border-b border-border-subtle bg-surface">
		<div class="flex min-h-[48px] flex-wrap items-center justify-between gap-x-2.5 gap-y-1.5 px-3 py-1.5 sm:px-4">
			<a href="/" class="btn btn-secondary h-[38px] shrink-0 px-3 text-[13px]">
				<ArrowLeft class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
				<span>Modules</span>
			</a>

			{#if play}
				<div class="min-w-0 flex-1 text-center">
					<p
						dir="auto"
						class="font-display text-[14px] font-semibold leading-[1.25] text-ink [overflow-wrap:anywhere]"
					>
						{learnerModuleTitle(play.title)}
					</p>
					<p class="font-mono text-[11px] leading-[1.2] text-ink-muted [overflow-wrap:anywhere]">
						{play.doc_id}
					</p>
				</div>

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
													? "scale-110 border-navy bg-navy-tint"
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
			{/if}
		</div>
		<div class="h-[3px] w-full overflow-hidden bg-border-subtle">
			<div
				data-continuous={totalCheckpoints === 0 ? "true" : "false"}
				class={`header-progress-fill h-full w-full ${gatesDone ? "bg-compliant" : "bg-navy"}`}
				style={`transform: scaleX(${Math.max(0, Math.min(1, progressPct / 100))})`}
			></div>
		</div>
	</header>

	{#if play?.can_seek}
		<div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-info-border bg-info-bg px-3 py-1.5 text-[12px] text-info sm:px-4">
			<span class="inline-flex items-center gap-2">
				<Info class="h-3.5 w-3.5 shrink-0" strokeWidth={2} aria-hidden="true" />
				<span>Admin seek active. Checkpoint blocking disabled for this session.</span>
			</span>
			{#if active}
				<button
					type="button"
					onclick={openQuiz}
					class="btn btn-secondary h-[30px] border-info-border px-2.5 text-[12px] text-navy"
				>
					Show Checkpoint Quiz
				</button>
			{:else if totalCheckpoints === 0 && !gatesDone}
				<button
					type="button"
					onclick={() => void markVideoWatched(true)}
					disabled={pending}
					class="btn btn-secondary h-[30px] border-info-border px-2.5 text-[12px] text-navy"
				>
					Mark Watched
				</button>
			{/if}
		</div>
	{/if}

	<!-- Middle Stage -->
	<div class="relative flex min-h-0 flex-1 flex-col overflow-hidden">
		<div class="pointer-events-none absolute inset-x-0 top-3 z-30 flex justify-center px-3 sm:px-4">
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
		{#if error}
			<main class="relative flex min-h-0 flex-1 flex-col overflow-hidden">
				<div class="flex min-h-0 flex-1 items-center justify-center p-4">
					<div
						role="alert"
						class="card-surface flex w-full max-w-2xl flex-wrap items-center justify-between gap-4 border-critical-border bg-critical-bg p-5"
					>
						<div>
							<p class="text-[15px] font-semibold text-critical">Unable to open training module</p>
							<p class="mt-0.5 text-[13px] text-ink-secondary">{error}</p>
						</div>
						<a href="/" class="btn btn-secondary h-[44px] px-4 text-[14px]">Back to Modules</a>
					</div>
				</div>
			</main>
		{:else if !play}
			<main class="relative flex min-h-0 flex-1 flex-col overflow-hidden">
				<div class="flex min-h-0 flex-1 items-center justify-center p-3 sm:p-5">
					<div class="skeleton h-full w-full rounded-lg"></div>
				</div>
			</main>
		{:else}
			<main
				inert={overlayActive}
				class="relative flex min-h-0 flex-1 flex-col overflow-hidden"
			>
				<!-- Video Container (always mounted and visible so playback state persists and dark frame prevents white flash) -->
				<section class="relative flex min-h-0 flex-1 items-center justify-center p-1.5 sm:p-2.5">
					<div
						data-receded={overlayActive ? "true" : "false"}
						class="video-frame relative flex h-full w-full items-center justify-center overflow-hidden rounded-lg border border-border bg-black"
					>
						<video
							bind:this={videoEl}
							src={play.video_url}
							playsinline
							preload="metadata"
							class="h-full w-full bg-black object-contain"
							onloadedmetadata={onLoaded}
							ontimeupdate={onTime}
							onseeking={clampPlayback}
							onratechange={clampPlayback}
							onpause={() => {
								paused = true;
							}}
							onplay={() => {
								paused = false;
								videoEnded = false;
								if (quizOpen) videoEl?.pause();
							}}
							onended={() => {
								videoEnded = true;
								void markVideoWatched(false);
							}}
						></video>
					</div>
				</section>
			</main>

			<!-- Slim White Bottom Control Bar (always mounted while play is loaded to avoid height reflow) -->
			<footer
				inert={overlayActive}
				class="shrink-0 space-y-1.5 border-t border-border-subtle bg-surface px-3 py-2 sm:px-4"
			>
				<!-- Integrated Scrubber with Checkpoint Dots -->
				<div class="flex items-center gap-2.5">
					<span class="shrink-0 font-mono text-[12px] text-ink-secondary tabular-nums">
						{formatTime(current)}
					</span>
					<div class="relative flex h-7 flex-1 items-center">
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
								{#each play.segments as segment (segment.id)}
									{@const segResult = play.segment_results[String(segment.position)]}
									<span
										title={segment.title}
										style={`left: ${Math.min(100, Math.max(0, (segment.gate_seconds / duration) * 100))}%`}
										class={`absolute top-1/2 h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow-sm ${
											segResult === "tick"
												? "bg-compliant"
												: segResult === "cross"
													? "bg-critical"
													: "bg-warning-accent"
										}`}
									></span>
								{/each}
							{/if}
						</div>
						<input
							aria-label="Video playback position"
							class="relative z-10 h-7 w-full cursor-pointer accent-navy"
							type="range"
							min="0"
							max={duration || 0}
							step="0.1"
							value={current}
							oninput={onScrub}
						/>
					</div>
					<span class="shrink-0 font-mono text-[12px] text-ink-muted tabular-nums">
						{formatTime(duration)}
					</span>
				</div>

				<!-- 44px Touch Playback Controls -->
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							onclick={togglePlay}
							disabled={quizOpen}
							class="btn btn-primary h-[44px] px-4 text-[14px]"
						>
							{#if paused}
								<Play class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
								<span>Play</span>
							{:else}
								<Pause class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
								<span>Pause</span>
							{/if}
						</button>
						<button
							type="button"
							onclick={() => skip(-5)}
							disabled={quizOpen}
							class="btn btn-secondary h-[44px] px-3 text-[14px]"
						>
							<RotateCcw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							<span>Back 5s</span>
						</button>
						<button
							type="button"
							onclick={() => skip(5)}
							disabled={quizOpen || (!play.can_seek && current >= allowedTime() - 0.1)}
							class="btn btn-secondary h-[44px] px-3 text-[14px]"
						>
							<RotateCw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							<span>Forward 5s</span>
						</button>
					</div>

					<div class="flex flex-wrap items-center gap-2">
						{#if canSignOff}
							<a
								href={`/modules/${play.module_id}/sign`}
								class="btn btn-success h-[44px] px-4 text-[14px]"
							>
								<span>Sign and Finish</span>
								<ArrowRight class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							</a>
						{:else if gatesDone && cycleCompleted}
							<button
								type="button"
								onclick={() => void refresher()}
								disabled={pending}
								class="btn btn-secondary h-[44px] px-4 text-[14px]"
							>
								<RotateCcw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
								<span>Take Refresher Again</span>
							</button>
						{/if}
						{#if fullscreenSupported}
							<button
								type="button"
								onclick={() => void toggleFullscreen()}
								aria-pressed={isFullscreen}
								class={`btn btn-secondary h-[44px] px-3 text-[13px] ${
									isFullscreen ? "border-navy-tint-border bg-navy-tint text-navy" : ""
								}`}
							>
								{#if isFullscreen}
									<Minimize2 class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
									<span>Exit</span>
								{:else}
									<Maximize2 class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
									<span>Fullscreen</span>
								{/if}
							</button>
						{/if}
					</div>
				</div>
			</footer>

			<!-- Shared Deep-Navy Translucent Scrim -->
			<div
				aria-hidden="true"
				data-open={overlayActive ? "true" : "false"}
				class="stage-scrim absolute inset-0 z-10"
			></div>

			<!-- Quiz Checkpoint Overlay Layer -->
			<div
				bind:this={quizScrollEl}
				data-open={quizShowing ? "true" : "false"}
				inert={!quizShowing}
				class="stage-panel absolute inset-0 z-20 flex items-start justify-center overflow-y-auto overscroll-contain p-3 sm:p-5"
			>
				{#if renderedQuizSegment}
					<form
						class={`stage-panel-card card-surface my-auto w-full max-w-3xl space-y-5 border-2 p-5 shadow-[0_18px_48px_rgba(2,22,61,0.38)] sm:p-6 ${
							submitFeedback === "pass"
								? "border-compliant"
								: submitFeedback
									? "border-critical"
									: "border-navy"
						}`}
						onsubmit={(event) => {
							event.preventDefault();
							void submitQuiz();
						}}
					>
						<div class="flex flex-wrap items-start justify-between gap-2 border-b border-border-subtle pb-3">
							<div class="min-w-0 flex-1">
								<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-navy-light">
									Checkpoint {renderedQuizSegment.position + 1} of {totalCheckpoints}
								</p>
								<h2
									dir="auto"
									class="mt-0.5 font-display text-[18px] font-bold leading-[1.3] text-ink [overflow-wrap:anywhere]"
								>
									{renderedQuizSegment.title}
								</h2>
							</div>
							<StatusBadge
								tone={submitFeedback === "pass" ? "compliant" : submitFeedback ? "critical" : "info"}
								label={
									submitFeedback === "pass"
										? "Passed"
										: submitFeedback === "fail-restart"
											? "Retry Required"
											: submitFeedback === "fail-cross"
												? "Not Passed"
												: "Quiz Required"
								}
							/>
						</div>

						{#each renderedQuizSegment.questions as question, qIndex}
							{@const expected = Math.max(1, question.select_count ?? 1)}
							{@const isMulti = expected > 1}
							{@const chosen = picks[question.id] ?? []}
							{@const qError = questionErrors[question.id]}
							<fieldset class="min-w-0 space-y-3">
								<div class="flex flex-wrap items-baseline justify-between gap-2">
									<legend
										dir="auto"
										class="min-w-0 font-display text-[16px] font-semibold leading-[1.45] text-ink [overflow-wrap:anywhere]"
									>
										{qIndex + 1}. {question.prompt}
									</legend>
									{#if isMulti}
										<span
											class={`inline-flex shrink-0 items-center rounded-full border px-2.5 py-0.5 text-[12px] font-semibold tabular-nums transition-colors duration-150 ease-[var(--ease-out)] ${
												chosen.length === expected
													? "border-navy-tint-border bg-navy-tint text-navy"
													: chosen.length > expected
														? "border-warning-border bg-warning-bg text-warning"
														: "border-border-subtle bg-surface-alt text-ink-secondary"
											}`}
										>
											Select {expected} · {chosen.length}/{expected} selected
										</span>
									{/if}
								</div>
								<div class="grid gap-2.5 pt-1">
									{#each question.choices as choice, index}
										{@const selected = chosen.includes(index)}
										<label
											class={`quiz-choice flex min-h-[52px] min-w-0 cursor-pointer items-start gap-3.5 rounded-lg border-2 px-4 py-3 transition-[background-color,border-color,transform,scale] duration-150 ease-[var(--ease-out)] active:scale-[0.98] focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-navy ${
												selected
													? "quiz-choice-selected border-navy bg-navy-tint text-navy"
													: "border-border bg-surface text-ink"
											}`}
										>
											<input
												type={isMulti ? "checkbox" : "radio"}
												name={isMulti ? `${question.id}-${index}` : question.id}
												checked={selected}
												onchange={() => {
													if (isMulti) toggleMulti(question.id, index);
													else selectSingle(question.id, index);
												}}
												class="sr-only"
											/>
											{#if isMulti}
												<span
													aria-hidden="true"
													class={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-[5px] border-2 transition-[background-color,border-color] duration-150 ease-[var(--ease-out)] ${
														selected
															? "border-navy bg-navy"
															: "border-border bg-surface"
													}`}
												>
													<Check
														class={`quiz-check-icon h-3.5 w-3.5 text-white transition-[opacity,transform] duration-150 ease-[var(--ease-out)] ${
															selected ? "scale-100 opacity-100" : "scale-90 opacity-0"
														}`}
														strokeWidth={2.5}
													/>
												</span>
											{:else}
												<span
													aria-hidden="true"
													class={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border-2 transition-colors duration-150 ease-[var(--ease-out)] ${
														selected ? "border-navy bg-white" : "border-border bg-surface"
													}`}
												>
													<span
														class={`quiz-radio-dot h-2.5 w-2.5 rounded-full bg-navy transition-[opacity,transform] duration-150 ease-[var(--ease-out)] ${
															selected ? "scale-100 opacity-100" : "scale-95 opacity-0"
														}`}
													></span>
												</span>
											{/if}
											<span
												dir="auto"
												class={`min-w-0 flex-1 text-[16px] leading-[1.45] [overflow-wrap:anywhere] ${selected ? "font-medium" : ""}`}
											>
												{choice}
											</span>
										</label>
									{/each}
								</div>
								{#if qError}
									<p role="alert" class="text-[13px] font-medium text-critical">
										{qError}
									</p>
								{/if}
							</fieldset>
						{/each}

						<div class="flex flex-wrap items-center justify-between gap-3 border-t border-border-subtle pt-4">
							<p class="text-[12px] text-ink-muted">
								Failing a checkpoint restarts this segment with one retry.
							</p>
							<div class="flex items-center gap-2">
								{#if play.can_seek}
									<button
										type="button"
										onclick={closeQuiz}
										class="btn btn-secondary h-[44px] px-4 text-[14px]"
									>
										Close
									</button>
								{/if}
								<button
									type="submit"
									disabled={pending}
									class={`btn h-[44px] px-5 text-[14px] ${
										submitFeedback === "pass"
											? "btn-success"
											: submitFeedback
												? "btn-destructive"
												: "btn-primary"
									}`}
								>
									{#if submitFeedback === "pass"}
										<CheckCircle2 class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
										<span>Passed</span>
									{:else if submitFeedback}
										<span>Not Passed</span>
									{:else if pending}
										<Loader2 class="h-4 w-4 animate-spin" strokeWidth={2} aria-hidden="true" />
										<span>Checking…</span>
									{:else}
										<span>Submit Checkpoint</span>
									{/if}
								</button>
							</div>
						</div>
					</form>
				{/if}
			</div>

			<!-- Completion Overlay Layer -->
			<div
				data-open={completeShowing ? "true" : "false"}
				inert={!completeShowing}
				class="stage-panel absolute inset-0 z-20 flex items-start justify-center overflow-y-auto overscroll-contain p-4"
			>
				<div class="stage-panel-card card-surface my-auto w-full max-w-md space-y-4 border-compliant-border p-5 text-center shadow-[0_18px_48px_rgba(2,22,61,0.38)] sm:p-6">
					<div class="mx-auto flex h-12 w-12 items-center justify-center rounded-full border border-compliant-border bg-compliant-bg text-compliant">
						<CheckCircle2 class="h-6 w-6" strokeWidth={2} aria-hidden="true" />
					</div>
					<div class="space-y-1.5">
						<h2 class="font-display text-[20px] font-bold text-ink">
							Training Video Complete
						</h2>
						<p class="text-[14px] leading-[1.5] text-ink-secondary">
							{#if cycleCompleted}
								This attempt is already signed off. Start a refresher to complete this module again.
							{:else if totalCheckpoints === 0}
								Video watched in full. Continue below to sign and complete this module.
							{:else}
								All checkpoints complete. Continue below to sign and finish this module.
							{/if}
						</p>
					</div>
					<div class="flex flex-col items-stretch justify-center gap-2 sm:flex-row sm:flex-wrap sm:items-center">
						{#if canSignOff}
							<a
								href={`/modules/${play.module_id}/sign`}
								class="btn btn-success h-[44px] px-5 text-[14px]"
							>
								<span>Sign and Finish</span>
								<ArrowRight class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							</a>
						{/if}
						<button
							type="button"
							onclick={() => void refresher()}
							disabled={pending}
							class="btn btn-secondary h-[44px] px-4 text-[14px]"
						>
							<RotateCcw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							<span>Take Refresher Again</span>
						</button>
						<button
							type="button"
							onclick={dismissCompleteOverlay}
							class="btn btn-ghost h-[40px] px-3 text-[13px]"
						>
							Back to Video
						</button>
					</div>
				</div>
			</div>

		{/if}
	</div>
</div>

<style>
	.video-frame {
		transform: scale(1);
		transition: transform var(--duration-base) var(--ease-out);
	}

	.video-frame[data-receded="true"] {
		transform: scale(0.988);
		transition: transform var(--duration-overlay) var(--ease-out);
	}

	.stage-scrim {
		background-color: rgba(2, 22, 61, 0.72);
		backdrop-filter: blur(6px);
		-webkit-backdrop-filter: blur(6px);
		opacity: 0;
		visibility: hidden;
		pointer-events: none;
		transition:
			opacity 180ms var(--ease-out),
			visibility 0ms linear 180ms;
	}

	.stage-scrim[data-open="true"] {
		opacity: 1;
		visibility: visible;
		pointer-events: auto;
		transition:
			opacity 220ms var(--ease-out),
			visibility 0ms linear 0ms;
	}

	.stage-panel {
		visibility: hidden;
		pointer-events: none;
		transition: visibility 0ms linear 160ms;
	}

	.stage-panel[data-open="true"] {
		visibility: visible;
		pointer-events: auto;
		transition: visibility 0ms linear 0ms;
	}

	.stage-panel-card {
		opacity: 0;
		transform: translateY(8px) scale(0.96);
		filter: blur(2px);
		transition:
			opacity 160ms var(--ease-out),
			transform 160ms var(--ease-out),
			filter 160ms var(--ease-out),
			border-color var(--duration-fast) var(--ease-out);
	}

	.stage-panel[data-open="true"] .stage-panel-card {
		opacity: 1;
		transform: translateY(0) scale(1);
		filter: blur(0px);
		transition:
			opacity var(--duration-overlay) var(--ease-out) 35ms,
			transform var(--duration-overlay) var(--ease-out) 35ms,
			filter var(--duration-overlay) var(--ease-out) 35ms,
			border-color var(--duration-fast) var(--ease-out);
	}

	.stage-notice {
		opacity: 0;
		visibility: hidden;
		pointer-events: none;
		transform: translateY(-6px) scale(0.97);
		transition:
			opacity var(--duration-fast) var(--ease-out),
			transform var(--duration-fast) var(--ease-out),
			visibility 0ms linear var(--duration-fast);
	}

	.stage-notice[data-open="true"] {
		opacity: 1;
		visibility: visible;
		pointer-events: auto;
		transform: translateY(0) scale(1);
		transition:
			opacity var(--duration-base) var(--ease-out),
			transform var(--duration-base) var(--ease-out),
			visibility 0ms linear 0ms;
	}

	@starting-style {
		.stage-panel[data-open="true"] .stage-panel-card {
			opacity: 0;
			transform: translateY(8px) scale(0.96);
			filter: blur(2px);
		}

		.stage-notice[data-open="true"] {
			opacity: 0;
			transform: translateY(-6px) scale(0.97);
		}
	}

	.header-progress-fill {
		transform-origin: left center;
		transition:
			transform var(--duration-base) var(--ease-out),
			background-color var(--duration-base) ease;
	}

	.header-progress-fill[data-continuous="true"] {
		transition:
			transform 120ms linear,
			background-color var(--duration-base) ease;
	}

	.step-dot {
		transition:
			background-color var(--duration-base) var(--ease-out),
			border-color var(--duration-base) var(--ease-out),
			transform var(--duration-base) var(--ease-out);
	}

	.step-dot-core {
		transition:
			opacity var(--duration-base) var(--ease-out),
			transform var(--duration-base) var(--ease-out);
	}

	@media (hover: hover) and (pointer: fine) {
		.quiz-choice:not(.quiz-choice-selected):hover {
			background-color: var(--color-surface-alt);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.video-frame,
		.video-frame[data-receded="true"] {
			transform: none;
			transition: none;
		}

		.stage-scrim {
			transition:
				opacity 150ms ease,
				visibility 0ms linear 150ms;
		}

		.stage-scrim[data-open="true"] {
			transition:
				opacity 150ms ease,
				visibility 0ms linear 0ms;
		}

		.stage-panel {
			transition: visibility 0ms linear 150ms;
		}

		.stage-panel[data-open="true"] {
			transition: visibility 0ms linear 0ms;
		}

		.stage-panel-card,
		.stage-panel[data-open="true"] .stage-panel-card {
			transform: none;
			filter: none;
			transition: opacity 150ms ease;
			transition-delay: 0ms;
		}

		.stage-notice {
			transform: none;
			transition:
				opacity 150ms ease,
				visibility 0ms linear 150ms;
		}

		.stage-notice[data-open="true"] {
			transform: none;
			transition:
				opacity 150ms ease,
				visibility 0ms linear 0ms;
		}

		@starting-style {
			.stage-panel[data-open="true"] .stage-panel-card,
			.stage-notice[data-open="true"] {
				opacity: 0;
			}
		}

		.header-progress-fill,
		.header-progress-fill[data-continuous="true"] {
			transition: background-color 150ms ease;
		}

		.step-dot {
			transform: none;
			scale: none;
			transition:
				background-color 150ms ease,
				border-color 150ms ease;
		}

		.step-dot-core {
			transform: none;
			scale: none;
			transition: opacity 150ms ease;
		}

		.quiz-check-icon,
		.quiz-radio-dot {
			transform: none;
			scale: none;
			transition: opacity 150ms ease;
		}

		.quiz-choice:active {
			transform: none;
			scale: none;
		}
	}
</style>
