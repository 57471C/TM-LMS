<script lang="ts">
	import { Play } from "lucide-svelte";

	type Props = {
		title: string;
		docId: string;
		segmentCount?: number;
		thumbnailUrl?: string | null;
	};

	let {
		title,
		docId,
		segmentCount = 0,
		thumbnailUrl = null,
	}: Props = $props();

	const splashStyle =
		"background-image: url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='64' viewBox='0 0 120 64'%3E%3Ctext x='6' y='24' font-family='Arial Black, Arial, sans-serif' font-weight='900' font-style='italic' font-size='18' fill='%23C0C0C0' fill-opacity='0.06'%3ETM%3C/text%3E%3Ctext x='66' y='24' font-family='Arial Black, Arial, sans-serif' font-weight='900' font-style='italic' font-size='18' fill='%23C0C0C0' fill-opacity='0.06'%3ETM%3C/text%3E%3Ctext x='36' y='56' font-family='Arial Black, Arial, sans-serif' font-weight='900' font-style='italic' font-size='18' fill='%23C0C0C0' fill-opacity='0.06'%3ETM%3C/text%3E%3Ctext x='96' y='56' font-family='Arial Black, Arial, sans-serif' font-weight='900' font-style='italic' font-size='18' fill='%23C0C0C0' fill-opacity='0.06'%3ETM%3C/text%3E%3C/svg%3E\"); background-repeat: repeat;";
</script>

{#if thumbnailUrl}
	<img
		src={thumbnailUrl}
		alt={title}
		class="aspect-video w-full object-cover"
	/>
{:else}
	<div
		class="flex min-h-[186px] w-full flex-col justify-between bg-navy px-5 py-4 text-white"
		style={splashStyle}
	>
		<div class="flex flex-wrap items-center justify-between gap-2 text-[12px] text-silver tabular-nums">
			<span dir="auto" class="min-w-0 font-mono [overflow-wrap:anywhere]">
				{docId}
			</span>
			{#if segmentCount > 0}
				<span class="shrink-0 font-sans font-medium">
					{segmentCount} {segmentCount === 1 ? "checkpoint" : "checkpoints"}
				</span>
			{/if}
		</div>

		<div class="flex flex-col items-center gap-3 py-3 text-center">
			<img
				src="/logo-white.png"
				alt=""
				class="h-[28px] w-auto object-contain opacity-100"
			/>
			<div class="h-px w-14 bg-silver/55" aria-hidden="true"></div>
			<h2
				dir="auto"
				class="font-display text-[16px] font-semibold leading-[1.3] tracking-[-0.01em] text-white whitespace-pre-line [overflow-wrap:anywhere]"
			>
				{title}
			</h2>
		</div>

		<div class="flex items-center justify-center gap-1.5 text-[12px] font-medium text-industrial-grey">
			<span class="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-white/15 text-white">
				<Play class="h-2.5 w-2.5 fill-current" strokeWidth={2} aria-hidden="true" />
			</span>
			<span>Training Video</span>
		</div>
	</div>
{/if}
