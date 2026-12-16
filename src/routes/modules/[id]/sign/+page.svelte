<script lang="ts">
	import { page } from "$app/state";
	import { onMount } from "svelte";
	import { buildCertificate } from "$lib/certificate";
	import { api } from "$lib/http";
	import { bytesToBase64, type CompletionResult, type Review } from "$lib/player";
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
	let ctx: CanvasRenderingContext2D | null = null;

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
			error = err instanceof Error ? err.message : "Could not load the summary";
		}
	});

	$effect(() => {
		if (!canvas) return;
		ctx = canvas.getContext("2d");
		if (!ctx) return;
		ctx.lineWidth = 2.5;
		ctx.lineCap = "round";
		ctx.strokeStyle = "#1a1c16";
	});

	function point(event: PointerEvent) {
		if (!canvas) return { x: 0, y: 0 };
		const rect = canvas.getBoundingClientRect();
		return {
			x: ((event.clientX - rect.left) / rect.width) * canvas.width,
			y: ((event.clientY - rect.top) / rect.height) * canvas.height,
		};
	}

	function down(event: PointerEvent) {
		if (!ctx || !canvas) return;
		drawing = true;
		drew = true;
		canvas.setPointerCapture(event.pointerId);
		const p = point(event);
		ctx.beginPath();
		ctx.moveTo(p.x, p.y);
	}

	function move(event: PointerEvent) {
		if (!drawing || !ctx) return;
		const p = point(event);
		ctx.lineTo(p.x, p.y);
		ctx.stroke();
	}

	function up() {
		drawing = false;
	}

	function clearCanvas() {
		if (!ctx || !canvas) return;
		ctx.clearRect(0, 0, canvas.width, canvas.height);
		drew = false;
	}

	async function submit(event: Event) {
		event.preventDefault();
		const staff = loadStaff();
		if (!staff || !review || !canvas) return;
		if (!drew || !confirmed) {
			error = "Draw your signature and confirm the record.";
			return;
		}
		pending = true;
		error = "";
		try {
			const signature = canvas.toDataURL("image/png");
			const pdf = await buildCertificate(review, signature, new Date());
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
			const blob = new Blob([Uint8Array.from(pdf)], { type: "application/pdf" });
			const url = URL.createObjectURL(blob);
			const link = document.createElement("a");
			link.href = url;
			link.download = `${review.doc_id}-${review.staff_id}.pdf`;
			link.click();
			URL.revokeObjectURL(url);
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the record";
		} finally {
			pending = false;
		}
	}
</script>

{#if error && !review}
	<p class="rounded-md bg-brick/20 px-4 py-3">{error}</p>
	<a class="mt-4 inline-block text-amber" href={`/modules/${moduleId}`}>Back to the video</a>
{:else if !review}
	<p class="text-paper/70">Loading the summary…</p>
{:else if result}
	<h1 class="text-3xl font-semibold">Record saved</h1>
	<p class="mt-3 text-paper/80">
		{review.title} for {review.staff_name} is stored in TM-LMS. The certificate downloaded to this
		computer.
	</p>
	<ul class="mt-4 grid gap-2 text-sm">
		<li>SWP update: {result.swp_status}</li>
		<li>FileHold upload: {result.filehold_status}</li>
	</ul>
	{#if result.exceptions.length}
		<p class="mt-4 rounded-md bg-paper px-4 py-3 text-ink">
			An external write failed. An admin exception is open. The local record is kept.
		</p>
	{:else if result.swp_status === "skipped" || result.filehold_status === "skipped"}
		<p class="mt-4 text-paper/70">
			SWP or FileHold is not configured in this environment, so that step was skipped.
		</p>
	{/if}
	<a class="mt-6 inline-block bg-amber px-4 py-3 font-semibold text-ink" href="/modules">Back to modules</a>
{:else}
	<p class="text-sm uppercase tracking-wide text-amber">{review.doc_id}</p>
	<h1 class="mt-1 text-3xl font-semibold">Sign-off</h1>
	<p class="mt-2 text-paper/70">{review.staff_name} · {review.work_area || "All areas"}</p>

	<ol class="mt-6 grid gap-3">
		{#each review.segments as segment}
			<li class="rounded-md bg-paper p-4 text-ink">
				<p class="font-semibold">
					{segment.title}
					<span class="font-normal text-pine">{segment.result === "tick" ? "Passed" : "Not passed"}</span>
				</p>
				{#each segment.questions as question}
					<p class="mt-2 text-sm">{question.prompt}</p>
					<p class="text-sm text-ink/70">
						Your answer: {question.choices[question.chosen_index] ?? "No answer"}
					</p>
				{/each}
			</li>
		{/each}
	</ol>

	<form class="mt-6" onsubmit={submit}>
		<p class="font-semibold">Signature</p>
		<canvas
			bind:this={canvas}
			width="640"
			height="180"
			class="mt-2 w-full touch-none rounded-md border border-line bg-white"
			onpointerdown={down}
			onpointermove={move}
			onpointerup={up}
			onpointerleave={up}
		></canvas>
		<button type="button" class="mt-2 text-sm text-paper/70" onclick={clearCanvas}>Clear signature</button>
		<label class="mt-4 flex items-start gap-2">
			<input type="checkbox" bind:checked={confirmed} />
			<span>I confirm this record of the module, including the gate results above.</span>
		</label>
		{#if error}
			<p class="mt-3 text-amber">{error}</p>
		{/if}
		<button
			type="submit"
			class="mt-4 bg-amber px-4 py-3 font-semibold text-ink disabled:opacity-50"
			disabled={pending || !drew || !confirmed}
		>
			{pending ? "Saving…" : "Save record"}
		</button>
	</form>
{/if}
