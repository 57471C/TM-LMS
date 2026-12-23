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
	let mounted = $state(false);
	let unmountTimer: ReturnType<typeof setTimeout> | null = null;

	$effect(() => {
		if (open) {
			if (unmountTimer) {
				clearTimeout(unmountTimer);
				unmountTimer = null;
			}
			mounted = true;
			return;
		}
		if (!mounted) return;
		unmountTimer = setTimeout(() => {
			unmountTimer = null;
			mounted = false;
		}, 160);
		return () => {
			if (unmountTimer) {
				clearTimeout(unmountTimer);
				unmountTimer = null;
			}
		};
	});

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

{#if mounted}
	<div
		data-open={open ? "true" : "false"}
		inert={!open}
		class="modal-backdrop fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-2.5 sm:p-4 backdrop-blur-[2px]"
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
			class={`modal-panel relative z-10 flex w-full ${maxWidth} max-h-[94vh] flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-[0_25px_50px_-12px_rgba(2,22,61,0.25)] outline-none`}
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
	.modal-backdrop {
		opacity: 0;
		transition: opacity var(--duration-fast) var(--ease-out);
	}

	.modal-backdrop[data-open="true"] {
		opacity: 1;
		transition: opacity 180ms var(--ease-out);
	}

	.modal-panel {
		opacity: 0;
		transform: scale(0.95);
		transform-origin: center;
		transition:
			opacity var(--duration-fast) var(--ease-out),
			transform var(--duration-fast) var(--ease-out);
	}

	.modal-backdrop[data-open="true"] .modal-panel {
		opacity: 1;
		transform: scale(1);
		transition:
			opacity var(--duration-base) var(--ease-out),
			transform var(--duration-base) var(--ease-out);
	}

	@starting-style {
		.modal-backdrop[data-open="true"] {
			opacity: 0;
		}

		.modal-backdrop[data-open="true"] .modal-panel {
			opacity: 0;
			transform: scale(0.95);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.modal-backdrop,
		.modal-backdrop[data-open="true"] {
			transition: opacity 150ms ease;
		}

		.modal-panel,
		.modal-backdrop[data-open="true"] .modal-panel {
			transform: none;
			transition: opacity 150ms ease;
		}

		@starting-style {
			.modal-backdrop[data-open="true"],
			.modal-backdrop[data-open="true"] .modal-panel {
				opacity: 0;
				transform: none;
			}
		}
	}
</style>
