<script lang="ts">
	import { afterNavigate } from "$app/navigation";
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import "../app.css";
	import { loadStaff } from "$lib/staff";

	let { children } = $props();
	let who = $state("");
	let maintenance = $state(false);
	let admin = $state(false);

	const blocked = $derived(
		maintenance && !admin && !page.url.pathname.startsWith("/admin"),
	);

	function refresh() {
		const staff = loadStaff();
		who = staff ? `${staff.name} · ${staff.staff_id}` : "";
		void checkMaintenance();
	}

	async function checkMaintenance() {
		try {
			const res = await fetch("/api/health");
			const body = (await res.json()) as { maintenance?: boolean };
			maintenance = res.ok && body.maintenance === true;
		} catch {
			maintenance = false;
		}
		if (!maintenance) {
			return;
		}
		try {
			const me = await fetch("/api/admin/me", { credentials: "include" });
			admin = me.ok;
		} catch {
			admin = false;
		}
	}

	onMount(refresh);
	afterNavigate(refresh);
</script>

<div class="min-h-screen bg-floor text-paper">
	<header class="border-b border-white/10">
		<div class="mx-auto flex max-w-3xl items-baseline justify-between gap-4 px-4 py-4">
			<a href="/" class="text-lg font-semibold tracking-tight">TM-LMS</a>
			<div class="flex items-baseline gap-4 text-sm text-paper/70">
				{#if who}
					<span>{who}</span>
				{/if}
				<a href="/admin/login" class="hover:text-paper">Admin</a>
			</div>
		</div>
	</header>
	<main class="mx-auto max-w-3xl px-4 py-8">
		{#if blocked}
			<h1 class="text-3xl font-semibold">System under maintenance</h1>
			<p class="mt-3 text-paper/80">TM-LMS is being updated. Please try again shortly.</p>
		{:else}
			{@render children()}
		{/if}
	</main>
</div>
