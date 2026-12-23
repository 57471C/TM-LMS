<script lang="ts">
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		ArrowLeft,
		CheckCircle2,
		Eraser,
		Loader2,
	} from "lucide-svelte";
	import { ACKNOWLEDGMENT_TEXT, buildCertificate } from "$lib/certificate";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import {
		bytesToBase64,
		formatChoices,
		learnerModuleTitle,
		type CompletionResult,
		type Review,
	} from "$lib/player";
	import { loadStaff } from "$lib/staff";

	const moduleId = $derived(page.params.id ?? "");

	let review = $state<Review | null>(null);
	let error = $state("");
	let result = $state<CompletionResult | null>(null);
	let pending = $state(false);
	let confirmed = $state(false);
	let drew = $state(false);
	let canvas = $state<HTMLCanvasElement | null>(null);
	let drawing = false;
	let strokeDistance = 0;
	let lastPoint: { x: number; y: number } | null = null;
	const MIN_STROKE_PX = 16;
	let ctx: CanvasRenderingContext2D | null = null;
	let canvasCssW = 640;
	let canvasCssH = 180;

	function applyStrokeStyle() {
		if (!ctx) return;
		ctx.lineWidth = 2.5;
		ctx.lineCap = "round";
		ctx.strokeStyle = "#0F172A";
	}

	function syncCanvasSize(force = false) {
		if (!canvas || (drew && !force)) return;
		const rect = canvas.getBoundingClientRect();
		if (rect.width <= 0 || rect.height <= 0) return;
		const dpr = Math.max(1, window.devicePixelRatio || 1);
		canvasCssW = rect.width;
		canvasCssH = rect.height;
		canvas.width = Math.max(1, Math.round(rect.width * dpr));
		canvas.height = Math.max(1, Math.round(rect.height * dpr));
		ctx = canvas.getContext("2d");
		if (!ctx) return;
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
		applyStrokeStyle();
	}

	onMount(async () => {
		const staff = loadStaff();
		if (!staff) {
			window.location.href = "/";
			return;
		}
		try {
			review = await api<Review>(
				`/api/modules/${moduleId}/review?staff_id=${encodeURIComponent(staff.staff_id)}`,
			);
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not load the completion summary";
		}
	});

	$effect(() => {
		if (!canvas) return;
		syncCanvasSize(true);
		const observer = new ResizeObserver(() => {
			syncCanvasSize(false);
		});
		observer.observe(canvas);
		return () => observer.disconnect();
	});

	function point(event: PointerEvent) {
		if (!canvas) return { x: 0, y: 0 };
		const rect = canvas.getBoundingClientRect();
		return {
			x: event.clientX - rect.left,
			y: event.clientY - rect.top,
		};
	}

	function down(event: PointerEvent) {
		if (!ctx || !canvas) return;
		drawing = true;
		canvas.setPointerCapture(event.pointerId);
		const p = point(event);
		lastPoint = p;
		ctx.beginPath();
		ctx.moveTo(p.x, p.y);
	}

	function move(event: PointerEvent) {
		if (!drawing || !ctx) return;
		const p = point(event);
		if (lastPoint) {
			strokeDistance += Math.hypot(p.x - lastPoint.x, p.y - lastPoint.y);
			if (strokeDistance >= MIN_STROKE_PX) drew = true;
		}
		lastPoint = p;
		ctx.lineTo(p.x, p.y);
		ctx.stroke();
	}

	function up() {
		drawing = false;
		lastPoint = null;
	}

	function clearCanvas() {
		if (!ctx || !canvas) return;
		ctx.clearRect(0, 0, canvasCssW, canvasCssH);
		drew = false;
		strokeDistance = 0;
		lastPoint = null;
		syncCanvasSize(true);
	}

	async function submit(event: Event) {
		event.preventDefault();
		const staff = loadStaff();
		if (!staff || !review || !canvas) return;
		if (!drew || !confirmed) {
			error = "Draw your signature and tick the acknowledgment box to continue.";
			return;
		}
		pending = true;
		error = "";
		try {
			const signature = canvas.toDataURL("image/png");
			const submittedAt = new Date();
			const pdf = await buildCertificate(review, signature, submittedAt);
			result = await api<CompletionResult>("/api/completions", {
				method: "POST",
				body: JSON.stringify({
					staff_id: staff.staff_id,
					module_id: review.module_id,
					confirmed: true,
					signature_png_base64: signature,
					pdf_base64: bytesToBase64(pdf),
				}),
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the completion record";
		} finally {
			pending = false;
		}
	}
</script>

<!-- Sticky 56px Minimal Lesson Header -->
<header class="sticky top-0 z-20 border-b border-border-subtle bg-surface">
	<div class="mx-auto flex min-h-[56px] max-w-4xl flex-wrap items-center justify-between gap-x-3 gap-y-2 px-4 py-2">
		<a
			href={result ? "/" : `/modules/${moduleId}`}
			class="btn btn-secondary h-[38px] shrink-0 px-3 text-[13px]"
		>
			<ArrowLeft class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
			<span>{result ? "Modules" : "Back to Video"}</span>
		</a>

		{#if review}
			<div class="min-w-0 flex-1 text-center">
				<p class="font-mono text-[11px] text-ink-muted [overflow-wrap:anywhere]">{review.doc_id}</p>
				<p
					dir="auto"
					class="font-display text-[14px] font-semibold leading-[1.3] text-ink [overflow-wrap:anywhere]"
				>
					{learnerModuleTitle(review.title)}
				</p>
			</div>
		{/if}

		<span class="shrink-0 rounded-full border border-compliant-border bg-compliant-bg px-3 py-1 text-[11px] font-semibold text-compliant">
			{result ? "Completed" : "Sign-Off"}
		</span>
	</div>
	<div class="h-1 w-full bg-border-subtle">
		<div class="h-full w-full bg-compliant"></div>
	</div>
</header>

<main class="mx-auto max-w-3xl px-4 py-6">
	{#if error && !review}
		<div
			role="alert"
			class="card-surface flex flex-wrap items-center justify-between gap-4 border-critical-border bg-critical-bg p-5"
		>
			<div>
				<p class="text-[15px] font-semibold text-critical">Unable to load sign-off summary</p>
				<p class="mt-0.5 text-[13px] text-ink-secondary">{error}</p>
			</div>
			<a href={`/modules/${moduleId}`} class="btn btn-secondary h-[44px] px-4 text-[14px]">
				Back to Video
			</a>
		</div>
	{:else if !review}
		<div class="space-y-4">
			<div class="card-surface space-y-3 p-5">
				<div class="skeleton h-5 w-32"></div>
				<div class="skeleton h-7 w-2/3"></div>
				<div class="skeleton h-4 w-1/2"></div>
			</div>
			<div class="card-surface space-y-3 p-5">
				<div class="skeleton h-44 w-full"></div>
			</div>
		</div>
	{:else if result}
		<div class="space-y-5">
			<section class="completion-card rounded-lg border border-compliant-border bg-compliant-bg p-5 sm:p-6">
				<div class="flex items-start gap-3">
					<div class="completion-icon flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-compliant-border bg-surface text-compliant">
						<CheckCircle2 class="h-5 w-5" strokeWidth={2.2} aria-hidden="true" />
					</div>
					<div class="min-w-0 flex-1 space-y-1">
						<h1 class="font-display text-[22px] font-bold text-compliant">
							Training Module Complete
						</h1>
						<p dir="auto" class="text-[15px] leading-[1.55] text-ink [overflow-wrap:anywhere]">
							Congratulations — your completion of <strong>{learnerModuleTitle(review.title)}</strong> for <strong>{review.staff_name}</strong> (<span class="font-mono">{review.staff_id}</span>) has been recorded and filed.
						</p>
					</div>
				</div>

				{#if result.exceptions.length}
					<div class="mt-4 flex items-start gap-2.5 rounded-lg border border-warning-border bg-warning-bg px-4 py-3 text-[13px] text-warning">
						<AlertTriangle class="mt-0.5 h-4 w-4 shrink-0 text-warning-accent" strokeWidth={2} aria-hidden="true" />
						<span>
							An external sync step could not finish right now and has been flagged for WHS Admin. Your completion record is safely saved.
						</span>
					</div>
				{/if}

				<p class="mt-4 text-[13px] text-ink-secondary">
					Need a copy of your certificate? Ask your supervisor or WHS Admin.
				</p>

				<div class="mt-5 flex flex-wrap gap-3">
					<a href="/" class="btn btn-primary h-[44px] px-5 text-[14px]">
						Back to Modules
					</a>
				</div>
			</section>
		</div>
	{:else}
		<div class="space-y-5">
			<!-- Summary Banner -->
			<section class="card-surface border-t-[3px] border-t-navy p-5">
				<p class="font-mono text-[12px] font-medium text-ink-muted [overflow-wrap:anywhere]">
					{review.doc_id} · SIGN-OFF
				</p>
				<h1
					dir="auto"
					class="mt-1 font-display text-[24px] font-bold leading-[1.25] tracking-[-0.02em] text-ink [overflow-wrap:anywhere]"
				>
					{learnerModuleTitle(review.title)}
				</h1>
				<p dir="auto" class="mt-1 text-[14px] text-ink-secondary [overflow-wrap:anywhere]">
					{review.staff_name} · <span class="font-mono">{review.staff_id}</span> · {review.work_area || "All areas"}
				</p>
			</section>

			<!-- Checkpoint Q&A Review -->
			{#if review.segments.length > 0}
				<ol class="space-y-3">
					{#each review.segments as segment}
						<li class="card-surface border-border p-4 sm:p-5 space-y-3">
							<div class="flex flex-wrap items-start justify-between gap-2 border-b border-border-subtle pb-2.5">
								<h2
									dir="auto"
									class="min-w-0 flex-1 font-display text-[16px] font-semibold leading-[1.35] text-ink [overflow-wrap:anywhere]"
								>
									{segment.title}
								</h2>
								<StatusBadge
									tone={segment.result === "tick" ? "compliant" : "critical"}
									label={segment.result === "tick" ? "Passed" : "Not Passed"}
								/>
							</div>

							<div class="space-y-2.5">
								{#each segment.questions as question}
									<div class="min-w-0">
										<p
											dir="auto"
											class="text-[16px] font-medium leading-[1.45] text-ink [overflow-wrap:anywhere]"
										>
											{question.prompt}
										</p>
										<p
											dir="auto"
											class="mt-0.5 text-[14px] text-ink-secondary [overflow-wrap:anywhere]"
										>
											{question.chosen_indices.length > 1 ? "Your answers" : "Your answer"}: {formatChoices(question.choices, question.chosen_indices, "No answer")}
										</p>
									</div>
								{/each}
							</div>
						</li>
					{/each}
				</ol>
			{/if}

			<!-- Signature & Acknowledgment Form -->
			<form class="card-surface border-border p-5 space-y-4" onsubmit={submit}>
				<div class="flex items-center justify-between gap-3">
					<label for="sig-canvas" class="font-display text-[16px] font-semibold text-ink">
						Worker Signature
					</label>
					<button
						type="button"
						onclick={clearCanvas}
						class="btn btn-secondary h-[36px] px-3 text-[12px]"
					>
						<Eraser class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
						<span>Clear Signature</span>
					</button>
				</div>

				<div class="relative overflow-hidden rounded-md border border-border bg-white">
					<canvas
						id="sig-canvas"
						bind:this={canvas}
						width="640"
						height="180"
						class="block h-[180px] w-full cursor-crosshair touch-none bg-white"
						onpointerdown={down}
						onpointermove={move}
						onpointerup={up}
						onpointerleave={up}
						onpointercancel={up}
					></canvas>
					<div class="pointer-events-none absolute inset-x-6 bottom-5 border-b border-dashed border-border"></div>
					{#if !drew}
						<span class="pointer-events-none absolute right-6 bottom-6 left-6 text-[12px] leading-[1.3] text-ink-disabled">
							Sign above this line with mouse, stylus, or finger
						</span>
					{/if}
				</div>

				<label class="ack-card flex min-h-[44px] cursor-pointer items-start gap-3 rounded-lg border border-border-subtle bg-canvas p-3.5 transition-[background-color,border-color,transform,scale] duration-150 ease-[var(--ease-out)] active:scale-[0.98]">
					<input
						type="checkbox"
						bind:checked={confirmed}
						class="mt-1 h-5 w-5 shrink-0 accent-navy"
					/>
					<span class="text-[15px] leading-[1.55] text-ink">
						{ACKNOWLEDGMENT_TEXT}
					</span>
				</label>

				{#if error}
					<p role="alert" class="rounded-md border border-critical-border bg-critical-bg px-3.5 py-2.5 text-[13px] font-medium text-critical">
						{error}
					</p>
				{/if}

				<button
					type="submit"
					disabled={pending || !drew || !confirmed}
					class="btn btn-success h-[44px] w-full px-5 text-[14px] sm:w-auto"
				>
					{#if pending}
						<Loader2 class="h-4 w-4 animate-spin" strokeWidth={2} aria-hidden="true" />
						<span>Saving &amp; Issuing Certificate…</span>
					{:else}
						<CheckCircle2 class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
						<span>Save &amp; Issue Certificate</span>
					{/if}
				</button>
			</form>
		</div>
	{/if}
</main>

<style>
	.completion-card {
		opacity: 1;
		transform: translateY(0) scale(1);
		transition:
			opacity var(--duration-overlay) var(--ease-out),
			transform var(--duration-overlay) var(--ease-out);
	}

	.completion-icon {
		opacity: 1;
		transform: scale(1);
		transition:
			opacity var(--duration-overlay) var(--ease-out) 60ms,
			transform var(--duration-overlay) var(--ease-out) 60ms;
	}

	@starting-style {
		.completion-card {
			opacity: 0;
			transform: translateY(8px) scale(0.97);
		}

		.completion-icon {
			opacity: 0;
			transform: scale(0.86);
		}
	}

	@media (hover: hover) and (pointer: fine) {
		.ack-card:hover {
			border-color: var(--color-border);
			background-color: var(--color-surface-alt);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.ack-card:active {
			transform: none;
			scale: none;
		}

		.completion-card,
		.completion-icon {
			transform: none;
			transition: opacity 150ms ease;
			transition-delay: 0ms;
		}

		@starting-style {
			.completion-card,
			.completion-icon {
				opacity: 0;
				transform: none;
			}
		}
	}
</style>
