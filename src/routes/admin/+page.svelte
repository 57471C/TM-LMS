<script lang="ts">
	import { onMount } from "svelte";
	import { api } from "$lib/http";

	type ModuleRow = {
		id: string;
		doc_id: string;
		title: string;
		work_area: string | null;
		visible: boolean;
		video_filename: string;
	};
	type ExceptionRow = {
		id: string;
		staff_id: string | null;
		kind: string;
		message: string;
		created_at: string;
		resolved_at: string | null;
	};
	type DraftQuestion = { prompt: string; choices: string; correct_index: number };
	type DraftSegment = {
		title: string;
		start_seconds: number;
		gate_seconds: number;
		questions: DraftQuestion[];
	};

	let ready = $state(false);
	let error = $state("");
	let notice = $state("");
	let videoPath = $state("");
	let staffBase = $state("");
	let staffEndpoint = $state("");
	let staffKey = $state("");
	let staffKeySet = $state(false);
	let maintenance = $state(false);
	let forceBuild = $state(false);
	let updating = $state(false);
	let updateLog = $state("");
	let countdown = $state(0);
	let modules = $state<ModuleRow[]>([]);
	let exceptions = $state<ExceptionRow[]>([]);
	let docId = $state("");
	let title = $state("");
	let workArea = $state("");
	let filename = $state("sample.mp4");
	let visible = $state(true);
	let editing = $state<string | null>(null);
	let segments = $state<DraftSegment[]>([blankSegment()]);

	function blankSegment(): DraftSegment {
		return {
			title: "",
			start_seconds: 0,
			gate_seconds: 1,
			questions: [{ prompt: "", choices: "", correct_index: 0 }],
		};
	}

	async function load() {
		await api("/api/admin/me");
		ready = true;
		const settings = await api<{
			video_base_path: string;
			staff_api_base: string;
			staff_api_endpoint: string;
			staff_api_key_set: boolean;
			maintenance: boolean;
		}>("/api/admin/settings");
		videoPath = settings.video_base_path;
		staffBase = settings.staff_api_base;
		staffEndpoint = settings.staff_api_endpoint;
		staffKeySet = settings.staff_api_key_set;
		maintenance = settings.maintenance;
		staffKey = "";
		modules = await api<ModuleRow[]>("/api/admin/modules");
		exceptions = await api<ExceptionRow[]>("/api/admin/exceptions");
	}

	onMount(() => {
		void load().catch(() => {
			window.location.href = "/admin/login";
		});
	});

	async function savePath(event: Event) {
		event.preventDefault();
		error = "";
		try {
			const saved = await api<{ video_base_path: string }>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({ video_base_path: videoPath }),
			});
			videoPath = saved.video_base_path;
			notice = "Video folder saved.";
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the folder";
		}
	}

	async function setMaintenance(enabled: boolean) {
		error = "";
		try {
			const saved = await api<{ maintenance: boolean }>("/api/admin/maintenance", {
				method: "POST",
				body: JSON.stringify({ enabled }),
			});
			maintenance = saved.maintenance;
			notice = saved.maintenance ? "Maintenance mode is on." : "Maintenance mode is off.";
			if (!saved.maintenance) {
				updateLog = "";
				countdown = 0;
			}
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not change maintenance mode";
		}
	}

	async function runUpdate() {
		error = "";
		notice = "";
		updateLog = "";
		countdown = 0;
		updating = true;
		try {
			const result = await api<{
				success: boolean;
				output: string;
				restarting: boolean;
				message: string;
			}>("/api/admin/update", {
				method: "POST",
				body: JSON.stringify({ force: forceBuild }),
			});
			updateLog = result.output || "";
			if (result.success && result.restarting) {
				notice = result.message;
				await countdownThenReload();
			} else {
				error = result.message || "Update failed";
			}
		} catch (err) {
			error = err instanceof Error ? err.message : "Update failed";
		} finally {
			updating = false;
		}
	}

	async function countdownThenReload() {
		for (let left = 5; left > 0; left -= 1) {
			countdown = left;
			await new Promise((resolve) => setTimeout(resolve, 1000));
		}
		countdown = 0;
		notice = "Waiting for the server…";
		for (;;) {
			try {
				const res = await fetch("/api/health");
				if (res.ok) {
					window.location.reload();
					return;
				}
			} catch {
				// The process is down until the unit or wrapper starts it again.
			}
			await new Promise((resolve) => setTimeout(resolve, 1000));
		}
	}

	async function saveStaffApi(event: Event) {
		event.preventDefault();
		error = "";
		try {
			const saved = await api<{
				staff_api_base: string;
				staff_api_endpoint: string;
				staff_api_key_set: boolean;
			}>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({
					staff_api_base: staffBase,
					staff_api_endpoint: staffEndpoint,
					staff_api_key: staffKey,
				}),
			});
			staffBase = saved.staff_api_base;
			staffEndpoint = saved.staff_api_endpoint;
			staffKeySet = saved.staff_api_key_set;
			staffKey = "";
			notice = "Staff API saved.";
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the Staff API";
		}
	}

	async function toggle(item: ModuleRow) {
		error = "";
		try {
			await api(`/api/admin/modules/${item.id}/visible`, {
				method: "POST",
				body: JSON.stringify({ visible: !item.visible }),
			});
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not update visibility";
		}
	}

	async function retry(item: ExceptionRow) {
		error = "";
		try {
			await api(`/api/admin/exceptions/${item.id}/retry`, { method: "POST" });
			notice = "Retry succeeded.";
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Retry failed";
		}
	}

	async function edit(item: ModuleRow) {
		error = "";
		try {
			const detail = await api<{
				id: string;
				doc_id: string;
				title: string;
				work_area: string | null;
				visible: boolean;
				video_filename: string;
				segments: {
					title: string;
					start_seconds: number;
					gate_seconds: number;
					questions: { prompt: string; choices: string[]; correct_index: number }[];
				}[];
			}>(`/api/admin/modules/${item.id}`);
			editing = detail.id;
			docId = detail.doc_id;
			title = detail.title;
			workArea = detail.work_area ?? "";
			filename = detail.video_filename;
			visible = detail.visible;
			segments = detail.segments.map((segment) => ({
				title: segment.title,
				start_seconds: segment.start_seconds,
				gate_seconds: segment.gate_seconds,
				questions: segment.questions.map((question) => ({
					prompt: question.prompt,
					choices: question.choices.join(", "),
					correct_index: question.correct_index,
				})),
			}));
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not open the module";
		}
	}

	function resetForm() {
		editing = null;
		docId = "";
		title = "";
		workArea = "";
		filename = "sample.mp4";
		visible = true;
		segments = [blankSegment()];
	}

	async function saveModule(event: Event) {
		event.preventDefault();
		error = "";
		try {
			await api("/api/admin/modules", {
				method: "POST",
				body: JSON.stringify({
					id: editing,
					doc_id: docId,
					title,
					work_area: workArea || null,
					visible,
					video_filename: filename,
					segments: segments.map((segment) => ({
						title: segment.title,
						start_seconds: Number(segment.start_seconds),
						gate_seconds: Number(segment.gate_seconds),
						questions: segment.questions.map((question) => ({
							prompt: question.prompt,
							choices: question.choices.split(",").map((choice) => choice.trim()).filter(Boolean),
							correct_index: Number(question.correct_index),
						})),
					})),
				}),
			});
			notice = editing ? "Module updated." : "Module created.";
			resetForm();
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the module";
		}
	}

	async function logout() {
		await api("/api/admin/logout", { method: "POST" });
		window.location.href = "/admin/login";
	}
</script>

{#if ready}
	<div class="flex items-baseline justify-between gap-4">
		<h1 class="text-3xl font-semibold">Admin</h1>
		<button type="button" class="text-sm text-paper/70" onclick={() => void logout()}>Log out</button>
	</div>
	{#if notice}<p class="mt-3 text-moss">{notice}</p>{/if}
	{#if error}<p class="mt-3 text-amber">{error}</p>{/if}

	<form class="mt-6 rounded-md bg-paper p-4 text-ink" onsubmit={savePath}>
		<label class="grid gap-1 text-sm font-semibold" for="path">
			Video folder
			<input id="path" class="border border-line px-3 py-2 font-normal" bind:value={videoPath} />
		</label>
		<button type="submit" class="mt-3 bg-ink px-3 py-2 text-paper">Save folder</button>
	</form>

	<form class="mt-4 rounded-md bg-paper p-4 text-ink" onsubmit={saveStaffApi}>
		<h2 class="text-lg font-semibold">Staff API</h2>
		<p class="mt-1 text-sm text-ink/70">
			Used to check a StaffID. The key is saved on the server and is not shown again.
		</p>
		<label class="mt-3 grid gap-1 text-sm font-semibold" for="staff-base">
			Base URL
			<input id="staff-base" class="border border-line px-3 py-2 font-normal" bind:value={staffBase} />
		</label>
		<label class="mt-3 grid gap-1 text-sm font-semibold" for="staff-endpoint">
			Endpoint
			<input id="staff-endpoint" class="border border-line px-3 py-2 font-normal" bind:value={staffEndpoint} />
		</label>
		<label class="mt-3 grid gap-1 text-sm font-semibold" for="staff-key">
			API key
			<input
				id="staff-key"
				class="border border-line px-3 py-2 font-normal"
				type="password"
				autocomplete="off"
				bind:value={staffKey}
				placeholder={staffKeySet ? "Saved. Enter a new key to replace it." : "Required before live lookup"}
			/>
		</label>
		{#if staffKeySet}
			<p class="mt-2 text-sm">A key is saved.</p>
		{/if}
		<button type="submit" class="mt-3 bg-ink px-3 py-2 text-paper">Save Staff API</button>
	</form>

	<section class="mt-4 rounded-md bg-paper p-4 text-ink">
		<h2 class="text-lg font-semibold">Maintenance</h2>
		<label class="mt-3 flex items-center gap-2 text-sm font-semibold" for="maintenance">
			<input
				id="maintenance"
				type="checkbox"
				checked={maintenance}
				disabled={updating}
				onchange={() => void setMaintenance(!maintenance)}
			/>
			Maintenance mode
		</label>
		{#if maintenance}
			<label class="mt-3 flex items-center gap-2 text-sm" for="force-build">
				<input id="force-build" type="checkbox" bind:checked={forceBuild} disabled={updating} />
				Force npm install and cargo build
			</label>
			<button
				type="button"
				class="mt-3 bg-ink px-3 py-2 text-paper disabled:opacity-60"
				onclick={() => void runUpdate()}
				disabled={updating}
			>
				{updating ? "Running…" : "Pull, Build & Restart"}
			</button>
			{#if updating}
				<p class="mt-3 text-sm">Running. The log appears here when the update finishes.</p>
			{/if}
			{#if countdown > 0}
				<p class="mt-3 text-sm">Reloading in {countdown}s.</p>
			{/if}
			{#if updateLog}
				<pre class="mt-3 max-h-80 overflow-auto whitespace-pre-wrap border border-line bg-floor p-3 text-xs text-paper">{updateLog}</pre>
			{/if}
		{/if}
	</section>

	<h2 class="mt-8 text-xl font-semibold">Exceptions</h2>
	{#if exceptions.length === 0}
		<p class="mt-2 text-paper/70">No exceptions.</p>
	{/if}
	<ul class="mt-3 grid gap-2">
		{#each exceptions as item}
			<li class="rounded-md border border-white/10 px-3 py-3">
				<p class="text-sm text-paper/60">{item.kind} · {item.staff_id ?? "—"} · {item.resolved_at ? "resolved" : "open"}</p>
				<p class="mt-1">{item.message}</p>
				{#if !item.resolved_at}
					<button type="button" class="mt-2 bg-amber px-3 py-1 font-semibold text-ink" onclick={() => void retry(item)}>
						Retry
					</button>
				{/if}
			</li>
		{/each}
	</ul>

	<h2 class="mt-8 text-xl font-semibold">Modules</h2>
	<ul class="mt-3 grid gap-2">
		{#each modules as item}
			<li class="flex flex-wrap items-center justify-between gap-3 rounded-md bg-paper px-3 py-3 text-ink">
				<div>
					<p class="font-semibold">{item.title}</p>
					<p class="text-sm text-ink/70">{item.doc_id} · {item.work_area ?? "All areas"} · {item.video_filename}</p>
				</div>
				<div class="flex gap-2">
					<button type="button" class="border border-line px-3 py-1" onclick={() => void edit(item)}>Edit</button>
					<button type="button" class="bg-ink px-3 py-1 text-paper" onclick={() => void toggle(item)}>
						{item.visible ? "Hide" : "Show"}
					</button>
				</div>
			</li>
		{/each}
	</ul>

	<form class="mt-8 grid gap-3 rounded-md border border-white/10 p-4" onsubmit={saveModule}>
		<h2 class="text-xl font-semibold">{editing ? "Edit module" : "New module"}</h2>
		<label class="grid gap-1 text-sm">DocID <input class="border border-line bg-paper px-2 py-1 text-ink" bind:value={docId} /></label>
		<label class="grid gap-1 text-sm">Title <input class="border border-line bg-paper px-2 py-1 text-ink" bind:value={title} /></label>
		<label class="grid gap-1 text-sm">Work area (blank = all) <input class="border border-line bg-paper px-2 py-1 text-ink" bind:value={workArea} /></label>
		<label class="grid gap-1 text-sm">MP4 file name <input class="border border-line bg-paper px-2 py-1 text-ink" bind:value={filename} /></label>
		<label class="flex items-center gap-2 text-sm"><input type="checkbox" bind:checked={visible} /> Visible</label>
		{#each segments as segment, sIndex}
			<fieldset class="grid gap-2 border border-white/10 p-3">
				<legend class="px-1 text-sm">Segment {sIndex + 1}</legend>
				<input class="border border-line bg-paper px-2 py-1 text-ink" placeholder="Title" bind:value={segment.title} />
				<div class="flex gap-2">
					<label class="text-sm">Start <input class="w-24 border border-line bg-paper px-2 py-1 text-ink" type="number" step="0.1" bind:value={segment.start_seconds} /></label>
					<label class="text-sm">Gate <input class="w-24 border border-line bg-paper px-2 py-1 text-ink" type="number" step="0.1" bind:value={segment.gate_seconds} /></label>
				</div>
				{#each segment.questions as question}
					<input class="border border-line bg-paper px-2 py-1 text-ink" placeholder="Question" bind:value={question.prompt} />
					<input class="border border-line bg-paper px-2 py-1 text-ink" placeholder="Choices, comma separated" bind:value={question.choices} />
					<label class="text-sm">Correct index <input class="w-20 border border-line bg-paper px-2 py-1 text-ink" type="number" bind:value={question.correct_index} /></label>
				{/each}
				<button
					type="button"
					class="w-fit text-sm text-amber"
					onclick={() => segment.questions.push({ prompt: "", choices: "", correct_index: 0 })}
				>
					Add question
				</button>
			</fieldset>
		{/each}
		<button type="button" class="w-fit text-sm text-amber" onclick={() => segments.push(blankSegment())}>
			Add segment
		</button>
		<div class="flex gap-2">
			<button type="submit" class="bg-amber px-4 py-2 font-semibold text-ink">Save module</button>
			{#if editing}
				<button type="button" class="px-4 py-2" onclick={resetForm}>Cancel edit</button>
			{/if}
		</div>
	</form>
{/if}
