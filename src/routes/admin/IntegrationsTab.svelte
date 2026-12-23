<script lang="ts">
	import { Save } from "lucide-svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { toast } from "$lib/toast.svelte";

	type Props = {
		videoPath: string;
		staffBase: string;
		staffEndpoint: string;
		staffKeySet: boolean;
		fileholdEnabled: boolean;
		fileholdFolderPath: string;
		fileholdSchema: string;
		swpSyncEnabled: boolean;
		onerror: (message: string) => void;
		onupdated: (settings: {
			video_base_path?: string;
			staff_api_base?: string;
			staff_api_endpoint?: string;
			staff_api_key_set?: boolean;
			filehold_enabled?: boolean;
			filehold_folder_path?: string;
			filehold_schema?: string;
			swp_sync_enabled?: boolean;
		}) => void;
		onvideopathsaved: () => void;
	};

	let {
		videoPath,
		staffBase,
		staffEndpoint,
		staffKeySet,
		fileholdEnabled,
		fileholdFolderPath,
		fileholdSchema,
		swpSyncEnabled,
		onerror,
		onupdated,
		onvideopathsaved,
	}: Props = $props();

	let draftVideoPath = $state("");
	let draftStaffBase = $state("");
	let draftStaffEndpoint = $state("");
	let staffKey = $state("");
	let draftFileholdEnabled = $state(true);
	let draftFileholdFolderPath = $state("");
	let draftFileholdSchema = $state("");
	let draftSwpSyncEnabled = $state(false);
	let savingPath = $state(false);
	let savingStaffApi = $state(false);
	let savingFilehold = $state(false);
	let savingSwpSync = $state(false);

	$effect(() => {
		draftVideoPath = videoPath;
	});
	$effect(() => {
		draftStaffBase = staffBase;
		draftStaffEndpoint = staffEndpoint;
	});
	$effect(() => {
		draftFileholdEnabled = fileholdEnabled;
		draftFileholdFolderPath = fileholdFolderPath;
		draftFileholdSchema = fileholdSchema;
	});
	$effect(() => {
		draftSwpSyncEnabled = swpSyncEnabled;
	});

	async function savePath(event: Event) {
		event.preventDefault();
		onerror("");
		savingPath = true;
		try {
			const saved = await api<{ video_base_path: string }>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({ video_base_path: draftVideoPath }),
			});
			draftVideoPath = saved.video_base_path;
			onupdated({ video_base_path: saved.video_base_path });
			onvideopathsaved();
			toast.push({
				title: "Video folder saved",
				subtitle: draftVideoPath || "Updated MP4 base path",
				tone: "compliant",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not save the folder");
		} finally {
			savingPath = false;
		}
	}

	async function saveStaffApi(event: Event) {
		event.preventDefault();
		onerror("");
		savingStaffApi = true;
		try {
			const saved = await api<{
				staff_api_base: string;
				staff_api_endpoint: string;
				staff_api_key_set: boolean;
			}>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({
					staff_api_base: draftStaffBase,
					staff_api_endpoint: draftStaffEndpoint,
					staff_api_key: staffKey,
				}),
			});
			draftStaffBase = saved.staff_api_base;
			draftStaffEndpoint = saved.staff_api_endpoint;
			staffKey = "";
			onupdated({
				staff_api_base: saved.staff_api_base,
				staff_api_endpoint: saved.staff_api_endpoint,
				staff_api_key_set: saved.staff_api_key_set,
			});
			toast.push({
				title: "Vision API saved",
				subtitle: "Lookup and filing settings updated on server.",
				tone: "compliant",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not save the Vision API");
		} finally {
			savingStaffApi = false;
		}
	}

	async function saveFileholdSettings(event: Event) {
		event.preventDefault();
		onerror("");
		savingFilehold = true;
		try {
			const saved = await api<{
				filehold_enabled: boolean;
				filehold_folder_path: string;
				filehold_schema: string;
			}>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({
					filehold_enabled: draftFileholdEnabled,
					filehold_folder_path: draftFileholdFolderPath,
					filehold_schema: draftFileholdSchema,
				}),
			});
			draftFileholdEnabled = saved.filehold_enabled;
			draftFileholdFolderPath = saved.filehold_folder_path;
			draftFileholdSchema = saved.filehold_schema;
			onupdated({
				filehold_enabled: saved.filehold_enabled,
				filehold_folder_path: saved.filehold_folder_path,
				filehold_schema: saved.filehold_schema,
			});
			toast.push({
				title: "FileHold settings saved",
				subtitle: draftFileholdEnabled
					? `Filing to ${draftFileholdSchema}`
					: "Certificate uploads paused.",
				tone: "compliant",
			});
		} catch (err) {
			onerror(
				err instanceof Error ? err.message : "Could not save FileHold settings",
			);
		} finally {
			savingFilehold = false;
		}
	}

	async function saveSwpSyncSettings(event: Event) {
		event.preventDefault();
		onerror("");
		savingSwpSync = true;
		try {
			const saved = await api<{ swp_sync_enabled: boolean }>(
				"/api/admin/settings",
				{
					method: "PUT",
					body: JSON.stringify({
						swp_sync_enabled: draftSwpSyncEnabled,
					}),
				},
			);
			draftSwpSyncEnabled = saved.swp_sync_enabled === true;
			onupdated({ swp_sync_enabled: draftSwpSyncEnabled });
			toast.push({
				title: "SWP sync settings saved",
				subtitle: draftSwpSyncEnabled
					? "Completions will write back to SWP."
					: "SWP write-back paused.",
				tone: "compliant",
			});
		} catch (err) {
			onerror(
				err instanceof Error ? err.message : "Could not save SWP sync settings",
			);
		} finally {
			savingSwpSync = false;
		}
	}
</script>

<div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
	<form class="card-surface space-y-4 border-border p-5" onsubmit={savePath}>
		<div>
			<h2 class="font-display text-[16px] font-semibold text-ink">Video Storage Folder</h2>
			<p class="mt-0.5 text-[13px] text-ink-secondary">
				Base folder outside the repo where MP4 training videos live.
			</p>
		</div>
		<div>
			<label for="path" class="mb-1 block text-[12px] font-semibold text-ink">
				Video Base Path
			</label>
			<input
				id="path"
				type="text"
				bind:value={draftVideoPath}
				class="field-input h-[40px] font-mono text-[13px]"
			/>
		</div>
		<button
			type="submit"
			disabled={savingPath}
			class="btn btn-primary h-[36px] px-4 text-[12px]"
		>
			<Save class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
			<span>{savingPath ? "Saving…" : "Save Folder"}</span>
		</button>
	</form>

	<form class="card-surface space-y-4 border-border p-5" onsubmit={saveStaffApi}>
		<div class="flex items-start justify-between gap-2">
			<div>
				<h2 class="font-display text-[16px] font-semibold text-ink">Vision API</h2>
				<p class="mt-0.5 text-[13px] text-ink-secondary">
					Powers StaffID verification, SWP DocID lookup, and FileHold PDF filing. Saved keys are not displayed again.
				</p>
			</div>
			{#if staffKeySet}
				<StatusBadge tone="compliant" label="Key Saved" />
			{:else}
				<StatusBadge tone="warning" label="No Key" />
			{/if}
		</div>

		<div>
			<label for="staff-base" class="mb-1 block text-[12px] font-semibold text-ink">
				Base URL
			</label>
			<input
				id="staff-base"
				type="text"
				bind:value={draftStaffBase}
				class="field-input h-[40px] text-[13px]"
			/>
		</div>

		<div>
			<label for="staff-endpoint" class="mb-1 block text-[12px] font-semibold text-ink">
				Endpoint
			</label>
			<input
				id="staff-endpoint"
				type="text"
				bind:value={draftStaffEndpoint}
				class="field-input h-[40px] text-[13px]"
			/>
		</div>

		<div>
			<label for="staff-key" class="mb-1 block text-[12px] font-semibold text-ink">
				API Key
			</label>
			<input
				id="staff-key"
				type="password"
				autocomplete="off"
				bind:value={staffKey}
				placeholder={staffKeySet ? "Saved. Enter a new key to replace it." : "Required before live lookup"}
				class="field-input h-[40px] text-[13px]"
			/>
		</div>

		<button
			type="submit"
			disabled={savingStaffApi}
			class="btn btn-primary h-[36px] px-4 text-[12px]"
		>
			<Save class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
			<span>{savingStaffApi ? "Saving…" : "Save Vision API"}</span>
		</button>
	</form>

	<form class="card-surface space-y-4 border-border p-5 lg:col-span-2" onsubmit={saveFileholdSettings}>
		<div class="flex flex-wrap items-start justify-between gap-2">
			<div>
				<h2 class="font-display text-[16px] font-semibold text-ink">FileHold PDF Filing</h2>
				<p class="mt-0.5 text-[13px] text-ink-secondary">
					Files completed certificates to FileHold via <code class="font-mono text-[12px]">AddFileHoldDocument</code> using the saved Vision API key.
				</p>
			</div>
			{#if !staffKeySet}
				<StatusBadge tone="warning" label="Needs Vision Key" />
			{:else if draftFileholdEnabled}
				<StatusBadge tone="compliant" label="Active" />
			{:else}
				<StatusBadge tone="pending" label="Paused" />
			{/if}
		</div>

		<label class="flex cursor-pointer items-center gap-2.5 rounded-md border border-border-subtle bg-canvas px-3.5 py-2.5 text-[13px] font-semibold text-ink">
			<input
				type="checkbox"
				bind:checked={draftFileholdEnabled}
				class="h-4 w-4 accent-navy"
			/>
			<span>Upload completion certificates to FileHold</span>
		</label>

		<p class="text-[12px] text-ink-muted">
			Acts as the global default for all modules. Per-module On/Off overrides in a module's settings take precedence.
		</p>

		<div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
			<div>
				<label for="fh-folder" class="mb-1 block text-[12px] font-semibold text-ink">
					Folder Path Template
				</label>
				<input
					id="fh-folder"
					type="text"
					bind:value={draftFileholdFolderPath}
					class="field-input h-[40px] font-mono text-[13px]"
				/>
			</div>

			<div>
				<label for="fh-schema" class="mb-1 block text-[12px] font-semibold text-ink">
					Schema Name
				</label>
				<input
					id="fh-schema"
					type="text"
					bind:value={draftFileholdSchema}
					class="field-input h-[40px] font-mono text-[13px]"
				/>
			</div>
		</div>

		<button
			type="submit"
			disabled={savingFilehold}
			class="btn btn-primary h-[36px] px-4 text-[12px]"
		>
			<Save class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
			<span>{savingFilehold ? "Saving…" : "Save FileHold Settings"}</span>
		</button>
	</form>

	<form class="card-surface space-y-4 border-border p-5 lg:col-span-2" onsubmit={saveSwpSyncSettings}>
		<div class="flex flex-wrap items-start justify-between gap-2">
			<div>
				<h2 class="font-display text-[16px] font-semibold text-ink">SWP Completion Write-Back</h2>
				<p class="mt-0.5 text-[13px] text-ink-secondary">
					Writes completed modules back to SWP via <code class="font-mono text-[12px]">SaveSWPCompletion</code> using the saved Vision API key. Non-numeric test DocIDs are skipped.
				</p>
			</div>
			{#if !staffKeySet}
				<StatusBadge tone="warning" label="Needs Vision Key" />
			{:else if draftSwpSyncEnabled}
				<StatusBadge tone="compliant" label="Active" />
			{:else}
				<StatusBadge tone="pending" label="Paused" />
			{/if}
		</div>

		<label class="flex cursor-pointer items-center gap-2.5 rounded-md border border-border-subtle bg-canvas px-3.5 py-2.5 text-[13px] font-semibold text-ink">
			<input
				type="checkbox"
				bind:checked={draftSwpSyncEnabled}
				class="h-4 w-4 accent-navy"
			/>
			<span>Write completed modules back to SWP (SaveSWPCompletion)</span>
		</label>

		<p class="text-[12px] text-ink-muted">
			Acts as the global default for all modules; per-module On/Off overrides in a module's settings take precedence. Keep paused globally until IT updates <code class="font-mono text-[11px]">SaveSWPCompletion</code> to auto-link employees who are not yet assigned in the SWP Link page.
		</p>

		<button
			type="submit"
			disabled={savingSwpSync}
			class="btn btn-primary h-[36px] px-4 text-[12px]"
		>
			<Save class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
			<span>{savingSwpSync ? "Saving…" : "Save SWP Sync Settings"}</span>
		</button>
	</form>
</div>
