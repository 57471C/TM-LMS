<script lang="ts">
	import { afterNavigate, goto } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		LayoutGrid,
		LogOut,
		RefreshCw,
		Shield,
		User,
		Wrench,
	} from "lucide-svelte";
	import "../app.css";
	import BrandLockup from "$lib/components/BrandLockup.svelte";
	import ToastHost from "$lib/components/ToastHost.svelte";
	import BreakUiToggle from "$lib/dev/BreakUiToggle.svelte";
	import { getBreakDataset } from "$lib/dev/breakFixtures";
	import { clearStaff, loadStaff, type StaffSession } from "$lib/staff";

	let { children } = $props();
	let staff = $state<StaffSession | null>(null);
	let maintenance = $state(false);
	let admin = $state(false);
	let checking = $state(false);
	let devKey = $state(0);

	const pathname = $derived(page.url.pathname);
	const blocked = $derived(
		maintenance && !admin && !pathname.startsWith("/admin"),
	);
	const isAdminRoute = $derived(pathname.startsWith("/admin"));
	const isFocusedLearning = $derived(
		pathname.startsWith("/modules/") && pathname !== "/modules/",
	);
	const showLearnerShell = $derived(
		!blocked && !isAdminRoute && !isFocusedLearning && staff !== null,
	);
	const pageTitle = $derived(
		pathname.startsWith("/modules") ? "Training Modules" : "Staff Training Summary",
	);

	function refreshStaff() {
		staff = loadStaff();
	}

	function switchStaff() {
		clearStaff();
		staff = null;
		if (pathname !== "/") {
			void goto("/");
		}
	}

	async function checkMaintenance() {
		if (import.meta.env.DEV && getBreakDataset() !== "live") {
			maintenance = false;
			admin = false;
			checking = false;
			return;
		}
		checking = true;
		try {
			const res = await fetch("/api/health");
			const body = (await res.json()) as { maintenance?: boolean };
			maintenance = res.ok && body.maintenance === true;
		} catch {
			maintenance = false;
		}
		if (!maintenance) {
			admin = false;
			checking = false;
			return;
		}
		try {
			const me = await fetch("/api/admin/me", { credentials: "include" });
			admin = me.ok;
		} catch {
			admin = false;
		} finally {
			checking = false;
		}
	}

	function refresh() {
		refreshStaff();
		void checkMaintenance();
	}

	onMount(() => {
		refresh();
		const onDevDataChange = () => {
			if (!import.meta.env.DEV) return;
			devKey += 1;
			refresh();
		};
		window.addEventListener("tm-lms-staff-change", refreshStaff);
		window.addEventListener("tm-lms-dev-data-change", onDevDataChange);
		return () => {
			window.removeEventListener("tm-lms-staff-change", refreshStaff);
			window.removeEventListener("tm-lms-dev-data-change", onDevDataChange);
		};
	});
	afterNavigate(refresh);
</script>

<ToastHost />

{#if blocked}
	<div class="flex min-h-screen flex-col items-center justify-center bg-canvas px-4 py-8">
		<div class="w-full max-w-md overflow-hidden rounded-xl border border-border bg-surface shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
			<div class="border-b border-navy-dark bg-navy px-6 py-5 text-white">
				<BrandLockup variant="white" size="lg" label="TRIPLE M LEARNING · MAINTENANCE" />
			</div>
			<div class="p-6">
				<div class="inline-flex h-10 w-10 items-center justify-center rounded-lg border border-warning-border bg-warning-bg text-warning">
					<Wrench class="h-5 w-5" strokeWidth={2} aria-hidden="true" />
				</div>
				<h1 class="mt-4 font-display text-[22px] font-bold tracking-[-0.02em] text-ink">
					System under maintenance
				</h1>
				<p class="mt-2 text-[15px] leading-[1.6] text-ink-secondary">
					TM-LMS is currently being updated. Please wait a moment and try again.
				</p>
				<div class="mt-6 flex flex-wrap items-center justify-between gap-3">
					<button
						type="button"
						onclick={() => void checkMaintenance()}
						disabled={checking}
						class="btn btn-primary h-[44px] px-4 text-[14px]"
					>
						<RefreshCw class={`h-4 w-4 ${checking ? "animate-spin" : ""}`} strokeWidth={2} aria-hidden="true" />
						<span>{checking ? "Checking…" : "Check Again"}</span>
					</button>
					<a href="/admin/login" class="text-[13px] font-semibold text-navy-light hover:underline">
						Admin Sign-In
					</a>
				</div>
			</div>
		</div>
	</div>
{:else if isAdminRoute || isFocusedLearning}
	{#if maintenance && admin && !isAdminRoute}
		<div class="no-print border-b border-warning-border bg-warning-bg px-4 py-2 text-[13px] text-warning">
			<div class="mx-auto flex max-w-4xl items-center justify-between gap-3">
				<span class="inline-flex items-center gap-2 font-medium">
					<AlertTriangle class="h-4 w-4 shrink-0 text-warning-accent" strokeWidth={2} aria-hidden="true" />
					Maintenance mode is active (visible to admins only).
				</span>
				<a href="/admin" class="font-semibold underline">Open Admin</a>
			</div>
		</div>
	{/if}
	<div class="min-h-screen bg-canvas text-ink">
		{#key devKey}
			{@render children()}
		{/key}
	</div>
{:else if showLearnerShell && staff}
	<div class="flex min-h-screen bg-canvas text-ink">
		<!-- Desktop & Landscape Tablet Left Sidebar (>=1024px) -->
		<aside class="no-print hidden w-64 shrink-0 flex-col justify-between border-r border-border-subtle bg-surface lg:sticky lg:top-0 lg:flex lg:h-screen lg:overflow-y-auto">
			<div>
				<div class="flex h-16 flex-col justify-center border-b border-border-subtle px-5">
					<BrandLockup variant="navy" size="sm" label="TRIPLE M LEARNING" />
				</div>

				<div class="p-3">
					<p class="px-3 pb-1.5 text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						My Training
					</p>
					<nav aria-label="Learner navigation" class="space-y-1">
						<a
							href="/"
							class={`btn w-full justify-start px-3 py-2 text-[14px] ${
								pathname === "/"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<User class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
							<span>Staff Summary</span>
						</a>
						<a
							href="/modules"
							class={`btn w-full justify-start px-3 py-2 text-[14px] ${
								pathname.startsWith("/modules")
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<LayoutGrid class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
							<span>Modules</span>
						</a>
					</nav>
				</div>
			</div>

			<div class="space-y-2.5 border-t border-border-subtle p-3">
				<div class="rounded-md border border-border-subtle bg-canvas px-3 py-2">
					<p
						dir="auto"
						class="text-[13px] font-semibold leading-[1.35] text-ink [overflow-wrap:anywhere]"
					>
						{staff.name}
					</p>
					<p class="mt-0.5 font-mono text-[11px] leading-[1.4] text-ink-muted tabular-nums [overflow-wrap:anywhere]">
						StaffID {staff.staff_id}{#if staff.work_area} · <span dir="auto">{staff.work_area}</span>{/if}
					</p>
				</div>
				<button
					type="button"
					onclick={switchStaff}
					class="btn btn-secondary h-[38px] w-full px-3 text-[13px]"
				>
					<LogOut class="h-3.5 w-3.5 shrink-0" strokeWidth={2} aria-hidden="true" />
					<span>Switch StaffID</span>
				</button>
				<a href="/admin/login" class="btn btn-secondary h-[36px] w-full px-3 text-[12px]">
					<Shield class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
					<span>Admin Sign-In</span>
				</a>
			</div>
		</aside>

		<div class="flex min-w-0 flex-1 flex-col">
			{#if maintenance && admin}
				<div class="no-print border-b border-warning-border bg-warning-bg px-4 py-2 text-[13px] text-warning">
					<div class="flex items-center justify-between gap-3">
						<span class="inline-flex items-center gap-2 font-medium">
							<AlertTriangle class="h-4 w-4 shrink-0 text-warning-accent" strokeWidth={2} aria-hidden="true" />
							Maintenance mode is active.
						</span>
						<a href="/admin" class="font-semibold underline">Manage in Admin</a>
					</div>
				</div>
			{/if}

			<!-- Tablet Portrait (<1024px) Single Top Bar + Desktop Sticky Top Bar -->
			<header class="no-print sticky top-0 z-20 flex min-h-16 shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-2 border-b border-border-subtle bg-surface px-4 py-2 sm:px-6">
				<div class="flex min-w-0 items-center gap-4">
					<div class="shrink-0 lg:hidden">
						<BrandLockup variant="navy" size="sm" label="" />
					</div>
					<h1 class="hidden font-display text-[20px] font-bold leading-[1.25] tracking-[-0.02em] text-ink [overflow-wrap:anywhere] lg:block">
						{pageTitle}
					</h1>
				</div>

				<!-- Inline Tablet Nav (<1024px) — 44px touch targets, no bottom bar -->
				<nav aria-label="Tablet navigation" class="flex flex-wrap items-center gap-2 lg:hidden">
					<a
						href="/"
						class={`btn h-[44px] px-3 text-[13px] ${
							pathname === "/"
								? "border border-navy-tint-border bg-navy-tint text-navy"
								: "btn-ghost"
						}`}
					>
						<User class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Staff</span>
					</a>
					<a
						href="/modules"
						class={`btn h-[44px] px-3 text-[13px] ${
							pathname.startsWith("/modules")
								? "border border-navy-tint-border bg-navy-tint text-navy"
								: "btn-ghost"
						}`}
					>
						<LayoutGrid class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Modules</span>
					</a>
					<a href="/admin/login" class="btn btn-secondary h-[44px] px-3 text-[13px]">
						<Shield class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Admin</span>
					</a>
				</nav>

				<div class="flex min-w-0 max-w-full flex-wrap items-center gap-2">
					<span class="max-w-full rounded-2xl border border-border bg-surface-alt px-3 py-1 font-mono text-[12px] font-medium leading-[1.35] text-ink-secondary tabular-nums whitespace-normal [overflow-wrap:anywhere]">
						{staff.staff_id} · <span dir="auto">{staff.name}</span>{#if staff.work_area} · <span dir="auto">{staff.work_area}</span>{/if}
					</span>
					<button
						type="button"
						onclick={switchStaff}
						class="btn btn-secondary h-[38px] shrink-0 px-3 text-[13px]"
					>
						<LogOut class="h-3.5 w-3.5 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Switch StaffID</span>
					</button>
				</div>
			</header>

			<main class="flex-1">
				<div class="mx-auto max-w-[1152px] px-4 py-6 sm:px-6">
					{#key devKey}
						{@render children()}
					{/key}
				</div>
			</main>
		</div>
	</div>
{:else}
	<!-- Unauthenticated Entry (/) -->
	<div class="min-h-screen bg-canvas text-ink">
		{#key devKey}
			{@render children()}
		{/key}
	</div>
{/if}

{#if import.meta.env.DEV && !isAdminRoute}
	<BreakUiToggle />
{/if}
