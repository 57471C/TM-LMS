<script lang="ts">
	import { onMount } from "svelte";
	import { api } from "$lib/http";
	import { clearStaff, loadStaff, saveStaff, type StaffSession } from "$lib/staff";

	type Completion = { doc_id: string; title: string; completed_at: string };
	type ValidateResponse = StaffSession & { completions: Completion[] };

	let staffId = $state("");
	let staff = $state<StaffSession | null>(null);
	let completions = $state<Completion[]>([]);
	let error = $state("");
	let pending = $state(false);
	let request = 0;

	async function loadHistory(id: string) {
		const token = ++request;
		const result = await api<ValidateResponse>("/api/staff/validate", {
			method: "POST",
			body: JSON.stringify({ staff_id: id }),
		});
		if (token !== request) return;
		staff = { staff_id: result.staff_id, name: result.name, work_area: result.work_area };
		completions = result.completions;
		saveStaff(staff);
	}

	onMount(() => {
		const saved = loadStaff();
		if (!saved) return;
		staff = saved;
		void loadHistory(saved.staff_id).catch((err) => {
			error = err instanceof Error ? err.message : "Could not refresh this StaffID";
		});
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
		staffId = "";
		error = "";
	}

	function when(iso: string) {
		return new Date(iso).toLocaleString("en-AU", { dateStyle: "medium", timeStyle: "short" });
	}
</script>

{#if staff}
	<section class="rounded-md bg-paper p-6 text-ink">
		<p class="text-sm uppercase tracking-wide text-pine">StaffID {staff.staff_id}</p>
		<h1 class="mt-1 text-3xl font-semibold">{staff.name}</h1>
		<p class="mt-1">{staff.work_area || "No work area"}</p>
		<h2 class="mt-6 text-sm uppercase tracking-wide text-ink/60">Previous completions</h2>
		{#if completions.length === 0}
			<p class="mt-2">No completions yet.</p>
		{:else}
			<ul class="mt-2 grid gap-2">
				{#each completions as item}
					<li class="border-t border-line pt-2">
						<span class="font-semibold">{item.title}</span>
						<span class="text-ink/70"> {item.doc_id} · {when(item.completed_at)}</span>
					</li>
				{/each}
			</ul>
		{/if}
		<div class="mt-6 flex flex-wrap gap-3">
			<a class="bg-amber px-4 py-3 font-semibold text-ink" href="/modules">View modules</a>
			<button type="button" class="px-4 py-3" onclick={reset}>Use a different StaffID</button>
		</div>
		{#if error}
			<p class="mt-3 text-brick">{error}</p>
		{/if}
	</section>
{:else}
	<section class="rounded-md bg-paper p-6 text-ink">
		<p class="text-sm uppercase tracking-wide text-pine">StaffID</p>
		<h1 class="mt-1 text-3xl font-semibold">Start a module</h1>
		<p class="mt-2 max-w-prose">Enter the StaffID from your SWP record.</p>
		<form class="mt-6 grid gap-3" onsubmit={submit}>
			<label class="grid gap-2 font-semibold" for="staff-id">StaffID</label>
			<input
				id="staff-id"
				class="border border-line bg-white px-3 py-3 text-2xl tracking-wide"
				autocomplete="off"
				bind:value={staffId}
			/>
			{#if error}
				<p class="text-brick">{error}</p>
			{/if}
			<button type="submit" class="w-fit bg-amber px-5 py-3 font-semibold" disabled={pending}>
				{pending ? "Checking…" : "Continue"}
			</button>
		</form>
	</section>
{/if}
