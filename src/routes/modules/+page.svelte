<script lang="ts">
	import { onMount } from "svelte";
	import { api } from "$lib/http";
	import { loadStaff, type StaffSession } from "$lib/staff";

	type ModuleItem = {
		id: string;
		doc_id: string;
		title: string;
		work_area: string | null;
		last_completed_at: string | null;
		in_progress: boolean;
		position_seconds: number;
	};
	type ModuleList = {
		staff_id: string;
		work_area: string;
		work_areas: string[];
		modules: ModuleItem[];
	};

	let staff = $state<StaffSession | null>(null);
	let data = $state<ModuleList | null>(null);
	let filter = $state("");
	let error = $state("");

	async function load(area = filter) {
		if (!staff) return;
		const query = new URLSearchParams({ staff_id: staff.staff_id });
		if (area) query.set("work_area", area);
		data = await api<ModuleList>(`/api/modules?${query.toString()}`);
	}

	onMount(() => {
		staff = loadStaff();
		if (!staff) {
			window.location.href = "/";
			return;
		}
		void load("").catch((err) => {
			error = err instanceof Error ? err.message : "Could not load modules";
		});
	});

	function when(iso: string) {
		return new Date(iso).toLocaleString("en-AU", { dateStyle: "medium", timeStyle: "short" });
	}
</script>

{#if staff}
	<p class="text-sm uppercase tracking-wide text-amber">{staff.work_area || "All areas"}</p>
	<h1 class="mt-1 text-3xl font-semibold">Modules</h1>
	<p class="mt-2 text-paper/70">{staff.name}</p>

	<label class="mt-6 block text-sm" for="area">Work area</label>
	<select
		id="area"
		class="mt-1 border border-line bg-paper px-3 py-2 text-ink"
		bind:value={filter}
		onchange={() => void load(filter).catch((err) => (error = err instanceof Error ? err.message : "Could not filter"))}
	>
		<option value="">All my modules</option>
		{#each data?.work_areas ?? [] as area}
			<option value={area}>{area}</option>
		{/each}
	</select>

	{#if error}
		<p class="mt-4 text-amber">{error}</p>
	{/if}

	{#if data && data.modules.length === 0}
		<p class="mt-6">No modules for this work area.</p>
	{/if}

	<ul class="mt-6 grid gap-3">
		{#each data?.modules ?? [] as item}
			<li class="rounded-md border border-line bg-paper p-4 text-ink">
				<p class="text-sm text-ink/60">{item.doc_id} · {item.work_area ?? "All areas"}</p>
				<h2 class="text-xl font-semibold">{item.title}</h2>
				<p class="mt-1 text-sm">
					{#if item.in_progress}
						In progress
					{:else if item.last_completed_at}
						Last completed {when(item.last_completed_at)}
					{:else}
						Not completed
					{/if}
				</p>
				<a class="mt-3 inline-block bg-amber px-4 py-2 font-semibold text-ink" href={`/modules/${item.id}`}>
					Open
				</a>
			</li>
		{/each}
	</ul>
{/if}
