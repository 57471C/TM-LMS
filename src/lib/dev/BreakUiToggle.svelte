<script lang="ts">
	import { afterNavigate } from "$app/navigation";
	import { onMount } from "svelte";
	import {
		BREAK_DATASETS,
		getBreakDataset,
		setBreakDataset,
		type BreakDataset,
	} from "$lib/dev/breakFixtures";

	let active = $state<BreakDataset>("live");

	function sync() {
		active = getBreakDataset();
	}

	onMount(() => {
		sync();
		window.addEventListener("tm-lms-dev-data-change", sync);
		return () => window.removeEventListener("tm-lms-dev-data-change", sync);
	});
	afterNavigate(sync);
</script>

<div
	role="group"
	aria-label="Break UI dataset toggle"
	class="no-print fixed bottom-3 left-1/2 z-[100] flex max-w-[calc(100vw-16px)] -translate-x-1/2 items-center gap-0.5 overflow-x-auto whitespace-nowrap rounded-full border border-[#D1D5DB] bg-[#E5E7EB] p-1 shadow-[0_4px_12px_rgba(0,0,0,0.12)]"
	style="font-family: system-ui, -apple-system, BlinkMacSystemFont, sans-serif;"
>
	{#each BREAK_DATASETS as item}
		<button
			type="button"
			onclick={() => setBreakDataset(item.id)}
			aria-pressed={active === item.id}
			class={`cursor-pointer rounded-full px-3 py-1 text-[12px] leading-none transition-none ${
				active === item.id
					? "bg-white font-semibold text-[#111827] shadow-[0_1px_2px_rgba(0,0,0,0.12)]"
					: "bg-transparent font-medium text-[#4B5563] hover:text-[#111827]"
			}`}
		>
			{item.label}
		</button>
	{/each}
</div>
