<script lang="ts">
	import {
		AlertTriangle,
		CheckCircle2,
		CircleDashed,
		Clock,
		PlayCircle,
		XCircle,
	} from "lucide-svelte";

	export type StatusTone =
		| "compliant"
		| "warning"
		| "due-soon"
		| "critical"
		| "info"
		| "pending";

	type Props = {
		tone: StatusTone;
		label: string;
	};

	let { tone, label }: Props = $props();

	const styles: Record<StatusTone, string> = {
		compliant: "bg-compliant-bg text-compliant border-compliant-border",
		warning: "bg-warning-bg text-warning border-warning-border",
		"due-soon": "bg-due-soon-bg text-due-soon border-due-soon-border",
		critical: "bg-critical-bg text-critical border-critical-border",
		info: "bg-info-bg text-info border-info-border",
		pending: "bg-pending-bg text-pending border-pending-border",
	};
</script>

<span
	class={`inline-flex shrink-0 items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-semibold leading-[1.2] tracking-[0.04em] tabular-nums whitespace-nowrap ${styles[tone]}`}
>
	{#if tone === "compliant"}
		<CheckCircle2 class="h-3 w-3 shrink-0" strokeWidth={2} aria-hidden="true" />
	{:else if tone === "warning"}
		<Clock class="h-3 w-3 shrink-0" strokeWidth={2} aria-hidden="true" />
	{:else if tone === "due-soon"}
		<AlertTriangle class="h-3 w-3 shrink-0" strokeWidth={2} aria-hidden="true" />
	{:else if tone === "critical"}
		<XCircle class="h-3 w-3 shrink-0" strokeWidth={2} aria-hidden="true" />
	{:else if tone === "info"}
		<PlayCircle class="h-3 w-3 shrink-0" strokeWidth={2} aria-hidden="true" />
	{:else}
		<CircleDashed class="h-3 w-3 shrink-0" strokeWidth={2} aria-hidden="true" />
	{/if}
	<span>{label}</span>
</span>
