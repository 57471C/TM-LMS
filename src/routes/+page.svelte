<script lang="ts">
	import { onMount } from "svelte";
	import {
		ArrowRight,
		BookOpen,
		CheckCircle2,
		Loader2,
		RefreshCw,
		Shield,
	} from "lucide-svelte";
	import BrandLockup from "$lib/components/BrandLockup.svelte";
	import ModuleThumbnail from "$lib/components/ModuleThumbnail.svelte";
	import StatusBadge, { type StatusTone } from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { formatCount, formatTime } from "$lib/player";
	import { loadStaff, saveStaff, type StaffSession } from "$lib/staff";

	type ModuleItem = {
		id: string;
		doc_id: string;
		title: string;
		work_areas: string[];
		lifetime_months?: number | null;
		swp_status?: string | null;
		swp_last_completed?: string | null;
		swp_next_due?: string | null;
		last_completed_at: string | null;
		in_progress: boolean;
		position_seconds: number;
		completed_segments?: number;
		segment_count?: number;
	};
	type ModuleList = {
		staff_id: string;
		name?: string;
		work_area: string;
		work_areas: string[];
		swp_sync_available?: boolean;
		modules: ModuleItem[];
	};
	type ValidateResponse = StaffSession;
	type ModuleState = "overdue" | "due-soon" | "in-progress" | "not-started" | "current";
	type StatusTab = "action" | "current" | "all";

	const PAGE_SIZE = 24;
	const STATE_RANK: Record<ModuleState, number> = {
		overdue: 0,
		"due-soon": 1,
		"in-progress": 2,
		"not-started": 3,
		current: 4,
	};

	let staffId = $state("");
	let staff = $state<StaffSession | null>(null);
	let data = $state<ModuleList | null>(null);
	let activeTab = $state<StatusTab>("action");
	let pageIndex = $state(0);
	let loading = $state(false);
	let pending = $state(false);
	let error = $state("");
	let request = 0;

	function classifyModule(item: ModuleItem): ModuleState {
		const swp = (item.swp_status ?? "").trim().toLowerCase();
		if (swp === "over due" || swp === "overdue") return "overdue";
		if (swp === "due soon") return "due-soon";
		if (swp === "current") {
			return item.in_progress ? "in-progress" : "current";
		}
		if (item.in_progress) return "in-progress";
		if (item.last_completed_at) return "current";
		return "not-started";
	}

	function badgeMeta(state: ModuleState): { tone: StatusTone; label: string } {
		if (state === "overdue") return { tone: "critical", label: "Overdue" };
		if (state === "due-soon") return { tone: "warning", label: "Due Soon" };
		if (state === "in-progress") return { tone: "info", label: "In Progress" };
		if (state === "current") return { tone: "compliant", label: "Current" };
		return { tone: "pending", label: "Required" };
	}

	function progressPercent(item: ModuleItem, state: ModuleState): number {
		if (state === "current" || state === "overdue" || state === "due-soon") return 100;
		if (state === "not-started") return 0;
		if (item.segment_count && item.segment_count > 0) {
			return Math.max(
				8,
				Math.min(95, Math.round(((item.completed_segments ?? 0) / item.segment_count) * 100)),
			);
		}
		return 15;
	}

	function progressColor(state: ModuleState): string {
		if (state === "overdue") return "bg-critical-solid";
		if (state === "due-soon") return "bg-warning-accent";
		if (state === "in-progress") return "bg-info-accent";
		if (state === "current") return "bg-compliant";
		return "";
	}

	function ctaLabel(state: ModuleState): string {
		if (state === "overdue" || state === "due-soon") return "Renew Now";
		if (state === "in-progress") return "Resume Module";
		if (state === "current") return "Take Refresher";
		return "Start Module";
	}

	function ctaClass(state: ModuleState): string {
		if (state === "overdue") return "btn-destructive";
		if (state === "current") return "btn-secondary";
		return "btn-primary";
	}

	function formatShortDate(raw: string): string {
		const dateOnly = /^(\d{4})-(\d{2})-(\d{2})$/.exec(raw.trim());
		const parsed = dateOnly
			? new Date(Number(dateOnly[1]), Number(dateOnly[2]) - 1, Number(dateOnly[3]))
			: new Date(raw);
		if (Number.isNaN(parsed.getTime())) return raw;
		return parsed.toLocaleDateString("en-AU", {
			day: "2-digit",
			month: "short",
			year: "numeric",
		});
	}

	const classifiedModules = $derived.by(() => {
		const list = (data?.modules ?? []).map((item) => ({
			item,
			state: classifyModule(item),
		}));
		list.sort((a, b) => {
			const rankDiff = STATE_RANK[a.state] - STATE_RANK[b.state];
			if (rankDiff !== 0) return rankDiff;
			return a.item.title.localeCompare(b.item.title);
		});
		return list;
	});

	const actionModules = $derived(
		classifiedModules.filter((entry) => entry.state !== "current"),
	);
	const currentModules = $derived(
		classifiedModules.filter((entry) => entry.state === "current"),
	);
	const overdueCount = $derived(
		classifiedModules.filter((entry) => entry.state === "overdue").length,
	);
	const dueSoonCount = $derived(
		classifiedModules.filter((entry) => entry.state === "due-soon").length,
	);
	const inProgressCount = $derived(
		classifiedModules.filter((entry) => entry.state === "in-progress").length,
	);
	const actionSubtitle = $derived.by(() => {
		if (actionModules.length === 0) return "Nothing due right now";
		const parts: string[] = [];
		if (overdueCount > 0) parts.push(`${formatCount(overdueCount)} overdue`);
		if (dueSoonCount > 0) parts.push(`${formatCount(dueSoonCount)} due soon`);
		const remaining = actionModules.length - overdueCount - dueSoonCount;
		if (remaining > 0) parts.push(`${formatCount(remaining)} to complete`);
		return parts.join(" · ");
	});

	const filteredEntries = $derived.by(() => {
		if (activeTab === "action") return actionModules;
		if (activeTab === "current") return currentModules;
		return classifiedModules;
	});
	const totalPages = $derived(
		Math.max(1, Math.ceil(filteredEntries.length / PAGE_SIZE)),
	);
	const visibleEntries = $derived(
		filteredEntries.slice(pageIndex * PAGE_SIZE, (pageIndex + 1) * PAGE_SIZE),
	);

	function selectTab(tab: StatusTab) {
		activeTab = tab;
		pageIndex = 0;
	}

	async function loadModules(id: string) {
		const token = ++request;
		loading = true;
		error = "";
		try {
			const query = new URLSearchParams({ staff_id: id });
			const result = await api<ModuleList>(`/api/modules?${query.toString()}`);
			if (token !== request) return;
			data = result;
			pageIndex = 0;
		} catch (err) {
			if (token !== request) return;
			error = err instanceof Error ? err.message : "Could not load training modules";
		} finally {
			if (token === request) loading = false;
		}
	}

	onMount(() => {
		const onStaffChange = () => {
			if (!loadStaff()) {
				request += 1;
				staff = null;
				data = null;
				activeTab = "action";
				pageIndex = 0;
				staffId = "";
				error = "";
				loading = false;
			}
		};
		window.addEventListener("tm-lms-staff-change", onStaffChange);
		const saved = loadStaff();
		if (saved) {
			staff = saved;
			void loadModules(saved.staff_id);
		}
		return () => {
			window.removeEventListener("tm-lms-staff-change", onStaffChange);
		};
	});

	async function submit(event: Event) {
		event.preventDefault();
		pending = true;
		error = "";
		try {
			const result = await api<ValidateResponse>("/api/staff/validate", {
				method: "POST",
				body: JSON.stringify({ staff_id: staffId }),
			});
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
		} catch (err) {
			staff = null;
			data = null;
			error = err instanceof Error ? err.message : "Could not validate that StaffID";
		} finally {
			pending = false;
		}
	}
</script>

{#if staff}
	<div class="space-y-5">
		<!-- Compact Worker Welcome & Summary Strip -->
		<section class="card-surface border-t-[3px] border-t-navy p-5 sm:p-6 shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
			<div class="flex flex-wrap items-start justify-between gap-3">
				<div class="min-w-0 flex-1">
					<h1
						dir="auto"
						class="font-display text-[24px] font-bold leading-[1.2] tracking-[-0.02em] text-ink [overflow-wrap:anywhere]"
					>
						Welcome, {staff.name}
					</h1>
					<p class="mt-1 text-[13px] text-ink-secondary [overflow-wrap:anywhere]">
						<span class="font-mono font-semibold text-navy-light">STAFFID {staff.staff_id}</span>
						· <span dir="auto">{staff.work_area || "All work areas"}</span>
						· Triple M WHS Training
					</p>
				</div>

				{#if data}
					<StatusBadge
						tone={actionModules.length === 0 ? "compliant" : "pending"}
						label={
							actionModules.length === 0
								? "All Caught Up"
								: `${formatCount(actionModules.length)} ${actionModules.length === 1 ? "module needs" : "modules need"} attention`
						}
					/>
				{/if}
			</div>

			<div class="mt-5 grid grid-cols-1 gap-3 border-t border-border-subtle pt-4 sm:grid-cols-3 sm:gap-4">
				<div class="min-w-0 rounded-lg border border-border-subtle bg-canvas px-4 py-3">
					<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						Action Needed
					</p>
					<p
						class={`mt-1 font-display text-[24px] font-bold leading-[1.15] tabular-nums ${
							actionModules.length === 0 ? "text-compliant" : "text-critical"
						}`}
					>
						{formatCount(actionModules.length)}
					</p>
					<p class="mt-0.5 text-[12px] text-ink-muted">{actionSubtitle}</p>
				</div>

				<div class="min-w-0 rounded-lg border border-border-subtle bg-canvas px-4 py-3">
					<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						In Progress
					</p>
					<p class="mt-1 font-display text-[24px] font-bold leading-[1.15] text-info tabular-nums">
						{formatCount(inProgressCount)}
					</p>
					<p class="mt-0.5 text-[12px] text-ink-muted">
						{inProgressCount === 0 ? "No paused modules" : "Saved checkpoint position"}
					</p>
				</div>

				<div class="min-w-0 rounded-lg border border-border-subtle bg-canvas px-4 py-3">
					<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						Current
					</p>
					<p class="mt-1 font-display text-[24px] font-bold leading-[1.15] text-compliant tabular-nums">
						{formatCount(currentModules.length)}
					</p>
					<p class="mt-0.5 text-[12px] text-ink-muted">
						Of {formatCount(classifiedModules.length)} assigned modules
					</p>
				</div>
			</div>
		</section>

		<!-- Status Tabs -->
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div
				role="tablist"
				aria-label="Training module status filter"
				class="inline-flex flex-wrap gap-1 rounded-[10px] border border-border-subtle bg-surface-alt p-1"
			>
				<button
					type="button"
					role="tab"
					aria-selected={activeTab === "action"}
					onclick={() => selectTab("action")}
					class={`inline-flex h-[40px] items-center gap-2 rounded-[7px] border px-3.5 text-[13px] font-semibold transition-colors ${
						activeTab === "action"
							? "border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
							: "border-transparent text-ink-secondary hover:bg-surface/60 hover:text-ink"
					}`}
				>
					<span>Action Needed</span>
					<span
						class={`rounded-full border px-2 py-0.5 font-mono text-[11px] tabular-nums ${
							actionModules.length > 0
								? "border-critical-border bg-critical-bg text-critical"
								: activeTab === "action"
									? "border-navy-tint-border bg-navy-tint text-navy"
									: "border-border-subtle bg-surface text-ink-secondary"
						}`}
					>
						{formatCount(actionModules.length)}
					</span>
				</button>

				<button
					type="button"
					role="tab"
					aria-selected={activeTab === "current"}
					onclick={() => selectTab("current")}
					class={`inline-flex h-[40px] items-center gap-2 rounded-[7px] border px-3.5 text-[13px] font-semibold transition-colors ${
						activeTab === "current"
							? "border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
							: "border-transparent text-ink-secondary hover:bg-surface/60 hover:text-ink"
					}`}
				>
					<span>Current</span>
					<span
						class={`rounded-full border px-2 py-0.5 font-mono text-[11px] tabular-nums ${
							activeTab === "current"
								? "border-navy-tint-border bg-navy-tint text-navy"
								: "border-border-subtle bg-surface text-ink-secondary"
						}`}
					>
						{formatCount(currentModules.length)}
					</span>
				</button>

				<button
					type="button"
					role="tab"
					aria-selected={activeTab === "all"}
					onclick={() => selectTab("all")}
					class={`inline-flex h-[40px] items-center gap-2 rounded-[7px] border px-3.5 text-[13px] font-semibold transition-colors ${
						activeTab === "all"
							? "border-navy-tint-border bg-surface text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
							: "border-transparent text-ink-secondary hover:bg-surface/60 hover:text-ink"
					}`}
				>
					<span>All Modules</span>
					<span
						class={`rounded-full border px-2 py-0.5 font-mono text-[11px] tabular-nums ${
							activeTab === "all"
								? "border-navy-tint-border bg-navy-tint text-navy"
								: "border-border-subtle bg-surface text-ink-secondary"
						}`}
					>
						{formatCount(classifiedModules.length)}
					</span>
				</button>
			</div>

			<span class="text-[12px] text-ink-muted">
				Sorted: Overdue, Due Soon, In Progress, Required, Current
			</span>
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
					onclick={() => void loadModules(staff!.staff_id)}
					class="btn btn-secondary h-[44px] px-4 text-[14px]"
				>
					<RefreshCw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
					<span>Retry</span>
				</button>
			</div>
		{:else if loading && !data}
			<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each [1, 2, 3] as _}
					<div class="card-surface flex flex-col overflow-hidden">
						<div class="skeleton h-[186px] w-full rounded-none"></div>
						<div class="flex flex-col gap-3 p-4">
							<div class="flex items-center justify-between gap-2">
								<div class="skeleton h-5 w-24 rounded-full"></div>
								<div class="skeleton h-4 w-14"></div>
							</div>
							<div class="skeleton h-14 w-full rounded-lg"></div>
							<div class="skeleton h-1.5 w-full rounded-full"></div>
							<div class="skeleton h-[44px] w-full"></div>
						</div>
					</div>
				{/each}
			</div>
		{:else if activeTab === "action" && actionModules.length === 0 && classifiedModules.length > 0}
			<div class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-compliant-border bg-compliant-bg px-6 py-7">
				<div class="flex max-w-xl items-start gap-3.5">
					<div class="flex h-11 w-11 shrink-0 items-center justify-center rounded-full border border-compliant-border bg-surface text-compliant">
						<CheckCircle2 class="h-6 w-6" strokeWidth={2} aria-hidden="true" />
					</div>
					<div>
						<h2 class="font-display text-[18px] font-bold text-compliant">
							All training is up to date
						</h2>
						<p class="mt-1 text-[14px] leading-[1.5] text-ink-secondary">
							You have no overdue, due soon, or required modules right now. Your supervisor will be notified automatically when a renewal comes due.
						</p>
					</div>
				</div>
				<button
					type="button"
					onclick={() => selectTab("current")}
					class="btn btn-secondary h-[44px] px-4 text-[14px]"
				>
					View Completed Modules
				</button>
			</div>
		{:else if filteredEntries.length === 0}
			<div class="card-surface flex flex-wrap items-center justify-between gap-4 p-6">
				<div class="flex items-center gap-3">
					<BookOpen class="h-6 w-6 shrink-0 text-ink-muted" strokeWidth={1.75} aria-hidden="true" />
					<div>
						<p class="text-[16px] font-semibold text-ink">
							{activeTab === "current"
								? "No completed modules yet"
								: "No training modules assigned"}
						</p>
						<p class="text-[14px] text-ink-secondary">
							{activeTab === "current"
								? "Complete an assigned module to see it listed as current."
								: "Check with your supervisor if you expected modules here."}
						</p>
					</div>
				</div>
				{#if activeTab !== "all" && classifiedModules.length > 0}
					<button
						type="button"
						onclick={() => selectTab("all")}
						class="btn btn-secondary h-[44px] px-4 text-[14px]"
					>
						Show All Modules
					</button>
				{/if}
			</div>
		{:else}
			<ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each visibleEntries as entry (entry.item.id)}
					{@const item = entry.item}
					{@const state = entry.state}
					{@const badge = badgeMeta(state)}
					{@const pct = progressPercent(item, state)}
					{@const lastCompleted = item.swp_last_completed ?? item.last_completed_at}
					{@const nextDue = item.swp_next_due}
					<li
						class={`card-surface flex min-w-0 flex-col justify-between overflow-hidden shadow-[0_1px_2px_rgba(15,23,42,0.05)] ${
							state === "overdue"
								? "border-critical-border"
								: state === "due-soon"
									? "border-warning-border"
									: ""
						}`}
					>
						<ModuleThumbnail
							title={item.title}
							docId={item.doc_id}
							segmentCount={item.segment_count}
						/>

						<div class="flex flex-1 flex-col justify-between gap-3 p-4">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<StatusBadge tone={badge.tone} label={badge.label} />
								<span class="font-mono text-[11px] text-ink-muted [overflow-wrap:anywhere]">
									Doc {item.doc_id}
								</span>
							</div>

							<div class="space-y-1 rounded-lg border border-border-subtle bg-canvas px-3 py-2 text-[12px] tabular-nums">
								{#if state === "in-progress"}
									<div class="flex items-center justify-between gap-2">
										<span class="text-ink-muted">Saved position</span>
										<strong class="font-semibold text-ink">Resumes at {formatTime(item.position_seconds)}</strong>
									</div>
									<div class="flex items-center justify-between gap-2">
										<span class="text-ink-muted">Last completed</span>
										<strong class="font-medium text-ink-muted">
											{lastCompleted ? formatShortDate(lastCompleted) : "Not yet completed"}
										</strong>
									</div>
								{:else if state === "not-started"}
									<div class="flex items-center justify-between gap-2">
										<span class="text-ink-muted">Last completed</span>
										<strong class="font-medium text-ink-muted">Never completed</strong>
									</div>
									<div class="flex items-center justify-between gap-2">
										<span class="text-ink-muted">Status</span>
										<strong class="font-semibold text-ink">Ready to start</strong>
									</div>
								{:else}
									<div class="flex items-center justify-between gap-2">
										<span class="text-ink-muted">Last completed</span>
										<strong class="font-semibold text-ink">
											{lastCompleted ? formatShortDate(lastCompleted) : "Recorded"}
										</strong>
									</div>
									<div class="flex items-center justify-between gap-2">
										<span class="text-ink-muted">
											{state === "overdue" ? "Overdue since" : "Next due"}
										</span>
										<strong
											class={
												state === "overdue"
													? "font-semibold text-critical"
													: state === "due-soon"
														? "font-semibold text-warning"
														: nextDue
															? "font-semibold text-ink"
															: "font-medium text-ink-muted"
											}
										>
											{nextDue ? formatShortDate(nextDue) : "No renewal"}
										</strong>
									</div>
								{/if}
							</div>

							<div class="space-y-2.5">
								<div class="h-1.5 w-full overflow-hidden rounded-full bg-border-subtle">
									{#if pct > 0}
										<div
											class={`h-full rounded-full ${progressColor(state)}`}
											style={`width: ${pct}%`}
										></div>
									{/if}
								</div>

								<a
									href={`/modules/${item.id}`}
									class={`btn h-[44px] w-full text-[14px] ${ctaClass(state)}`}
								>
									{ctaLabel(state)}
								</a>
							</div>
						</div>
					</li>
				{/each}
			</ul>

			{#if filteredEntries.length > PAGE_SIZE}
				<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border-subtle bg-surface px-4 py-3">
					<p class="text-[13px] text-ink-secondary tabular-nums">
						Showing {formatCount(pageIndex * PAGE_SIZE + 1)}–{formatCount(
							Math.min((pageIndex + 1) * PAGE_SIZE, filteredEntries.length),
						)} of {formatCount(filteredEntries.length)}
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
{:else}
	<div class="flex min-h-screen flex-col items-center justify-center bg-canvas px-4 py-8">
		<section class="w-full max-w-md overflow-hidden rounded-xl border border-border bg-surface shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
			<div class="border-b border-navy-dark bg-navy px-6 py-6 text-white">
				<BrandLockup
					variant="white"
					size="lg"
					label="TRIPLE M LEARNING · WHS & STAFF TRAINING"
				/>
			</div>

			<div class="p-6">
				<h1 class="font-display text-[24px] font-bold leading-[1.2] tracking-[-0.02em] text-ink">
					Staff Training Sign-In
				</h1>
				<p class="mt-2 text-[14px] leading-[1.5] text-ink-secondary">
					Enter your Triple M StaffID to go straight to your assigned training modules.
				</p>

				<form class="mt-5 space-y-4" onsubmit={submit}>
					<div>
						<label
							for="staff-id"
							class="mb-1.5 block text-[12px] font-semibold tracking-[0.02em] text-ink"
						>
							StaffID
						</label>
						<input
							id="staff-id"
							type="text"
							maxlength={64}
							autocomplete="off"
							bind:value={staffId}
							aria-invalid={error ? "true" : undefined}
							placeholder="Enter your StaffID"
							class={`field-input h-[44px] font-mono text-[16px] tracking-wide ${error ? "field-input-error" : ""}`}
						/>
						{#if error}
							<p role="alert" class="mt-1.5 text-[12px] font-medium text-critical">
								{error}
							</p>
						{/if}
					</div>

					<button
						type="submit"
						disabled={pending}
						class="btn btn-primary h-[44px] w-full px-5 text-[14px]"
					>
						{#if pending}
							<Loader2 class="h-4 w-4 animate-spin" strokeWidth={2} aria-hidden="true" />
							<span>Checking StaffID…</span>
						{:else}
							<span>Open My Training</span>
							<ArrowRight class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
						{/if}
					</button>
				</form>

				<div class="mt-5 flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-4 text-[12px] text-ink-muted">
					<span>Need your StaffID? Ask your supervisor.</span>
					<a
						href="/admin/login"
						class="inline-flex items-center gap-1 font-semibold text-navy-light hover:underline"
					>
						<Shield class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
						<span>Admin</span>
					</a>
				</div>
			</div>
		</section>
	</div>
{/if}
