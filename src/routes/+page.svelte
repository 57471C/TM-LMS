<script lang="ts">
	import { onMount } from "svelte";
	import { ArrowRight, History, Loader2, LogOut, Shield } from "lucide-svelte";
	import BrandLockup from "$lib/components/BrandLockup.svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { formatCount } from "$lib/player";
	import { clearStaff, loadStaff, saveStaff, type StaffSession } from "$lib/staff";

	type Completion = { doc_id: string; title: string; completed_at: string };
	type ValidateResponse = StaffSession & { completions: Completion[] };

	const PAGE_SIZE = 25;

	let staffId = $state("");
	let staff = $state<StaffSession | null>(null);
	let completions = $state<Completion[]>([]);
	let pageIndex = $state(0);
	let error = $state("");
	let pending = $state(false);
	let refreshing = $state(false);
	let request = 0;

	const lastCompleted = $derived(completions[0]?.completed_at ?? null);
	const totalPages = $derived(Math.max(1, Math.ceil(completions.length / PAGE_SIZE)));
	const visibleCompletions = $derived(
		completions.slice(pageIndex * PAGE_SIZE, (pageIndex + 1) * PAGE_SIZE),
	);

	async function loadHistory(id: string) {
		const token = ++request;
		const result = await api<ValidateResponse>("/api/staff/validate", {
			method: "POST",
			body: JSON.stringify({ staff_id: id }),
		});
		if (token !== request) return;
		staff = { staff_id: result.staff_id, name: result.name, work_area: result.work_area };
		completions = result.completions;
		pageIndex = 0;
		saveStaff(staff);
	}

	onMount(() => {
		const onStaffChange = () => {
			if (!loadStaff()) {
				request += 1;
				staff = null;
				completions = [];
				pageIndex = 0;
				staffId = "";
				error = "";
			}
		};
		window.addEventListener("tm-lms-staff-change", onStaffChange);
		const saved = loadStaff();
		if (saved) {
			staff = saved;
			refreshing = true;
			void loadHistory(saved.staff_id)
				.catch((err) => {
					error = err instanceof Error ? err.message : "Could not refresh this StaffID";
				})
				.finally(() => {
					refreshing = false;
				});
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
			await loadHistory(staffId);
		} catch (err) {
			staff = null;
			completions = [];
			error = err instanceof Error ? err.message : "Could not validate that StaffID";
		} finally {
			pending = false;
		}
	}

	function reset() {
		request += 1;
		clearStaff();
		staff = null;
		completions = [];
		pageIndex = 0;
		staffId = "";
		error = "";
	}

	function formatWhen(iso: string) {
		return new Date(iso).toLocaleString("en-AU", {
			dateStyle: "medium",
			timeStyle: "short",
		});
	}

	function formatShortDate(iso: string) {
		return new Date(iso).toLocaleDateString("en-AU", {
			day: "2-digit",
			month: "short",
			year: "numeric",
		});
	}
</script>

{#if staff}
	<div class="space-y-6">
		<!-- Featured Staff Identity Card (3px solid #042464 top rule) -->
		<section class="card-surface border-t-[3px] border-t-navy p-5 sm:p-6 shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
			<div class="flex flex-wrap items-start justify-between gap-4">
				<div class="min-w-0 flex-1">
					<p class="font-mono text-[12px] font-medium text-navy-light tabular-nums [overflow-wrap:anywhere]">
						STAFFID {staff.staff_id}
					</p>
					<h2
						dir="auto"
						class="mt-0.5 font-display text-[28px] font-bold leading-[1.2] tracking-[-0.02em] text-ink [overflow-wrap:anywhere]"
					>
						{staff.name}
					</h2>
					<p class="mt-1 text-[14px] text-ink-secondary [overflow-wrap:anywhere]">
						<span dir="auto">{staff.work_area || "All work areas"}</span> · Triple M WHS Training
					</p>
				</div>

				<div class="flex flex-wrap items-center gap-2.5">
					<a href="/modules" class="btn btn-primary h-[44px] px-4 text-[14px]">
						<span>View Modules</span>
						<ArrowRight class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
					</a>
					<button type="button" onclick={reset} class="btn btn-secondary h-[44px] px-4 text-[14px]">
						<LogOut class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Switch StaffID</span>
					</button>
				</div>
			</div>

			<!-- 3-Column Real Summary Strip -->
			<div class="mt-5 grid grid-cols-1 gap-3 border-t border-border-subtle pt-5 sm:grid-cols-3 sm:gap-4">
				<div class="min-w-0 rounded-lg border border-border-subtle bg-canvas p-3.5">
					<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						Work Area
					</p>
					<p
						dir="auto"
						class="mt-1 font-display text-[18px] font-bold leading-[1.25] text-ink [overflow-wrap:anywhere]"
					>
						{staff.work_area || "All Areas"}
					</p>
				</div>
				<div class="min-w-0 rounded-lg border border-border-subtle bg-canvas p-3.5">
					<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						Completed Modules
					</p>
					<p class="mt-0.5 font-display text-[24px] font-bold text-compliant tabular-nums">
						{formatCount(completions.length)}
					</p>
				</div>
				<div class="min-w-0 rounded-lg border border-border-subtle bg-canvas p-3.5">
					<p class="text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						Last Completed
					</p>
					<p class="mt-1 font-display text-[16px] font-bold text-ink tabular-nums">
						{lastCompleted ? formatShortDate(lastCompleted) : "None yet"}
					</p>
				</div>
			</div>

			{#if error}
				<p role="alert" class="mt-4 rounded-md border border-critical-border bg-critical-bg px-3.5 py-2.5 text-[13px] font-medium text-critical">
					{error}
				</p>
			{/if}
		</section>

		<!-- Previous Completions -->
		<section class="card-surface p-5 sm:p-6">
			<div class="flex items-center justify-between gap-2">
				<h3 class="font-display text-[16px] font-semibold text-ink">Previous Completions</h3>
				{#if refreshing}
					<span class="inline-flex items-center gap-1.5 text-[12px] text-ink-muted">
						<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
						Refreshing…
					</span>
				{/if}
			</div>

			{#if refreshing && completions.length === 0}
				<div class="mt-4 space-y-3">
					<div class="skeleton h-12 w-full"></div>
					<div class="skeleton h-12 w-full"></div>
				</div>
			{:else if completions.length === 0}
				<div class="mt-4 flex flex-wrap items-center justify-between gap-4 rounded-lg border border-border-subtle bg-canvas p-5">
					<div class="flex items-center gap-3">
						<History class="h-6 w-6 shrink-0 text-ink-muted" strokeWidth={1.75} aria-hidden="true" />
						<div>
							<p class="text-[15px] font-semibold text-ink">No completions recorded yet</p>
							<p class="text-[13px] text-ink-secondary">
								Open your training catalog to start your first module.
							</p>
						</div>
					</div>
					<a href="/modules" class="btn btn-primary h-[44px] px-4 text-[14px]">
						Browse Modules
					</a>
				</div>
			{:else}
				<ul class="mt-3 divide-y divide-border-subtle">
					{#each visibleCompletions as item}
						<li class="flex flex-wrap items-start justify-between gap-3 py-3">
							<div class="min-w-0 flex-1">
								<p
									dir="auto"
									class="text-[15px] font-semibold leading-[1.35] text-ink [overflow-wrap:anywhere]"
								>
									{item.title}
								</p>
								<p class="mt-0.5 font-mono text-[12px] text-ink-muted tabular-nums [overflow-wrap:anywhere]">
									{item.doc_id} · {formatWhen(item.completed_at)}
								</p>
							</div>
							<StatusBadge tone="compliant" label="Completed" />
						</li>
					{/each}
				</ul>
				{#if completions.length > PAGE_SIZE}
					<div class="mt-2 flex flex-wrap items-center justify-between gap-3 border-t border-border-subtle pt-4">
						<p class="text-[13px] text-ink-secondary tabular-nums">
							Showing {formatCount(pageIndex * PAGE_SIZE + 1)}–{formatCount(
								Math.min((pageIndex + 1) * PAGE_SIZE, completions.length),
							)} of {formatCount(completions.length)}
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
		</section>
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
					Enter your Triple M StaffID from your SWP record to start or resume WHS training modules.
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
							<span>Continue to My Training</span>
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
