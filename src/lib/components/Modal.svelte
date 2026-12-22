<script lang="ts">
	import type { Snippet } from "svelte";
	import { X } from "lucide-svelte";

	type Props = {
		open: boolean;
		title: string;
		onclose: () => void;
		maxWidth?: string;
		bodyClass?: string;
		children: Snippet;
		footer?: Snippet;
	};

	let {
		open,
		title,
		onclose,
		maxWidth = "max-w-2xl",
		bodyClass = "flex-1 overflow-y-auto p-5",
		children,
		footer,
	}: Props = $props();

	let panelEl = $state<HTMLDivElement | null>(null);

	function onKeydown(event: KeyboardEvent) {
		if (!open) return;
		if (event.key === "Escape") {
			event.preventDefault();
			onclose();
		}
	}

	$effect(() => {
		if (!open || !panelEl) return;
		const previous = document.activeElement as HTMLElement | null;
		panelEl.focus();
		return () => {
			previous?.focus?.();
		};
	});
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-2.5 sm:p-4 backdrop-blur-[2px]"
		role="dialog"
		aria-modal="true"
		aria-labelledby="tm-modal-title"
	>
		<button
			type="button"
			class="fixed inset-0 cursor-default"
			aria-label="Close modal"
			tabindex="-1"
			onclick={onclose}
		></button>

		<div
			bind:this={panelEl}
			tabindex="-1"
			class={`relative z-10 flex w-full ${maxWidth} max-h-[94vh] flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-[0_25px_50px_-12px_rgba(2,22,61,0.25)] outline-none`}
			style="animation: tm-modal-in 200ms var(--ease-out) forwards; transform-origin: center;"
		>
			<header class="flex items-center justify-between gap-4 bg-navy px-5 py-3.5 text-white">
				<h2
					id="tm-modal-title"
					class="text-[12px] font-bold uppercase tracking-[0.06em] text-white"
				>
					{title}
				</h2>
				<button
					type="button"
					aria-label="Close modal"
					onclick={onclose}
					class="btn h-7 w-7 rounded text-industrial-grey hover:bg-white/15"
				>
					<X class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
				</button>
			</header>

			<div class={bodyClass}>
				{@render children()}
			</div>

			{#if footer}
				<footer class="flex flex-wrap items-center justify-end gap-2 border-t border-border bg-canvas px-5 py-3">
					{@render footer()}
				</footer>
			{/if}
		</div>
	</div>
{/if}

<style>
	@keyframes tm-modal-in {
		from {
			opacity: 0;
			transform: scale(0.95);
		}
		to {
			opacity: 1;
			transform: scale(1);
		}
	}
</style>
