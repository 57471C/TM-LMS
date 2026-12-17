<script lang="ts">
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		CheckCircle2,
		Info,
		X,
		XCircle,
	} from "lucide-svelte";
	import { toast } from "$lib/toast.svelte";

	onMount(() => {
		const onVis = () => {
			for (const item of toast.items) {
				if (document.hidden) toast.pause(item.id);
				else toast.resume(item.id);
			}
		};
		document.addEventListener("visibilitychange", onVis);
		return () => document.removeEventListener("visibilitychange", onVis);
	});
</script>

<div
	aria-live="polite"
	class="no-print pointer-events-none fixed bottom-10 right-5 z-50 flex w-full max-w-sm flex-col gap-2"
>
	{#each toast.items as item (item.id)}
		<div
			role="status"
			onmouseenter={() => toast.pause(item.id)}
			onmouseleave={() => toast.resume(item.id)}
			class="pointer-events-auto flex items-start gap-3 rounded-lg border border-border-subtle bg-surface p-3.5 shadow-[0_10px_15px_-3px_rgba(15,23,42,0.10),0_4px_6px_-4px_rgba(15,23,42,0.05)]"
		>
			{#if item.tone === "compliant"}
				<CheckCircle2 class="mt-0.5 h-5 w-5 shrink-0 text-compliant" strokeWidth={2} aria-hidden="true" />
			{:else if item.tone === "warning"}
				<AlertTriangle class="mt-0.5 h-5 w-5 shrink-0 text-warning-accent" strokeWidth={2} aria-hidden="true" />
			{:else if item.tone === "critical"}
				<XCircle class="mt-0.5 h-5 w-5 shrink-0 text-critical" strokeWidth={2} aria-hidden="true" />
			{:else}
				<Info class="mt-0.5 h-5 w-5 shrink-0 text-info" strokeWidth={2} aria-hidden="true" />
			{/if}

			<div class="min-w-0 flex-1">
				<p class="text-[12px] font-bold leading-snug text-ink">{item.title}</p>
				{#if item.subtitle}
					<p class="mt-0.5 text-[11px] leading-snug text-ink-muted">{item.subtitle}</p>
				{/if}
			</div>

			<button
				type="button"
				aria-label="Dismiss notification"
				onclick={() => toast.dismiss(item.id)}
				class="btn btn-ghost -mr-1 -mt-1 h-6 w-6 rounded p-0 text-ink-muted"
			>
				<X class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
			</button>
		</div>
	{/each}
</div>
