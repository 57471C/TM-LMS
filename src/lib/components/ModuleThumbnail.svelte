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
</script>

{#if thumbnailUrl}
	<img
		src={thumbnailUrl}
		alt={title}
		class="aspect-video w-full object-cover"
	/>
{:else}
	<div
		class="relative flex min-h-[164px] w-full flex-col justify-between gap-3 overflow-hidden bg-gradient-to-br from-navy-dark via-navy to-navy-light p-4"
	>
		<!-- Top safety-yellow accent bar -->
		<div class="h-[3px] w-full bg-alert-yellow absolute top-0 left-0 right-0"></div>

		<!-- Subtle technical grid texture -->
		<div
			aria-hidden="true"
			class="pointer-events-none absolute inset-0 opacity-[0.07]"
			style="background-image: linear-gradient(to right, rgba(255,255,255,0.6) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.6) 1px, transparent 1px); background-size: 24px 24px;"
		></div>

		<!-- Header: Logo + DocID -->
		<div class="relative flex flex-wrap items-start justify-between gap-2 pt-0.5">
			<img
				src="/logo-white.png"
				alt=""
				class="h-[18px] w-auto max-w-[120px] shrink-0 object-contain object-left opacity-95"
			/>
			<span
				dir="auto"
				class="min-w-0 rounded bg-white/12 px-2 py-0.5 font-mono text-[11px] font-medium text-white/90 tabular-nums [overflow-wrap:anywhere]"
			>
				{docId}
			</span>
		</div>

		<!-- Center: Full Module Title (no truncation) -->
		<h2
			dir="auto"
			class="relative font-display text-[16px] font-semibold leading-[1.35] tracking-[-0.01em] text-white whitespace-pre-line [overflow-wrap:anywhere]"
		>
			{title}
		</h2>

		<!-- Footer: Video marker + checkpoint count -->
		<div class="relative flex flex-wrap items-center justify-between gap-2 border-t border-white/15 pt-2.5 text-[11px] font-medium text-white/80 tabular-nums">
			<span class="inline-flex items-center gap-1.5">
				<span class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-white/15 text-white">
					<Play class="h-2.5 w-2.5 fill-current" strokeWidth={2} aria-hidden="true" />
				</span>
				<span>Training Video</span>
			</span>
			{#if segmentCount > 0}
				<span>
					{segmentCount} {segmentCount === 1 ? "checkpoint" : "checkpoints"}
				</span>
			{/if}
		</div>
	</div>
{/if}
