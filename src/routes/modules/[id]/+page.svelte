<script lang="ts">
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import { api } from "$lib/http";
	import { formatTime, type AnswerResponse, type PlayState } from "$lib/player";
	import { loadStaff, type StaffSession } from "$lib/staff";

	const moduleId = $derived(page.params.id ?? "");

	let staff = $state<StaffSession | null>(null);
	let play = $state<PlayState | null>(null);
	let error = $state("");
	let notice = $state("");
	let pending = $state(false);
	let quizOpen = $state(false);
	let picks = $state<Record<string, number>>({});
	let current = $state(0);
	let duration = $state(0);
	let videoEl = $state<HTMLVideoElement | null>(null);
	let lastSave = 0;
	let started = false;

	let active = $derived(
		play?.segments.find((segment) => segment.position === play?.unlocked_segment) ?? null,
	);
	let gatesDone = $derived(
		!!play && play.segments.length > 0 && play.unlocked_segment >= play.segments.length,
	);

	function allowedTime(): number {
		if (!play) return 0;
		if (play.can_seek) return Number.isFinite(duration) && duration > 0 ? duration : Number.POSITIVE_INFINITY;
		if (!active) return Number.isFinite(duration) && duration > 0 ? duration : Number.POSITIVE_INFINITY;
		return active.gate_seconds;
	}

	function openQuiz() {
		if (!active || quizOpen) return;
		quizOpen = true;
		picks = {};
		videoEl?.pause();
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
		void boot();
	});

	function onLoaded() {
		if (!videoEl || !play) return;
		duration = videoEl.duration || 0;
		const startAt = Math.min(play.position_seconds, allowedTime());
		if (startAt > 0.2) videoEl.currentTime = startAt;
		if (!play.can_seek && active && videoEl.currentTime >= active.gate_seconds - 0.05) {
			openQuiz();
		}
	}

	function clampPlayback() {
		if (!videoEl || !play || play.can_seek) return;
		const allowed = allowedTime();
		if (videoEl.currentTime > allowed + 0.15) {
			videoEl.currentTime = allowed;
			videoEl.pause();
			openQuiz();
		}
	}

	function onTime() {
		if (!videoEl || !play) return;
		current = videoEl.currentTime;
		if (!play.can_seek) {
			const allowed = allowedTime();
			if (videoEl.currentTime > allowed + 0.2) {
				videoEl.currentTime = allowed;
				videoEl.pause();
				openQuiz();
				return;
			}
			if (active && !quizOpen && videoEl.currentTime >= active.gate_seconds - 0.05) {
				videoEl.currentTime = Math.min(videoEl.currentTime, active.gate_seconds);
				videoEl.pause();
				openQuiz();
				return;
			}
		}
		if (videoEl.playbackRate !== 1 && !play.can_seek) videoEl.playbackRate = 1;
		const now = Date.now();
		if (now - lastSave > 5000 && staff) {
			lastSave = now;
			void api("/api/progress", {
				method: "POST",
				body: JSON.stringify({
					staff_id: staff.staff_id,
					module_id: play.module_id,
					position_seconds: videoEl.currentTime,
				}),
			}).catch(() => {});
		}
	}

	function onScrub(event: Event) {
		if (!videoEl || !play) return;
		const value = Number((event.currentTarget as HTMLInputElement).value);
		const next = play.can_seek ? value : Math.min(value, allowedTime());
		videoEl.currentTime = next;
		current = next;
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
		if (!play.can_seek && active && next >= active.gate_seconds - 0.05) openQuiz();
	}

	async function submitQuiz() {
		if (!play || !active || !staff) return;
		for (const question of active.questions) {
			if (picks[question.id] === undefined) {
				notice = "Answer every question.";
				return;
			}
		}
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
						choice_index: picks[question.id],
					})),
				}),
			});
			const gateAt = active.gate_seconds;
			const segmentPosition = active.position;
			if (result.action === "restart") {
				notice = "Not passed. This segment will play again from the start. One try left.";
				play.unlocked_segment = result.unlocked_segment;
				quizOpen = false;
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
			notice =
				result.segment_result === "tick"
					? "Passed."
					: "Not passed. This segment is marked with a cross. The video can continue.";
			quizOpen = false;
			if (videoEl) {
				const nextTime = Math.min(videoEl.duration || gateAt, gateAt + 0.05);
				if (videoEl.currentTime >= gateAt - 0.05) videoEl.currentTime = nextTime;
				void videoEl.play();
			}
		} catch (err) {
			notice = err instanceof Error ? err.message : "Could not submit the gate";
		} finally {
			pending = false;
		}
	}

	async function refresher() {
		if (!staff || !moduleId) return;
		pending = true;
		error = "";
		notice = "";
		quizOpen = false;
		try {
			play = await api<PlayState>(`/api/modules/${moduleId}/start`, {
				method: "POST",
				body: JSON.stringify({ staff_id: staff.staff_id, refresher: true }),
			});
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

	function mark(position: number): string {
		const result = play?.segment_results[String(position)];
		if (result === "tick") return "Passed";
		if (result === "cross") return "Not passed";
		if (play?.unlocked_segment === position) return "Current";
		return "Waiting";
	}
</script>

{#if error}
	<p class="rounded-md bg-brick/20 px-4 py-3 text-paper">{error}</p>
{:else if !play}
	<p class="text-paper/70">{pending ? "Opening module…" : "Loading…"}</p>
{:else}
	<p class="text-sm uppercase tracking-wide text-amber">SWP {play.doc_id}</p>
	<h1 class="mt-1 text-3xl font-semibold tracking-tight">{play.title}</h1>
	{#if play.can_seek}
		<p class="mt-2 text-sm text-amber">Admin seek is on. Gate blocking is off for this session.</p>
	{/if}

	<div class="mt-6 overflow-hidden rounded-md bg-black">
		<video
			bind:this={videoEl}
			src={play.video_url}
			playsinline
			preload="metadata"
			class="aspect-video w-full bg-black"
			onloadedmetadata={onLoaded}
			ontimeupdate={onTime}
			onseeking={clampPlayback}
			onratechange={clampPlayback}
			onplay={() => {
				if (quizOpen) videoEl?.pause();
			}}
		></video>
	</div>

	<div class="mt-3 flex flex-wrap items-center gap-2">
		<button type="button" class="bg-amber px-4 py-2 font-semibold text-ink" onclick={togglePlay}>
			Play / pause
		</button>
		<button type="button" class="border border-white/20 px-3 py-2" onclick={() => skip(-5)}>Back 5s</button>
		<button type="button" class="border border-white/20 px-3 py-2" onclick={() => skip(5)}>Forward 5s</button>
		<span class="text-sm text-paper/70">{formatTime(current)} / {formatTime(duration)}</span>
		{#if play.can_seek}
			<button type="button" class="border border-amber px-3 py-2 text-amber" onclick={openQuiz}>
				Show gate quiz
			</button>
		{/if}
	</div>
	<label class="mt-3 block text-sm text-paper/70">
		Position
		<input
			class="mt-1 w-full accent-amber"
			type="range"
			min="0"
			max={duration || 0}
			step="0.1"
			value={current}
			oninput={onScrub}
		/>
	</label>

	{#if notice}
		<p class="mt-4 rounded-md bg-paper px-4 py-3 text-ink">{notice}</p>
	{/if}

	{#if quizOpen && active}
		<form class="mt-4 rounded-md bg-paper p-5 text-ink" onsubmit={(event) => { event.preventDefault(); void submitQuiz(); }}>
			<p class="text-sm uppercase tracking-wide text-pine">Gate · {active.title}</p>
			{#each active.questions as question}
				<fieldset class="mt-4">
					<legend class="font-semibold">{question.prompt}</legend>
					<div class="mt-2 grid gap-2">
						{#each question.choices as choice, index}
							<label class="flex items-start gap-2">
								<input
									type="radio"
									name={question.id}
									checked={picks[question.id] === index}
									onchange={() => {
										picks[question.id] = index;
									}}
								/>
								<span>{choice}</span>
							</label>
						{/each}
					</div>
				</fieldset>
			{/each}
			<div class="mt-4 flex gap-2">
				<button type="submit" class="bg-ink px-4 py-2 font-semibold text-paper" disabled={pending}>
					Submit gate
				</button>
				{#if play.can_seek}
					<button type="button" class="px-4 py-2" onclick={() => (quizOpen = false)}>Close</button>
				{/if}
			</div>
		</form>
	{/if}

	<ol class="mt-6 grid gap-2">
		{#each play.segments as segment}
			<li class="flex items-baseline justify-between rounded-md border border-white/10 px-3 py-2">
				<span>{segment.title}</span>
				<span class="text-sm text-paper/70">{mark(segment.position)}</span>
			</li>
		{/each}
	</ol>

	<div class="mt-6 flex flex-wrap gap-3">
		{#if gatesDone}
			<a class="bg-amber px-4 py-3 font-semibold text-ink" href={`/modules/${play.module_id}/sign`}>
				Sign and finish
			</a>
		{/if}
		{#if play.has_completion || gatesDone}
			<button type="button" class="border border-white/20 px-4 py-3" onclick={() => void refresher()} disabled={pending}>
				Take this refresher again
			</button>
		{/if}
	</div>
{/if}
