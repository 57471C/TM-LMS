<script lang="ts">
	import {
		AlertTriangle,
		ChevronDown,
		ChevronRight,
		Loader2,
		RefreshCw,
		Target,
		TrendingUp,
		Users,
	} from "lucide-svelte";
	import { onMount } from "svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";

	type ModuleRow = {
		id: string;
		doc_id: string;
		title: string;
		visible: boolean;
	};

	type Props = {
		modules: ModuleRow[];
		availableWorkAreas: string[];
		onerror: (message: string) => void;
	};

	type DateRange = "30d" | "90d" | "365d" | "all";
	type SubView = "rollout" | "checkpoints";
	type QuestionSort = "miss_rate" | "final_cross" | "lowest_recovery";
	type DistractorAttempt = "1" | "2";

	type RolloutMeta = {
		known_staff_count: number;
		swp_cached_staff_count: number;
		last_swp_sync_at: string | null;
	};
	type RolloutSummary = {
		completions_in_range: number;
		current: number;
		in_progress: number;
		stalled_7d: number;
		to_be_done: number;
		due_soon: number;
		overdue: number;
		open_exceptions: number;
		first_pass_rate: number | null;
	};
	type ModuleRolloutRow = {
		module_id: string;
		doc_id: string;
		title: string;
		allocation_label: string;
		assigned_staff: number;
		current: number;
		in_progress: number;
		stalled_7d: number;
		to_be_done: number;
		due_soon: number;
		overdue: number;
		completions_in_range: number;
		first_pass_rate: number | null;
		last_activity_at: string | null;
	};
	type WorkAreaRolloutRow = {
		work_area: string;
		staff_count: number;
		assigned_total: number;
		current: number;
		in_progress: number;
		stalled_7d: number;
		to_be_done: number;
		due_soon: number;
		overdue: number;
		compliance_rate: number | null;
	};
	type WeeklyCompletionPoint = {
		week_start: string;
		count: number;
	};
	type RolloutResponse = {
		meta: RolloutMeta;
		summary: RolloutSummary;
		by_module: ModuleRolloutRow[];
		by_work_area: WorkAreaRolloutRow[];
		weekly_completions: WeeklyCompletionPoint[];
	};

	type CheckpointSummary = {
		attempt_1_total: number;
		attempt_1_miss_count: number;
		attempt_1_miss_rate: number | null;
		rewatch_attempts: number;
		rewatch_passed: number;
		rewatch_recovery_rate: number | null;
		final_cross_count: number;
		stalled_at_checkpoint_count: number;
	};
	type ChoiceStat = {
		index: number;
		text: string;
		is_correct: boolean;
		attempt_1_count: number;
		attempt_1_rate: number | null;
		attempt_2_count: number;
		attempt_2_rate: number | null;
	};
	type WorkAreaMissStat = {
		work_area: string;
		attempts: number;
		miss_count: number;
		miss_rate: number | null;
	};
	type FinalCrossStaffRow = {
		staff_id: string;
		staff_name: string;
		work_area: string;
		attempted_at: string;
		chosen_text: string;
	};
	type QuestionInsightRow = {
		question_id: string;
		module_id: string;
		doc_id: string;
		module_title: string;
		segment_id: string;
		segment_position: number;
		segment_title: string;
		prompt: string;
		is_multi_select: boolean;
		attempt_1_total: number;
		attempt_1_miss_count: number;
		attempt_1_miss_rate: number | null;
		attempt_2_total: number;
		rewatch_attempts: number;
		rewatch_passed: number;
		rewatch_recovery_rate: number | null;
		final_cross_count: number;
		final_cross_rate: number | null;
		choices: ChoiceStat[];
		by_work_area: WorkAreaMissStat[];
		final_cross_staff: FinalCrossStaffRow[];
		final_cross_staff_total: number;
		has_legacy_attempts: boolean;
	};
	type DropoffRow = {
		module_id: string;
		doc_id: string;
		module_title: string;
		segment_position: number;
		segment_title: string;
		stalled_count: number;
		active_count: number;
	};
	type CheckpointsResponse = {
		summary: CheckpointSummary;
		questions: QuestionInsightRow[];
		dropoffs: DropoffRow[];
	};

	let { modules, availableWorkAreas, onerror }: Props = $props();

	let subView = $state<SubView>("rollout");
	let range = $state<DateRange>("90d");
	let selectedWorkArea = $state("");
	let selectedModuleId = $state("");
	let minAttempts = $state<number>(5);
	let questionSort = $state<QuestionSort>("miss_rate");
	let distractorAttempt = $state<DistractorAttempt>("1");

	let rollout = $state<RolloutResponse | null>(null);
	let checkpoints = $state<CheckpointsResponse | null>(null);
	let loading = $state(false);
	let expandedQuestions = $state<Record<string, boolean>>({});
	let expandedCoaching = $state<Record<string, boolean>>({});

	let requestSeq = 0;

	const rangeOptions: { value: DateRange; label: string }[] = [
		{ value: "30d", label: "30d" },
		{ value: "90d", label: "90d" },
		{ value: "365d", label: "12m" },
		{ value: "all", label: "All" },
	];

	const minAttemptOptions: { value: number; label: string }[] = [
		{ value: 1, label: "All" },
		{ value: 5, label: "5+" },
		{ value: 10, label: "10+" },
	];

	const sortedQuestions = $derived.by(() => {
		const list = [...(checkpoints?.questions ?? [])];
		list.sort((a, b) => {
			if (questionSort === "final_cross") {
				return (
					b.final_cross_count - a.final_cross_count ||
					(b.attempt_1_miss_rate ?? 0) - (a.attempt_1_miss_rate ?? 0)
				);
			}
			if (questionSort === "lowest_recovery") {
				const ra = a.rewatch_attempts > 0 ? (a.rewatch_recovery_rate ?? 0) : 101;
				const rb = b.rewatch_attempts > 0 ? (b.rewatch_recovery_rate ?? 0) : 101;
				return ra - rb || b.rewatch_attempts - a.rewatch_attempts;
			}
			return (
				(b.attempt_1_miss_rate ?? 0) - (a.attempt_1_miss_rate ?? 0) ||
				b.attempt_1_miss_count - a.attempt_1_miss_count ||
				b.final_cross_count - a.final_cross_count
			);
		});
		return list;
	});

	const maxWeeklyCount = $derived(
		Math.max(1, ...(rollout?.weekly_completions ?? []).map((p) => p.count)),
	);
	const totalWeeklyCompletions = $derived(
		(rollout?.weekly_completions ?? []).reduce((sum, p) => sum + p.count, 0),
	);

	function fmtPct(value: number | null | undefined): string {
		if (value === null || value === undefined || !Number.isFinite(value)) return "—";
		return `${Math.round(value)}%`;
	}

	function fmtShortWhen(iso: string | null | undefined): string {
		if (!iso) return "—";
		return new Date(iso).toLocaleString("en-AU", {
			dateStyle: "short",
			timeStyle: "short",
		});
	}

	function fmtWeekLabel(ymd: string): string {
		const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd);
		if (!match) return ymd;
		const parsed = new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
		return parsed.toLocaleDateString("en-AU", { day: "2-digit", month: "short" });
	}

	function barWidth(part: number, total: number): string {
		if (total <= 0 || part <= 0) return "0%";
		return `${Math.max(2, Math.min(100, (part / total) * 100))}%`;
	}

	function missTone(rate: number | null): "critical" | "due-soon" | "warning" | "compliant" | "pending" {
		if (rate === null) return "pending";
		if (rate >= 50) return "critical";
		if (rate >= 30) return "due-soon";
		if (rate >= 15) return "warning";
		return "compliant";
	}

	function topWrongDistractorIndex(choices: ChoiceStat[], attempt: DistractorAttempt): number | null {
		let bestIdx: number | null = null;
		let bestCount = 0;
		for (let i = 0; i < choices.length; i += 1) {
			const c = choices[i];
			if (c.is_correct) continue;
			const count = attempt === "1" ? c.attempt_1_count : c.attempt_2_count;
			if (count > bestCount) {
				bestCount = count;
				bestIdx = i;
			}
		}
		return bestCount > 0 ? bestIdx : null;
	}

	function buildCommonParams(): URLSearchParams {
		const params = new URLSearchParams();
		params.set("range", range);
		if (selectedWorkArea) params.set("work_area", selectedWorkArea);
		if (selectedModuleId) params.set("module_id", selectedModuleId);
		return params;
	}

	async function loadActive(forceBoth = false) {
		const seq = ++requestSeq;
		loading = true;
		onerror("");
		try {
			const common = buildCommonParams();
			if (forceBoth || subView === "rollout") {
				const data = await api<RolloutResponse>(
					`/api/admin/insights/rollout?${common.toString()}`,
				);
				if (seq !== requestSeq) return;
				rollout = data;
			}
			if (forceBoth || subView === "checkpoints") {
				const cpParams = new URLSearchParams(common);
				cpParams.set("min_attempts", String(minAttempts));
				const data = await api<CheckpointsResponse>(
					`/api/admin/insights/checkpoints?${cpParams.toString()}`,
				);
				if (seq !== requestSeq) return;
				checkpoints = data;
			}
		} catch (err) {
			if (seq !== requestSeq) return;
			onerror(err instanceof Error ? err.message : "Could not load insights");
		} finally {
			if (seq === requestSeq) loading = false;
		}
	}

	function toggleQuestion(id: string) {
		expandedQuestions = { ...expandedQuestions, [id]: !expandedQuestions[id] };
	}

	function toggleCoaching(id: string) {
		expandedCoaching = { ...expandedCoaching, [id]: !expandedCoaching[id] };
	}

	function drillToModuleCheckpoints(moduleId: string) {
		selectedModuleId = moduleId;
		subView = "checkpoints";
		void loadActive();
	}

	function changeSubView(next: SubView) {
		if (subView === next) return;
		subView = next;
		void loadActive();
	}

	function changeRange(next: DateRange) {
		if (range === next) return;
		range = next;
		void loadActive(true);
	}

	function changeMinAttempts(next: number) {
		if (minAttempts === next) return;
		minAttempts = next;
		void loadActive();
	}

	onMount(() => {
		void loadActive(true);
	});
</script>

<div class="space-y-5">
	<!-- Shared Filter Bar -->
	<section class="card-surface space-y-3 border-border p-4">
		<div class="flex flex-wrap items-end gap-3">
			<div>
				<span class="mb-1 block text-[12px] font-semibold text-ink">Date Range</span>
				<div class="inline-flex rounded-md border border-border bg-surface-alt p-0.5">
					{#each rangeOptions as opt}
						<button
							type="button"
							onclick={() => changeRange(opt.value)}
							class={`btn h-[34px] px-3 text-[12px] ${
								range === opt.value
									? "border border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
									: "border border-transparent bg-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							{opt.label}
						</button>
					{/each}
				</div>
			</div>

			<div class="min-w-[180px] flex-1">
				<label for="insights-area" class="mb-1 block text-[12px] font-semibold text-ink">
					Work Area
				</label>
				<select
					id="insights-area"
					bind:value={selectedWorkArea}
					onchange={() => void loadActive(true)}
					class="field-input h-[38px] text-[13px]"
				>
					<option value="">All work areas</option>
					{#each availableWorkAreas as area}
						<option value={area}>{area}</option>
					{/each}
				</select>
			</div>

			<div class="min-w-[220px] flex-[1.4]">
				<label for="insights-module" class="mb-1 block text-[12px] font-semibold text-ink">
					Module
				</label>
				<select
					id="insights-module"
					bind:value={selectedModuleId}
					onchange={() => void loadActive(true)}
					class="field-input h-[38px] text-[13px]"
				>
					<option value="">All modules</option>
					{#each modules as mod}
						<option value={mod.id}>{mod.doc_id} · {mod.title}</option>
					{/each}
				</select>
			</div>

			<button
				type="button"
				disabled={loading}
				onclick={() => void loadActive(true)}
				class="btn btn-secondary h-[38px] px-3.5 text-[12px]"
			>
				<RefreshCw
					class={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`}
					strokeWidth={2}
					aria-hidden="true"
				/>
				<span>Refresh</span>
			</button>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-3 border-t border-border-subtle pt-3">
			<div class="inline-flex rounded-md border border-border bg-surface-alt p-0.5">
				<button
					type="button"
					onclick={() => changeSubView("rollout")}
					class={`btn h-[34px] px-3.5 text-[12px] ${
						subView === "rollout"
							? "border border-navy-tint-border bg-surface font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
							: "border border-transparent bg-transparent text-ink-secondary hover:text-ink"
					}`}
				>
					<TrendingUp class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
					<span>Rollout &amp; Status</span>
				</button>
				<button
					type="button"
					onclick={() => changeSubView("checkpoints")}
					class={`btn h-[34px] px-3.5 text-[12px] ${
						subView === "checkpoints"
							? "border border-navy-tint-border bg-surface font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
							: "border border-transparent bg-transparent text-ink-secondary hover:text-ink"
					}`}
				>
					<Target class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
					<span>Checkpoint Insights</span>
				</button>
			</div>

			{#if rollout?.meta}
				<p class="flex items-center gap-1.5 text-[12px] text-ink-muted tabular-nums">
					<Users class="h-3.5 w-3.5 shrink-0" strokeWidth={2} aria-hidden="true" />
					<span>
						Based on {rollout.meta.known_staff_count} known staff · {rollout.meta.swp_cached_staff_count} with SWP cache{#if rollout.meta.last_swp_sync_at} (updated {fmtShortWhen(rollout.meta.last_swp_sync_at)}){/if}
					</span>
				</p>
			{/if}
		</div>
	</section>

	{#if subView === "rollout"}
		{#if loading && !rollout}
			<div class="card-surface flex items-center gap-2.5 border-border p-6 text-[13px] text-ink-secondary">
				<Loader2 class="h-4 w-4 animate-spin text-navy" strokeWidth={2} aria-hidden="true" />
				<span>Loading rollout insights…</span>
			</div>
		{:else if rollout}
			<!-- 6-Card KPI Strip -->
			<section class="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-6">
				<div class="card-surface border-border p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-ink-muted">
						Completions
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-navy tabular-nums">
						{rollout.summary.completions_in_range}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary tabular-nums">
						{#if rollout.summary.first_pass_rate !== null}
							First-pass {fmtPct(rollout.summary.first_pass_rate)}
						{:else}
							No gated completions
						{/if}
					</p>
				</div>

				<div class="card-surface border-compliant-border bg-compliant-bg/30 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-compliant">
						Current
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-compliant tabular-nums">
						{rollout.summary.current}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary">Up to date</p>
				</div>

				<div class="card-surface border-info-border bg-info-bg/35 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-info">
						In Progress
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-info tabular-nums">
						{rollout.summary.in_progress}
					</p>
					<p
						class={`mt-2 text-[11px] tabular-nums ${
							rollout.summary.stalled_7d > 0 ? "font-semibold text-warning" : "text-ink-secondary"
						}`}
					>
						{rollout.summary.stalled_7d} stalled &gt;7d
					</p>
				</div>

				<div class="card-surface border-border p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-pending">
						To Be Done
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-ink tabular-nums">
						{rollout.summary.to_be_done}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary">Not started</p>
				</div>

				<div class="card-surface border-due-soon-border bg-due-soon-bg/40 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-due-soon">
						Due Soon
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-due-soon tabular-nums">
						{rollout.summary.due_soon}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary">Within 30 days</p>
				</div>

				<div class="card-surface border-critical-border bg-critical-bg/40 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-critical">
						Overdue
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-critical tabular-nums">
						{rollout.summary.overdue}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary tabular-nums">
						{rollout.summary.open_exceptions} open {rollout.summary.open_exceptions === 1 ? "exception" : "exceptions"}
					</p>
				</div>
			</section>

			<!-- 12-Week Completions Cadence -->
			<section class="card-surface border-border p-5">
				<div class="flex flex-wrap items-baseline justify-between gap-2">
					<div>
						<h2 class="font-display text-[15px] font-semibold text-ink">
							12-Week Completion Cadence
						</h2>
						<p class="mt-0.5 text-[12px] text-ink-secondary">
							Weekly completions across the last 12 weeks (AEST).
						</p>
					</div>
					<span class="font-mono text-[12px] font-semibold text-navy tabular-nums">
						{totalWeeklyCompletions} total
					</span>
				</div>

				{#if totalWeeklyCompletions === 0}
					<p class="mt-4 rounded-md border border-border-subtle bg-canvas px-4 py-5 text-center text-[13px] text-ink-muted">
						No completions recorded in the last 12 weeks for the current filters.
					</p>
				{:else}
					<div class="mt-5 grid grid-cols-12 items-end gap-1.5 sm:gap-2">
						{#each rollout.weekly_completions as point}
							{@const heightPct = point.count > 0 ? Math.max(8, Math.round((point.count / maxWeeklyCount) * 100)) : 2}
							<div class="flex min-w-0 flex-col items-center gap-1.5">
								<span class="text-[11px] font-semibold text-ink-secondary tabular-nums">
									{point.count > 0 ? point.count : ""}
								</span>
								<div class="flex h-28 w-full items-end rounded bg-surface-alt/70 p-0.5">
									<div
										class={`w-full rounded-sm transition-all duration-200 ${
											point.count > 0 ? "bg-navy" : "bg-border-subtle"
										}`}
										style={`height: ${heightPct}%`}
										title={`Week of ${point.week_start}: ${point.count}`}
									></div>
								</div>
								<span class="truncate text-[10px] text-ink-muted tabular-nums">
									{fmtWeekLabel(point.week_start)}
								</span>
							</div>
						{/each}
					</div>
				{/if}
			</section>

			<!-- Rollout by Module -->
			<section class="overflow-hidden rounded-lg border border-border bg-surface">
				<div class="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-alt px-4 py-3">
					<h2 class="font-display text-[15px] font-semibold text-ink">Rollout by Module</h2>
					<div class="flex flex-wrap items-center gap-3 text-[11px] text-ink-secondary">
						<span class="inline-flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-compliant"></span>Current</span>
						<span class="inline-flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-info-accent"></span>In Progress</span>
						<span class="inline-flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-due-soon-accent"></span>Due Soon</span>
						<span class="inline-flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-critical-solid"></span>Overdue</span>
						<span class="inline-flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-border"></span>To Be Done</span>
					</div>
				</div>

				{#if rollout.by_module.length === 0}
					<p class="px-4 py-6 text-[13px] text-ink-muted">No visible modules match the current filters.</p>
				{:else}
					<div class="overflow-x-auto">
						<table class="w-full border-collapse text-left">
							<thead>
								<tr class="border-b border-border bg-surface-alt/60 text-[12px] font-semibold text-ink-secondary">
									<th class="px-4 py-2.5">Module</th>
									<th class="px-4 py-2.5">Allocation</th>
									<th class="min-w-[200px] px-4 py-2.5">Status Mix</th>
									<th class="px-4 py-2.5 text-right">Done</th>
									<th class="px-4 py-2.5 text-right">1st-Pass</th>
									<th class="px-4 py-2.5">Last Activity</th>
									<th class="px-4 py-2.5 text-right">Inspect</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-border-subtle text-[13px]">
								{#each rollout.by_module as row, idx (row.module_id)}
									{@const total = row.assigned_staff}
									<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"} hover:bg-navy-tint/60`}>
										<td class="px-4 py-2.5">
											<p class="font-medium text-ink">{row.title}</p>
											<p class="font-mono text-[11px] text-navy">{row.doc_id}</p>
										</td>
										<td class="px-4 py-2.5 text-[12px] text-ink-secondary">
											{row.allocation_label}
										</td>
										<td class="px-4 py-2.5">
											<div class="flex h-2.5 w-full overflow-hidden rounded-full bg-surface-alt">
												{#if row.current > 0}
													<div class="bg-compliant" style={`width: ${barWidth(row.current, total)}`} title={`Current: ${row.current}`}></div>
												{/if}
												{#if row.in_progress > 0}
													<div class="bg-info-accent" style={`width: ${barWidth(row.in_progress, total)}`} title={`In Progress: ${row.in_progress}`}></div>
												{/if}
												{#if row.due_soon > 0}
													<div class="bg-due-soon-accent" style={`width: ${barWidth(row.due_soon, total)}`} title={`Due Soon: ${row.due_soon}`}></div>
												{/if}
												{#if row.overdue > 0}
													<div class="bg-critical-solid" style={`width: ${barWidth(row.overdue, total)}`} title={`Overdue: ${row.overdue}`}></div>
												{/if}
												{#if row.to_be_done > 0}
													<div class="bg-border" style={`width: ${barWidth(row.to_be_done, total)}`} title={`To Be Done: ${row.to_be_done}`}></div>
												{/if}
											</div>
											<p class="mt-1 text-[11px] text-ink-muted tabular-nums">
												{row.current} cur · {row.in_progress} prog{#if row.stalled_7d > 0} ({row.stalled_7d} stalled){/if} · {row.due_soon} soon · {row.overdue} over · {row.to_be_done} tbd
											</p>
										</td>
										<td class="whitespace-nowrap px-4 py-2.5 text-right font-mono font-medium text-ink tabular-nums">
											{row.completions_in_range}
										</td>
										<td class="whitespace-nowrap px-4 py-2.5 text-right font-mono text-[12px] text-ink-secondary tabular-nums">
											{fmtPct(row.first_pass_rate)}
										</td>
										<td class="whitespace-nowrap px-4 py-2.5 text-[12px] text-ink-muted tabular-nums">
											{fmtShortWhen(row.last_activity_at)}
										</td>
										<td class="whitespace-nowrap px-4 py-2.5 text-right">
											<button
												type="button"
												onclick={() => drillToModuleCheckpoints(row.module_id)}
												class="btn btn-secondary h-[30px] px-2.5 text-[11px]"
											>
												Checkpoints
											</button>
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			</section>

			<!-- Rollout by Work Area -->
			<section class="overflow-hidden rounded-lg border border-border bg-surface">
				<div class="border-b border-border bg-surface-alt px-4 py-3">
					<h2 class="font-display text-[15px] font-semibold text-ink">Rollout by Work Area</h2>
				</div>

				{#if rollout.by_work_area.length === 0}
					<p class="px-4 py-6 text-[13px] text-ink-muted">No cached staff records match the current filters.</p>
				{:else}
					<div class="overflow-x-auto">
						<table class="w-full border-collapse text-left">
							<thead>
								<tr class="border-b border-border bg-surface-alt/60 text-[12px] font-semibold text-ink-secondary">
									<th class="px-4 py-2.5">Work Area</th>
									<th class="px-4 py-2.5 text-right">Staff</th>
									<th class="px-4 py-2.5 text-right">Current</th>
									<th class="px-4 py-2.5 text-right">In Progress</th>
									<th class="px-4 py-2.5 text-right">To Be Done</th>
									<th class="px-4 py-2.5 text-right">Due Soon</th>
									<th class="px-4 py-2.5 text-right">Overdue</th>
									<th class="min-w-[140px] px-4 py-2.5">Compliance</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-border-subtle text-[13px]">
								{#each rollout.by_work_area as area, idx (area.work_area)}
									<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"} hover:bg-navy-tint/60`}>
										<td class="px-4 py-2.5 font-medium text-ink">{area.work_area}</td>
										<td class="px-4 py-2.5 text-right font-mono text-ink-secondary tabular-nums">{area.staff_count}</td>
										<td class="px-4 py-2.5 text-right font-mono text-compliant tabular-nums">{area.current}</td>
										<td class="px-4 py-2.5 text-right font-mono text-info tabular-nums">
											{area.in_progress}{#if area.stalled_7d > 0} <span class="text-[11px] text-warning">({area.stalled_7d})</span>{/if}
										</td>
										<td class="px-4 py-2.5 text-right font-mono text-ink-secondary tabular-nums">{area.to_be_done}</td>
										<td class="px-4 py-2.5 text-right font-mono text-due-soon tabular-nums">{area.due_soon}</td>
										<td class="px-4 py-2.5 text-right font-mono font-semibold text-critical tabular-nums">{area.overdue}</td>
										<td class="px-4 py-2.5">
											<div class="flex items-center gap-2">
												<div class="h-2 flex-1 overflow-hidden rounded-full bg-surface-alt">
													<div
														class="h-full bg-compliant"
														style={`width: ${area.compliance_rate !== null ? Math.max(0, Math.min(100, area.compliance_rate)) : 0}%`}
													></div>
												</div>
												<span class="w-9 text-right font-mono text-[12px] font-medium text-ink tabular-nums">
													{fmtPct(area.compliance_rate)}
												</span>
											</div>
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			</section>
		{/if}
	{:else}
		<!-- Checkpoint Insights Sub-View -->
		{#if loading && !checkpoints}
			<div class="card-surface flex items-center gap-2.5 border-border p-6 text-[13px] text-ink-secondary">
				<Loader2 class="h-4 w-4 animate-spin text-navy" strokeWidth={2} aria-hidden="true" />
				<span>Loading checkpoint insights…</span>
			</div>
		{:else if checkpoints}
			<!-- 4-Card Summary Strip -->
			<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
				<div class="card-surface border-border p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-ink-muted">
						Attempt 1 Miss Rate
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-navy tabular-nums">
						{fmtPct(checkpoints.summary.attempt_1_miss_rate)}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary tabular-nums">
						{checkpoints.summary.attempt_1_miss_count} of {checkpoints.summary.attempt_1_total} answers missed
					</p>
				</div>

				<div class="card-surface border-compliant-border bg-compliant-bg/30 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-compliant">
						Rewatch Recovery
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-compliant tabular-nums">
						{fmtPct(checkpoints.summary.rewatch_recovery_rate)}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary tabular-nums">
						{checkpoints.summary.rewatch_passed} of {checkpoints.summary.rewatch_attempts} passed on retry · low = unclear training
					</p>
				</div>

				<div class="card-surface border-critical-border bg-critical-bg/40 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-critical">
						Final Crosses
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-critical tabular-nums">
						{checkpoints.summary.final_cross_count}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary">
						Failed after segment rewatch
					</p>
				</div>

				<div class="card-surface border-warning-border bg-warning-bg/45 p-4">
					<p class="text-[11px] font-semibold uppercase tracking-[0.05em] text-warning">
						Checkpoint Stalls
					</p>
					<p class="mt-1 font-display text-[26px] font-bold leading-none text-warning tabular-nums">
						{checkpoints.summary.stalled_at_checkpoint_count}
					</p>
					<p class="mt-2 text-[11px] text-ink-secondary">
						Paused &gt;7 days mid-module
					</p>
				</div>
			</section>

			<!-- Controls Bar -->
			<section class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface px-4 py-3">
				<div class="flex flex-wrap items-center gap-3">
					<div class="flex items-center gap-2">
						<span class="text-[12px] font-semibold text-ink-secondary">Min attempts:</span>
						<div class="inline-flex rounded-md border border-border bg-surface-alt p-0.5">
							{#each minAttemptOptions as opt}
								<button
									type="button"
									onclick={() => changeMinAttempts(opt.value)}
									class={`btn h-[30px] px-2.5 text-[12px] ${
										minAttempts === opt.value
											? "border border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
											: "border border-transparent bg-transparent text-ink-secondary hover:text-ink"
									}`}
								>
									{opt.label}
								</button>
							{/each}
						</div>
					</div>

					<div class="flex items-center gap-2">
						<span class="text-[12px] font-semibold text-ink-secondary">Distractors:</span>
						<div class="inline-flex rounded-md border border-border bg-surface-alt p-0.5">
							<button
								type="button"
								onclick={() => (distractorAttempt = "1")}
								class={`btn h-[30px] px-2.5 text-[12px] ${
									distractorAttempt === "1"
										? "border border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
										: "border border-transparent bg-transparent text-ink-secondary hover:text-ink"
								}`}
							>
								Attempt 1
							</button>
							<button
								type="button"
								onclick={() => (distractorAttempt = "2")}
								class={`btn h-[30px] px-2.5 text-[12px] ${
									distractorAttempt === "2"
										? "border border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
										: "border border-transparent bg-transparent text-ink-secondary hover:text-ink"
								}`}
							>
								Attempt 2
							</button>
						</div>
					</div>
				</div>

				<div class="flex items-center gap-2">
					<label for="insights-sort" class="text-[12px] font-semibold text-ink-secondary">
						Sort:
					</label>
					<select
						id="insights-sort"
						bind:value={questionSort}
						class="field-input h-[34px] w-auto text-[12px]"
					>
						<option value="miss_rate">Attempt 1 Miss %</option>
						<option value="final_cross">Final Crosses</option>
						<option value="lowest_recovery">Lowest Recovery</option>
					</select>
				</div>
			</section>

			<!-- Top Misunderstood Questions -->
			<section class="overflow-hidden rounded-lg border border-border bg-surface">
				<div class="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-alt px-4 py-3">
					<h2 class="font-display text-[15px] font-semibold text-ink">
						Top Misunderstood Questions
					</h2>
					<span class="text-[12px] text-ink-muted tabular-nums">
						{sortedQuestions.length} {sortedQuestions.length === 1 ? "question" : "questions"}
					</span>
				</div>

				{#if sortedQuestions.length === 0}
					<p class="px-4 py-6 text-[13px] text-ink-muted">
						No checkpoint questions meet the current filters (try lowering <strong>Min attempts</strong> to <strong>All</strong>).
					</p>
				{:else}
					<div class="divide-y divide-border-subtle">
						{#each sortedQuestions as q (q.question_id)}
							{@const isOpen = Boolean(expandedQuestions[q.question_id])}
							{@const coachingOpen = Boolean(expandedCoaching[q.question_id])}
							{@const topWrongIdx = topWrongDistractorIndex(q.choices, distractorAttempt)}
							<div class={isOpen ? "bg-canvas/70" : "bg-surface"}>
								<button
									type="button"
									onclick={() => toggleQuestion(q.question_id)}
									class="flex w-full items-start justify-between gap-4 px-4 py-3.5 text-left transition-colors hover:bg-navy-tint/40"
								>
									<div class="flex min-w-0 items-start gap-2.5">
										{#if isOpen}
											<ChevronDown class="mt-0.5 h-4 w-4 shrink-0 text-navy" strokeWidth={2} aria-hidden="true" />
										{:else}
											<ChevronRight class="mt-0.5 h-4 w-4 shrink-0 text-ink-muted" strokeWidth={2} aria-hidden="true" />
										{/if}
										<div class="min-w-0">
											<div class="flex flex-wrap items-center gap-2 text-[11px]">
												<span class="font-mono font-semibold text-navy">{q.doc_id}</span>
												<span class="text-ink-muted">·</span>
												<span class="text-ink-secondary">
													Checkpoint {q.segment_position + 1}: {q.segment_title}
												</span>
												{#if q.is_multi_select}
													<span class="rounded-full border border-navy-tint-border bg-navy-tint px-2 py-0.5 text-[10px] font-semibold text-navy">
														Multi-select
													</span>
												{/if}
												{#if q.has_legacy_attempts}
													<span class="rounded-full border border-warning-border bg-warning-bg px-2 py-0.5 text-[10px] font-semibold text-warning">
														Pre-snapshot data
													</span>
												{/if}
											</div>
											<p class="mt-1 text-[14px] font-medium text-ink">
												{q.prompt}
											</p>
										</div>
									</div>

									<div class="flex shrink-0 items-center gap-4 text-right tabular-nums">
										<div>
											<StatusBadge
												tone={missTone(q.attempt_1_miss_rate)}
												label={`${fmtPct(q.attempt_1_miss_rate)} miss`}
											/>
											<p class="mt-1 text-[11px] text-ink-muted">
												{q.attempt_1_miss_count}/{q.attempt_1_total}
											</p>
										</div>
										<div class="hidden w-[74px] sm:block">
											<p class="text-[12px] font-semibold text-ink">
												{fmtPct(q.rewatch_recovery_rate)}
											</p>
											<p class="text-[11px] text-ink-muted">recovery</p>
										</div>
										<div class="hidden w-[62px] sm:block">
											<p
												class={`text-[12px] font-semibold ${
													q.final_cross_count > 0 ? "text-critical" : "text-ink-muted"
												}`}
											>
												{q.final_cross_count}
											</p>
											<p class="text-[11px] text-ink-muted">crosses</p>
										</div>
									</div>
								</button>

								{#if isOpen}
									<div class="space-y-4 border-t border-border-subtle bg-canvas px-4 py-4 sm:pl-10">
										{#if q.has_legacy_attempts}
											<p class="flex items-center gap-1.5 rounded-md border border-warning-border bg-warning-bg px-3 py-2 text-[12px] text-warning">
												<AlertTriangle class="h-3.5 w-3.5 shrink-0" strokeWidth={2} aria-hidden="true" />
												<span>Includes attempts recorded before choice snapshots.</span>
											</p>
										{/if}

										<div class="grid grid-cols-1 gap-4 lg:grid-cols-[1.4fr_1fr]">
											<!-- Choice Distractor Breakdown -->
											<div class="rounded-md border border-border-subtle bg-surface p-3.5">
												<div class="mb-2.5 flex items-center justify-between gap-2">
													<h3 class="text-[12px] font-semibold uppercase tracking-[0.04em] text-ink-secondary">
														Answer Distribution (Attempt {distractorAttempt})
													</h3>
													<span class="text-[11px] text-ink-muted tabular-nums">
														n = {distractorAttempt === "1" ? q.attempt_1_total : q.attempt_2_total}
													</span>
												</div>

												<div class="space-y-2.5">
													{#each q.choices as choice, cIdx}
														{@const count = distractorAttempt === "1" ? choice.attempt_1_count : choice.attempt_2_count}
														{@const pct = distractorAttempt === "1" ? choice.attempt_1_rate : choice.attempt_2_rate}
														{@const isTopWrong = cIdx === topWrongIdx}
														<div>
															<div class="mb-1 flex items-center justify-between gap-2 text-[12px]">
																<span class="flex min-w-0 items-center gap-1.5 text-ink">
																	<span class="truncate">{choice.text}</span>
																	{#if choice.is_correct}
																		<span class="shrink-0 rounded bg-compliant-bg px-1.5 py-0.5 text-[10px] font-semibold text-compliant">
																			Correct
																		</span>
																	{:else if isTopWrong}
																		<span class="shrink-0 rounded bg-critical-bg px-1.5 py-0.5 text-[10px] font-semibold text-critical">
																			Top wrong
																		</span>
																	{/if}
																</span>
																<span class="shrink-0 font-mono text-[11px] text-ink-secondary tabular-nums">
																	{count} ({fmtPct(pct)})
																</span>
															</div>
															<div class="h-2 w-full overflow-hidden rounded-full bg-surface-alt">
																<div
																	class={`h-full ${
																		choice.is_correct
																			? "bg-compliant"
																			: isTopWrong
																				? "bg-critical-solid"
																				: "bg-border"
																	}`}
																	style={`width: ${pct !== null ? Math.max(0, Math.min(100, pct)) : 0}%`}
																></div>
															</div>
														</div>
													{/each}
												</div>
											</div>

											<!-- Work Area Pattern -->
											<div class="rounded-md border border-border-subtle bg-surface p-3.5">
												<h3 class="mb-2.5 text-[12px] font-semibold uppercase tracking-[0.04em] text-ink-secondary">
													Miss Rate by Work Area (Attempt 1)
												</h3>
												{#if q.by_work_area.length === 0}
													<p class="text-[12px] text-ink-muted">No work area data.</p>
												{:else}
													<div class="space-y-2.5">
														{#each q.by_work_area as area}
															<div>
																<div class="mb-1 flex items-center justify-between gap-2 text-[12px]">
																	<span class="text-ink">{area.work_area}</span>
																	<span class="font-mono text-[11px] text-ink-secondary tabular-nums">
																		{area.miss_count}/{area.attempts} ({fmtPct(area.miss_rate)})
																	</span>
																</div>
																<div class="h-2 w-full overflow-hidden rounded-full bg-surface-alt">
																	<div
																		class={`h-full ${
																			(area.miss_rate ?? 0) >= 50
																				? "bg-critical-solid"
																				: (area.miss_rate ?? 0) >= 30
																					? "bg-due-soon-accent"
																					: "bg-info-accent"
																		}`}
																		style={`width: ${area.miss_rate !== null ? Math.max(0, Math.min(100, area.miss_rate)) : 0}%`}
																	></div>
																</div>
															</div>
														{/each}
													</div>
												{/if}
											</div>
										</div>

										<!-- Coaching Follow-Up (Collapsed by default) -->
										{#if q.final_cross_staff.length > 0}
											<div class="rounded-md border border-border-subtle bg-surface">
												<button
													type="button"
													onclick={() => toggleCoaching(q.question_id)}
													class="flex w-full items-center justify-between gap-2 px-3.5 py-2.5 text-left text-[12px] font-semibold text-ink hover:bg-surface-alt"
												>
													<span>
														Coaching follow-up ({q.final_cross_staff_total} final {q.final_cross_staff_total === 1 ? "cross" : "crosses"})
													</span>
													{#if coachingOpen}
														<ChevronDown class="h-4 w-4 text-ink-muted" strokeWidth={2} aria-hidden="true" />
													{:else}
														<ChevronRight class="h-4 w-4 text-ink-muted" strokeWidth={2} aria-hidden="true" />
													{/if}
												</button>
												{#if coachingOpen}
													<div class="border-t border-border-subtle">
														<div class="overflow-x-auto">
															<table class="w-full border-collapse text-left text-[12px]">
																<thead>
																	<tr class="border-b border-border-subtle bg-surface-alt/60 font-semibold text-ink-secondary">
																		<th class="px-3.5 py-2">Staff</th>
																		<th class="px-3.5 py-2">Work Area</th>
																		<th class="px-3.5 py-2">Date</th>
																		<th class="px-3.5 py-2">Chosen Answer</th>
																	</tr>
																</thead>
																<tbody class="divide-y divide-border-subtle">
																	{#each q.final_cross_staff as staff}
																		<tr>
																			<td class="px-3.5 py-2">
																				<span class="font-medium text-ink">{staff.staff_name || staff.staff_id}</span>
																				<span class="ml-1 font-mono text-[11px] text-ink-muted">{staff.staff_id}</span>
																			</td>
																			<td class="px-3.5 py-2 text-ink-secondary">{staff.work_area}</td>
																			<td class="whitespace-nowrap px-3.5 py-2 text-ink-muted tabular-nums">
																				{fmtShortWhen(staff.attempted_at)}
																			</td>
																			<td class="px-3.5 py-2 text-critical">{staff.chosen_text}</td>
																		</tr>
																	{/each}
																</tbody>
															</table>
														</div>
														{#if q.final_cross_staff_total > q.final_cross_staff.length}
															<p class="border-t border-border-subtle bg-surface-alt/50 px-3.5 py-1.5 text-[11px] text-ink-muted tabular-nums">
																Showing most recent {q.final_cross_staff.length} of {q.final_cross_staff_total} final crosses.
															</p>
														{/if}
													</div>
												{/if}
											</div>
										{/if}
									</div>
								{/if}
							</div>
						{/each}
					</div>
				{/if}
			</section>

			<!-- Stalled Checkpoints Card -->
			<section class="overflow-hidden rounded-lg border border-border bg-surface">
				<div class="border-b border-border bg-surface-alt px-4 py-3">
					<h2 class="font-display text-[15px] font-semibold text-ink">
						Stalled Checkpoints (&gt;7 days)
					</h2>
				</div>
				{#if checkpoints.dropoffs.length === 0}
					<p class="px-4 py-5 text-[13px] text-ink-muted">
						No learners are currently stalled at a checkpoint.
					</p>
				{:else}
					<div class="overflow-x-auto">
						<table class="w-full border-collapse text-left text-[13px]">
							<thead>
								<tr class="border-b border-border bg-surface-alt/60 text-[12px] font-semibold text-ink-secondary">
									<th class="px-4 py-2.5">Module</th>
									<th class="px-4 py-2.5">Checkpoint</th>
									<th class="px-4 py-2.5 text-right">Stalled (&gt;7d)</th>
									<th class="px-4 py-2.5 text-right">Active (&le;7d)</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-border-subtle">
								{#each checkpoints.dropoffs as row, idx (`${row.module_id}-${row.segment_position}`)}
									<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"}`}>
										<td class="px-4 py-2.5">
											<span class="font-medium text-ink">{row.module_title}</span>
											<span class="ml-1.5 font-mono text-[11px] text-navy">{row.doc_id}</span>
										</td>
										<td class="px-4 py-2.5 text-ink-secondary">
											Checkpoint {row.segment_position + 1}: {row.segment_title}
										</td>
										<td class="px-4 py-2.5 text-right font-mono font-semibold text-warning tabular-nums">
											{row.stalled_count}
										</td>
										<td class="px-4 py-2.5 text-right font-mono text-ink-secondary tabular-nums">
											{row.active_count}
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			</section>
		{/if}
	{/if}
</div>
