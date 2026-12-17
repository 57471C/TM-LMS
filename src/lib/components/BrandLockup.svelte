<script lang="ts">
	type Props = {
		variant?: "navy" | "white";
		size?: "sm" | "lg";
		label?: string;
	};

	let {
		variant = "navy",
		size = "sm",
		label = "TRIPLE M LEARNING",
	}: Props = $props();

	const src = $derived(variant === "white" ? "/logo-white.png" : "/logo-navy.png");
	const imgClass = $derived(
		size === "lg"
			? "h-9 max-w-[200px] object-contain object-left"
			: "h-7 max-w-[175px] object-contain object-left",
	);
	const labelColor = $derived(
		variant === "white" ? "text-industrial-grey" : "text-ink-muted",
	);
</script>

<div class="inline-flex flex-col items-start gap-1">
	<img {src} alt="Triple M Tray Bodies" class={imgClass} />
	{#if label}
		<span class={`text-[11px] font-semibold uppercase tracking-[0.06em] leading-[1.2] ${labelColor}`}>
			{label}
		</span>
	{/if}
</div>
