<script lang="ts">
	import { onMount } from "svelte";
	import { BookOpen, RefreshCw } from "lucide-svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { formatCount, formatTime } from "$lib/player";
	import { loadStaff, type StaffSession } from "$lib/staff";

	type ModuleItem = {
		id: string;
		doc_id: string;
		title: string;
		work_areas: string[];
		last_completed_at: string | null;
		in_progress: boolean;
		position_seconds: number;
		completed_segments?: number;
		segment_count?: number;
	};
	type ModuleList = {
		staff_id: string;
		work_area: string;
		work_areas: string[];
		modules: ModuleItem[];
	};

	const PAGE_SIZE = 24;

	let staff = $state<StaffSession | null>(null);
	let data = $state<ModuleList | null>(null);
	let filter = $state("");
	let pageIndex = $state(0);
	let loading = $state(true);
	let error = $state("");

	const allModules = $derived(data?.modules ?? []);
	const totalPages = $derived(Math.max(1, Math.ceil(allModules.length / PAGE_SIZE)));
	const visibleModules = $derived(
		allModules.slice(pageIndex * PAGE_SIZE, (pageIndex + 1) * PAGE_SIZE),
	);
	const counts = $derived.by(() => {
		const list = allModules;
		return {
			total: list.length,
			inProgress: list.filter((m) => m.in_progress).length,
			completed: list.filter((m) => !m.in_progress && m.last_completed_at).length,
		};
	});

	function progressPercent(item: ModuleItem): number {
		if (!item.in_progress && item.last_completed_at) return 100;
		if (!item.in_progress) return 0;
		if (item.segment_count && item.segment_count > 0) {
			return Math.max(
				8,
				Math.min(95, Math.round(((item.completed_segments ?? 0) / item.segment_count) * 100)),
			);
		}
		return 15;
	}

	async function load(area = filter) {
		if (!staff) return;
		loading = true;
		error = "";
		pageIndex = 0;
		try {
			const query = new URLSearchParams({ staff_id: staff.staff_id });
			if (area) query.set("work_area", area);
			data = await api<ModuleList>(`/api/modules?${query.toString()}`);
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not load modules";
		} finally {
			loading = false;
		}
	}

	onMount(() => {
		staff = loadStaff();
		if (!staff) {
			window.location.href = "/";
			return;
		}
		void load("");
	});

	function formatShortDate(iso: string) {
		return new Date(iso).toLocaleDateString("en-AU", {
			day: "2-digit",
			month: "short",
			year: "numeric",
		});
	}
</script>

{#if staff}
	<div class="space-y-5">
		<!-- 3-Column Summary Strip -->
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-3 sm:gap-4">
			<div class="card-surface min-w-0 p-3.5 sm:p-4">
				<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
					Available
				</p>
				<p class="mt-0.5 font-display text-[24px] font-bold text-ink tabular-nums">
					{formatCount(counts.total)}
				</p>
			</div>
			<div class="card-surface min-w-0 p-3.5 sm:p-4">
				<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
					In Progress
				</p>
				<p class="mt-0.5 font-display text-[24px] font-bold text-info tabular-nums">
					{formatCount(counts.inProgress)}
				</p>
			</div>
			<div class="card-surface min-w-0 p-3.5 sm:p-4">
				<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
					Completed
				</p>
				<p class="mt-0.5 font-display text-[24px] font-bold text-compliant tabular-nums">
					{formatCount(counts.completed)}
				</p>
			</div>
		</div>

		<!-- Filter Row -->
		<div class="flex flex-wrap items-end justify-between gap-3">
			<div class="w-full sm:max-w-md">
				<label
					for="area"
					class="mb-1.5 block text-[12px] font-semibold tracking-[0.02em] text-ink"
				>
					Work Area
				</label>
				<select
					id="area"
					bind:value={filter}
					onchange={() => void load(filter)}
					class="field-input h-[44px] text-[14px]"
				>
					<option value="">All my modules</option>
					{#each data?.work_areas ?? [] as area}
						<option value={area}>{area}</option>
					{/each}
				</select>
			</div>
		</div>

		{#if error}
			<div
				role="alert"
				class="card-surface flex flex-wrap items-center justify-between gap-4 border-critical-border bg-critical-bg p-5"
			>
				<div>
					<p class="text-[15px] font-semibold text-critical">Unable to load training modules</p>
					<p class="mt-0.5 text-[13px] text-ink-secondary">{error}</p>
				</div>
				<button
					type="button"
					onclick={() => void load(filter)}
					class="btn btn-secondary h-[44px] px-4 text-[14px]"
				>
					<RefreshCw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
					<span>Retry</span>
				</button>
			</div>
		{:else if loading && !data}
			<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each [1, 2, 3] as _}
					<div class="card-surface flex h-52 flex-col justify-between p-5">
						<div class="space-y-3">
							<div class="flex justify-between">
								<div class="skeleton h-5 w-24 rounded-full"></div>
								<div class="skeleton h-4 w-20"></div>
							</div>
							<div class="skeleton h-5 w-4/5"></div>
							<div class="skeleton h-4 w-1/2"></div>
						</div>
						<div class="space-y-3">
							<div class="skeleton h-1.5 w-full rounded-full"></div>
							<div class="skeleton h-[44px] w-full"></div>
						</div>
					</div>
				{/each}
			</div>
		{:else if data && data.modules.length === 0}
			<div class="card-surface flex flex-wrap items-center justify-between gap-4 p-6">
				<div class="flex items-center gap-3">
					<BookOpen class="h-6 w-6 shrink-0 text-ink-muted" strokeWidth={1.75} aria-hidden="true" />
					<div>
						<p class="text-[16px] font-semibold text-ink">No modules for this work area</p>
						<p class="text-[14px] text-ink-secondary">
							Switch back to all modules to view training assigned to your profile.
						</p>
					</div>
				</div>
				{#if filter}
					<button
						type="button"
						onclick={() => {
							filter = "";
							void load("");
						}}
						class="btn btn-secondary h-[44px] px-4 text-[14px]"
					>
						Show All Modules
					</button>
				{/if}
			</div>
		{:else}
			<ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each visibleModules as item}
					{@const pct = progressPercent(item)}
					<li class="card-surface flex min-w-0 flex-col justify-between gap-4 p-4 sm:p-5 shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
						<div class="min-w-0 space-y-2.5">
							<div class="flex flex-wrap items-start justify-between gap-2">
								{#if item.in_progress}
									<StatusBadge tone="info" label="In Progress" />
								{:else if item.last_completed_at}
									<StatusBadge tone="compliant" label="Completed" />
								{:else}
									<StatusBadge tone="pending" label="Not Started" />
								{/if}
								<span class="min-w-0 font-mono text-[12px] text-ink-muted tabular-nums [overflow-wrap:anywhere]">
									{item.doc_id}
								</span>
							</div>

							<h2
								dir="auto"
								class="font-display text-[16px] font-semibold leading-[1.35] tracking-[-0.01em] text-ink whitespace-pre-line [overflow-wrap:anywhere]"
							>
								{item.title}
							</h2>

							<p
								dir="auto"
								class="text-[13px] text-ink-muted tabular-nums [overflow-wrap:anywhere]"
								title={item.work_areas.length > 0 ? item.work_areas.join(", ") : "All areas"}
							>
								{#if item.work_areas.length === 0}
									All areas
								{:else if item.work_areas.length <= 2}
									{item.work_areas.join(", ")}
								{:else}
									{item.work_areas.slice(0, 2).join(", ")} +{item.work_areas.length - 2}
								{/if}
								{#if item.in_progress}
									· Resumes at {formatTime(item.position_seconds)}
								{:else if item.last_completed_at}
									· {formatShortDate(item.last_completed_at)}
								{/if}
							</p>
						</div>

						<div class="space-y-3">
							<div class="h-1.5 w-full overflow-hidden rounded-full bg-border-subtle">
								{#if item.in_progress}
									<div
										class="h-full rounded-full bg-info-accent"
										style={`width: ${pct}%`}
									></div>
								{:else if item.last_completed_at}
									<div class="h-full w-full rounded-full bg-compliant"></div>
								{/if}
							</div>

							<a
								href={`/modules/${item.id}`}
								class={`btn h-[44px] w-full text-[14px] ${
									!item.in_progress && item.last_completed_at ? "btn-secondary" : "btn-primary"
								}`}
							>
								{#if item.in_progress}
									Resume Module
								{:else if item.last_completed_at}
									Take Refresher
								{:else}
									Start Module
								{/if}
							</a>
						</div>
					</li>
				{/each}
			</ul>
			{#if allModules.length > PAGE_SIZE}
				<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border-subtle bg-surface px-4 py-3">
					<p class="text-[13px] text-ink-secondary tabular-nums">
						Showing {formatCount(pageIndex * PAGE_SIZE + 1)}–{formatCount(
							Math.min((pageIndex + 1) * PAGE_SIZE, allModules.length),
						)} of {formatCount(allModules.length)}
					</p>
					<div class="flex items-center gap-2">
						<button
							type="button"
							onclick={() => (pageIndex = Math.max(0, pageIndex - 1))}
							disabled={pageIndex === 0}
							class="btn btn-secondary h-[44px] px-4 text-[14px]"
						>
							Previous
						</button>
						<button
							type="button"
							onclick={() => (pageIndex = Math.min(totalPages - 1, pageIndex + 1))}
							disabled={pageIndex >= totalPages - 1}
							class="btn btn-secondary h-[44px] px-4 text-[14px]"
						>
							Next
						</button>
					</div>
				</div>
			{/if}
		{/if}
	</div>
{/if}
