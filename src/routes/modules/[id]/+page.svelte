<script lang="ts">
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import {
		ArrowLeft,
		ArrowRight,
		Check,
		Info,
		Loader2,
		Maximize2,
		Minimize2,
		Pause,
		Play,
		RotateCcw,
		RotateCw,
	} from "lucide-svelte";
	import StatusBadge, { type StatusTone } from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import {
		formatTime,
		learnerModuleTitle,
		type AnswerResponse,
		type PlayState,
	} from "$lib/player";
	import { loadStaff, type StaffSession } from "$lib/staff";

	const moduleId = $derived(page.params.id ?? "");

	let staff = $state<StaffSession | null>(null);
	let play = $state<PlayState | null>(null);
	let error = $state("");
	let notice = $state("");
	let noticeTone = $state<"info" | "compliant" | "critical">("info");
	let pending = $state(false);
	let quizOpen = $state(false);
	let largePlayer = $state(false);
	let returningToVideo = $state(false);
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

	const PLAYER_SIZE_KEY = "tm-lms-player-large";

	function togglePlayerSize() {
		largePlayer = !largePlayer;
		try {
			localStorage.setItem(PLAYER_SIZE_KEY, largePlayer ? "1" : "0");
		} catch {}
	}

	function closeQuiz() {
		if (quizOpen) returningToVideo = true;
		quizOpen = false;
	}

	function openQuiz() {
		if (!active || quizOpen) return;
		quizOpen = true;
		picks = {};
		questionErrors = {};
		videoEl?.pause();
		if (typeof window !== "undefined" && window.scrollY > 80) {
			const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
			window.scrollTo({ top: 0, behavior: reduced ? "auto" : "smooth" });
		}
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
		try {
			largePlayer = localStorage.getItem(PLAYER_SIZE_KEY) === "1";
		} catch {}
		void boot();
	});

	function onLoaded() {
		if (!videoEl || !play) return;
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
		if (videoEl.paused) void videoEl.play();
		else videoEl.pause();
	}

	function skip(delta: number) {
		if (!videoEl || !play || quizOpen) return;
		const target = Math.max(0, videoEl.currentTime + delta);
		const next = play.can_seek ? target : Math.min(target, allowedTime());
		videoEl.currentTime = next;
		current = next;
		lastPlaybackTime = next;
		if (!play.can_seek && active && next >= active.gate_seconds - 0.05) openQuiz();
	}

	async function submitQuiz() {
		if (!play || !active || !staff) return;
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
			noticeTone = "critical";
			notice = "Complete each highlighted question before submitting this checkpoint.";
			return;
		}
		questionErrors = {};
		pending = true;
		notice = "";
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
			if (result.action === "restart") {
				noticeTone = "critical";
				notice = "Not passed. This segment will play again from the start. One try left.";
				play.unlocked_segment = result.unlocked_segment;
				maxWatched = result.restart_at_seconds;
				lastPlaybackTime = result.restart_at_seconds;
				current = result.restart_at_seconds;
				closeQuiz();
				void api("/api/progress", {
					method: "POST",
					body: JSON.stringify({
						staff_id: staff.staff_id,
						module_id: play.module_id,
						position_seconds: result.restart_at_seconds,
					}),
				}).catch(() => {});
				if (videoEl) {
					videoEl.currentTime = result.restart_at_seconds;
					void videoEl.play();
				}
				return;
			}
			play.segment_results = {
				...play.segment_results,
				[String(segmentPosition)]: result.segment_result ?? "cross",
			};
			play.unlocked_segment = result.unlocked_segment;
			noticeTone = result.segment_result === "tick" ? "compliant" : "critical";
			notice =
				result.segment_result === "tick"
					? "Checkpoint passed. Continuing playback."
					: "Not passed. This checkpoint is marked with a cross. The video can continue.";
			closeQuiz();
			if (videoEl) {
				const nextTime = Math.min(videoEl.duration || checkpointAt, checkpointAt + 0.05);
				maxWatched = Math.max(maxWatched, nextTime);
				lastPlaybackTime = nextTime;
				current = nextTime;
				if (videoEl.currentTime >= checkpointAt - 0.05) videoEl.currentTime = nextTime;
				void videoEl.play();
			}
		} catch (err) {
			noticeTone = "critical";
			notice = err instanceof Error ? err.message : "Could not submit this checkpoint";
		} finally {
			pending = false;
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
			noticeTone = "compliant";
			notice = "Video complete. Continue below to sign and finish this module.";
		} catch (err) {
			noticeTone = "critical";
			notice = err instanceof Error ? err.message : "Could not record video completion";
		} finally {
			pending = false;
		}
	}

	async function refresher() {
		if (!staff || !moduleId) return;
		pending = true;
		error = "";
		notice = "";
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

	function segmentStatus(position: number): { tone: StatusTone; label: string } {
		const result = play?.segment_results[String(position)];
		if (result === "tick") return { tone: "compliant", label: "Passed" };
		if (result === "cross") return { tone: "critical", label: "Not Passed" };
		if (play?.unlocked_segment === position) return { tone: "info", label: "Current" };
		return { tone: "pending", label: "Waiting" };
	}
</script>

<!-- Sticky 56px Minimal Lesson Header -->
<header class="sticky top-0 z-20 border-b border-border-subtle bg-surface">
	<div class="mx-auto flex min-h-[56px] max-w-4xl flex-wrap items-center justify-between gap-x-3 gap-y-2 px-4 py-2">
		<a href="/" class="btn btn-secondary h-[38px] shrink-0 px-3 text-[13px]">
			<ArrowLeft class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
			<span>Modules</span>
		</a>

		{#if play}
			<div class="min-w-0 flex-1 text-center">
				<p class="font-mono text-[11px] text-ink-muted [overflow-wrap:anywhere]">{play.doc_id}</p>
				<p
					dir="auto"
					class="font-display text-[14px] font-semibold leading-[1.3] text-ink [overflow-wrap:anywhere]"
				>
					{learnerModuleTitle(play.title)}
				</p>
			</div>

			<span class="shrink-0 rounded-full border border-navy-tint-border bg-navy-tint px-3 py-1 font-mono text-[12px] font-semibold text-navy tabular-nums">
				{#if totalCheckpoints === 0}
					{gatesDone ? "Video Watched" : "Watch to End"}
				{:else if gatesDone}
					All {totalCheckpoints} Done
				{:else}
					Checkpoint {Math.min(completedCheckpoints + 1, totalCheckpoints)} of {totalCheckpoints}
				{/if}
			</span>
		{/if}
	</div>
	<div class="h-1 w-full bg-border-subtle">
		<div
			class={`h-full transition-[width] duration-200 ${gatesDone ? "bg-compliant" : "bg-navy"}`}
			style={`width: ${progressPct}%`}
		></div>
	</div>
</header>

<main class="mx-auto max-w-6xl px-4 py-6">
	{#if error}
		<div
			role="alert"
			class="card-surface mx-auto flex w-full max-w-3xl flex-wrap items-center justify-between gap-4 border-critical-border bg-critical-bg p-5"
		>
			<div>
				<p class="text-[15px] font-semibold text-critical">Unable to open training module</p>
				<p class="mt-0.5 text-[13px] text-ink-secondary">{error}</p>
			</div>
			<a href="/" class="btn btn-secondary h-[44px] px-4 text-[14px]">Back to Modules</a>
		</div>
	{:else if !play}
		<div class="mx-auto w-full max-w-3xl space-y-4">
			<div class="card-surface p-4">
				<div class="skeleton aspect-video w-full rounded-lg"></div>
				<div class="mt-4 flex gap-2">
					<div class="skeleton h-[44px] w-32"></div>
					<div class="skeleton h-[44px] w-24"></div>
				</div>
			</div>
		</div>
	{:else}
		<div class="space-y-5">
			{#if play.can_seek}
				<div class="mx-auto flex w-full max-w-3xl flex-wrap items-center justify-between gap-3 rounded-lg border border-info-border border-l-[3px] border-l-navy bg-info-bg px-4 py-3 text-[14px] text-info">
					<span class="inline-flex items-center gap-2">
						<Info class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Admin seek is active. Checkpoint blocking is disabled for this session.</span>
					</span>
					{#if active}
						<button
							type="button"
							onclick={openQuiz}
							class="btn btn-secondary h-[36px] border-info-border px-3 text-[12px] text-navy"
						>
							Show Checkpoint Quiz
						</button>
					{:else if totalCheckpoints === 0 && !gatesDone}
						<button
							type="button"
							onclick={() => void markVideoWatched(true)}
							disabled={pending}
							class="btn btn-secondary h-[36px] border-info-border px-3 text-[12px] text-navy"
						>
							Mark Watched
						</button>
					{/if}
				</div>
			{/if}

			{#if notice}
				<div
					role="alert"
					class={`mx-auto w-full max-w-3xl rounded-lg border px-4 py-3 text-[14px] font-medium ${
						noticeTone === "compliant"
							? "border-compliant-border bg-compliant-bg text-compliant"
							: noticeTone === "critical"
								? "border-critical-border bg-critical-bg text-critical"
								: "border-info-border bg-info-bg text-info"
					}`}
				>
					{notice}
				</div>
			{/if}

			<!-- Video Stage -->
			<section
				class={`card-surface mx-auto w-full border-border p-4 space-y-4 ${largePlayer ? "max-w-6xl" : "max-w-3xl"} ${returningToVideo ? "video-return" : ""}`}
				class:hidden={quizOpen && !!active}
				onanimationend={() => {
					returningToVideo = false;
				}}
			>
				<div class="overflow-hidden rounded-lg bg-black">
					<video
						bind:this={videoEl}
						src={play.video_url}
						playsinline
						preload="metadata"
						class="aspect-video max-h-[calc(100dvh-230px)] min-h-[180px] w-full bg-black object-contain"
						onloadedmetadata={onLoaded}
						ontimeupdate={onTime}
						onseeking={clampPlayback}
						onratechange={clampPlayback}
						onpause={() => {
							paused = true;
						}}
						onplay={() => {
							paused = false;
							if (quizOpen) videoEl?.pause();
						}}
						onended={() => {
							void markVideoWatched(false);
						}}
					></video>
				</div>

				<!-- Scrubber with visual checkpoint markers -->
				<div class="space-y-1.5">
					<div class="relative flex items-center">
						<input
							aria-label="Video playback position"
							class="h-8 w-full cursor-pointer accent-navy"
							type="range"
							min="0"
							max={duration || 0}
							step="0.1"
							value={current}
							oninput={onScrub}
						/>
					</div>
					<div class="flex items-center justify-between font-mono text-[12px] text-ink-muted tabular-nums">
						<span>{formatTime(current)}</span>
						<span>{formatTime(duration)}</span>
					</div>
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
							class="btn btn-secondary h-[44px] px-3.5 text-[14px]"
						>
							<RotateCcw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							<span>Back 5s</span>
						</button>
						<button
							type="button"
							onclick={() => skip(5)}
							disabled={quizOpen || (!play.can_seek && current >= allowedTime() - 0.1)}
							class="btn btn-secondary h-[44px] px-3.5 text-[14px]"
						>
							<RotateCw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
							<span>Forward 5s</span>
						</button>
					</div>

					<div class="flex flex-wrap items-center gap-2.5">
						<span class="font-mono text-[13px] text-ink-secondary tabular-nums">
							{formatTime(current)} / {formatTime(duration)}
						</span>
						<button
							type="button"
							onclick={togglePlayerSize}
							aria-pressed={largePlayer}
							class={`btn btn-secondary hidden h-[44px] px-3.5 text-[14px] md:inline-flex ${
								largePlayer ? "border-navy-tint-border bg-navy-tint text-navy" : ""
							}`}
						>
							{#if largePlayer}
								<Minimize2 class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
								<span>Standard Size</span>
							{:else}
								<Maximize2 class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
								<span>Increase Player Size</span>
							{/if}
						</button>
					</div>
				</div>
			</section>

			<!-- Quiz Checkpoint Card -->
			{#if quizOpen && active}
				<form
					style="overscroll-behavior: contain;"
					class="card-surface quiz-enter mx-auto w-full max-w-3xl space-y-5 border-2 border-navy p-5 sm:p-6 shadow-[0_2px_6px_rgba(4,36,100,0.12)]"
					onsubmit={(event) => {
						event.preventDefault();
						void submitQuiz();
					}}
				>
					<div class="flex flex-wrap items-start justify-between gap-2 border-b border-border-subtle pb-3">
						<div class="min-w-0 flex-1">
							<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-navy-light">
								Checkpoint {active.position + 1} of {totalCheckpoints}
							</p>
							<h2
								dir="auto"
								class="mt-0.5 font-display text-[18px] font-bold leading-[1.3] text-ink [overflow-wrap:anywhere]"
							>
								{active.title}
							</h2>
						</div>
						<StatusBadge tone="info" label="Quiz Required" />
					</div>

					{#each active.questions as question, qIndex}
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
										class={`quiz-choice flex min-h-[52px] min-w-0 cursor-pointer items-start gap-3.5 rounded-lg border-2 px-4 py-3 transition-[background-color,border-color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.99] focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-navy ${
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
													class={`h-3.5 w-3.5 text-white transition-[opacity,transform] duration-150 ease-[var(--ease-out)] ${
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
													class={`h-2.5 w-2.5 rounded-full bg-navy transition-[opacity,transform] duration-150 ease-[var(--ease-out)] ${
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
								class="btn btn-primary h-[44px] px-5 text-[14px]"
							>
								{#if pending}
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

			<!-- Segment Progress List -->
			<section class="card-surface mx-auto w-full max-w-3xl p-5 space-y-3">
				<h2 class="font-display text-[16px] font-semibold text-ink">
					{play.segments.length === 0 ? "Module Completion" : "Module Checkpoints"}
				</h2>
				{#if play.segments.length === 0}
					<p class="text-[14px] text-ink-secondary">
						{gatesDone
							? "Video watched in full. Continue below to sign and complete this module."
							: "Watch this training video to the end to unlock sign-off."}
					</p>
				{:else}
					<ol class="divide-y divide-border-subtle">
						{#each play.segments as segment}
							{@const status = segmentStatus(segment.position)}
							<li class="flex flex-wrap items-start justify-between gap-3 py-3">
								<div class="min-w-0 flex-1">
									<p
										dir="auto"
										class="text-[15px] font-medium leading-[1.35] text-ink [overflow-wrap:anywhere]"
									>
										{segment.title}
									</p>
									<p class="mt-0.5 font-mono text-[12px] text-ink-muted tabular-nums">
										{formatTime(segment.start_seconds)} – {formatTime(segment.gate_seconds)}
									</p>
								</div>
								<StatusBadge tone={status.tone} label={status.label} />
							</li>
						{/each}
					</ol>
				{/if}

				<div class="flex flex-wrap items-center gap-3 border-t border-border-subtle pt-4">
					{#if gatesDone}
						<a
							href={`/modules/${play.module_id}/sign`}
							class="btn btn-success h-[44px] px-5 text-[14px]"
						>
							<span>Sign and Finish</span>
							<ArrowRight class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
						</a>
					{/if}
					{#if play.has_completion || gatesDone}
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
				</div>
			</section>
		</div>
	{/if}
</main>

<style>
	@keyframes quizEnter {
		from {
			opacity: 0;
			transform: translateY(6px) scale(0.985);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	@keyframes videoReturn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	.quiz-enter {
		animation: quizEnter 200ms var(--ease-out) both;
	}

	.video-return {
		animation: videoReturn 150ms var(--ease-out) both;
	}

	@media (hover: hover) and (pointer: fine) {
		.quiz-choice:not(.quiz-choice-selected):hover {
			background-color: var(--color-surface-alt);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.quiz-enter,
		.video-return {
			animation: videoReturn 150ms ease both;
		}

		.quiz-choice:active {
			transform: none;
		}
	}
</style>
