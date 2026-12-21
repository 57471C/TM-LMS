<script lang="ts">
	import { afterNavigate, goto } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		LogOut,
		RefreshCw,
		Shield,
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
	<div class="flex min-h-screen flex-col bg-canvas text-ink">
		{#if maintenance && admin}
			<div class="no-print border-b border-warning-border bg-warning-bg px-4 py-2 text-[13px] text-warning">
				<div class="mx-auto flex max-w-[1152px] items-center justify-between gap-3">
					<span class="inline-flex items-center gap-2 font-medium">
						<AlertTriangle class="h-4 w-4 shrink-0 text-warning-accent" strokeWidth={2} aria-hidden="true" />
						Maintenance mode is active.
					</span>
					<a href="/admin" class="font-semibold underline">Manage in Admin</a>
				</div>
			</div>
		{/if}

		<!-- Single Sticky Top Header (No Sidebar) -->
		<header class="no-print sticky top-0 z-20 border-b border-border-subtle bg-surface">
			<div class="mx-auto flex min-h-16 max-w-[1152px] flex-wrap items-center justify-between gap-x-4 gap-y-2 px-4 py-2 sm:px-6">
				<a href="/" class="shrink-0">
					<BrandLockup variant="navy" size="sm" label="TRIPLE M LEARNING" />
				</a>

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
					<a href="/admin/login" class="btn btn-secondary h-[36px] shrink-0 px-3 text-[12px]">
						<Shield class="h-3.5 w-3.5 shrink-0" strokeWidth={2} aria-hidden="true" />
						<span>Admin</span>
					</a>
				</div>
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
