<script lang="ts">
	type Props = {
		thumbnailUrl?: string | null;
		progressPercent?: number | null;
	};

	let { thumbnailUrl = null, progressPercent = null }: Props = $props();
</script>

<div
	data-has-image={thumbnailUrl ? "true" : "false"}
	class="relative aspect-video w-full shrink-0 overflow-hidden bg-[#072056]"
>
	<div class="module-card-media-inner h-full w-full">
		{#if thumbnailUrl}
			<img
				src={thumbnailUrl}
				alt=""
				aria-hidden="true"
				class="h-full w-full object-cover"
			/>
		{:else}
			<div
				class="relative flex h-full w-full items-center justify-center"
				style="background: linear-gradient(160deg, #072056 0%, #03153A 100%);"
			>
				<div
					class="pointer-events-none absolute inset-0"
					style="background: linear-gradient(125deg, rgba(255,255,255,0.04) 0%, rgba(255,255,255,0.04) 36%, transparent 36.4%, transparent 100%);"
					aria-hidden="true"
				></div>
				<img
					src="/logo-white.png"
					alt=""
					aria-hidden="true"
					class="relative h-[26px] w-auto object-contain"
				/>
			</div>
		{/if}
	</div>

	<div
		class={`pointer-events-none absolute inset-0 ${
			thumbnailUrl
				? "border-b border-border-subtle ring-1 ring-inset ring-black/[0.06]"
				: "ring-1 ring-inset ring-white/10"
		}`}
		aria-hidden="true"
	></div>

	{#if progressPercent !== null && progressPercent > 0}
		<div
			class="pointer-events-none absolute inset-x-0 bottom-0 h-[4px] bg-black/30"
			aria-hidden="true"
		>
			<div
				class="h-full w-full origin-left bg-info-accent"
				style={`transform: scaleX(${Math.min(1, Math.max(0, progressPercent / 100))})`}
			></div>
		</div>
	{/if}
</div>
