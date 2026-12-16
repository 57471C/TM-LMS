<script lang="ts">
	import { afterNavigate } from "$app/navigation";
	import { onMount } from "svelte";
	import "../app.css";
	import { loadStaff } from "$lib/staff";

	let { children } = $props();
	let who = $state("");

	function refresh() {
		const staff = loadStaff();
		who = staff ? `${staff.name} · ${staff.staff_id}` : "";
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
		{@render children()}
	</main>
</div>
