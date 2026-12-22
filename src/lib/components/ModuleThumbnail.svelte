<script lang="ts">
	type Props = {
		thumbnailUrl?: string | null;
		progressPercent?: number | null;
	};

	let { thumbnailUrl = null, progressPercent = null }: Props = $props();
</script>

<div class="relative h-[118px] w-full shrink-0 overflow-hidden rounded-[4px] bg-[#072056]">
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
		class={`pointer-events-none absolute inset-0 rounded-[4px] ${
			thumbnailUrl ? "border border-border-subtle" : "ring-1 ring-inset ring-white/10"
		}`}
		aria-hidden="true"
	></div>

	{#if progressPercent !== null && progressPercent > 0}
		<div
			class="pointer-events-none absolute inset-x-0 bottom-0 h-[3px] bg-black/20"
			aria-hidden="true"
		>
			<div
				class="h-full bg-info-accent"
				style={`width: ${progressPercent}%`}
			></div>
		</div>
	{/if}
</div>
