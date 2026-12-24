<script lang="ts">
	import { onDestroy } from "svelte";
	import { Check, ChevronDown, ImagePlus, Loader2, Plus, RefreshCw, Trash2, X } from "lucide-svelte";
	import Modal from "$lib/components/Modal.svelte";
	import ModuleThumbnail from "$lib/components/ModuleThumbnail.svelte";
	import { api } from "$lib/http";
	import { formatTime } from "$lib/player";
	import { prepareThumbnailUpload } from "$lib/thumbnail";
	import { toast } from "$lib/toast.svelte";

	type SyncOverride = "global" | "on" | "off";
	type VideoFile = {
		filename: string;
		size_bytes: number;
	};
	type StaffMember = {
		staff_id: string;
		name: string;
		work_area: string;
	};
	type DraftQuestion = {
		prompt: string;
		choices: string[];
		correct_indices: number[];
	};
	type DraftSegment = {
		title: string;
		start_seconds: number;
		gate_seconds: number;
		questions: DraftQuestion[];
	};

	type Props = {
		open: boolean;
		editingId: string | null;
		availableWorkAreas: string[];
		availableVideos: VideoFile[];
		videoFolderAvailable: boolean;
		videoFolderError: string;
		skippedMp4s: string[];
		loadingVideos: boolean;
		fileholdEnabled: boolean;
		swpSyncEnabled: boolean;
		onclose: () => void;
		onsaved: () => Promise<void> | void;
		onrefreshvideos: () => Promise<void> | void;
		onworkareaschange: (areas: string[]) => void;
	};

	let {
		open,
		editingId,
		availableWorkAreas,
		availableVideos,
		videoFolderAvailable,
		videoFolderError,
		skippedMp4s,
		loadingVideos,
		fileholdEnabled,
		swpSyncEnabled,
		onclose,
		onsaved,
		onrefreshvideos,
		onworkareaschange,
	}: Props = $props();

	let modalError = $state("");
	let modalPending = $state(false);
	let loadingDetail = $state(false);
	let docId = $state("");
	let docLookupPending = $state(false);
	let docLookupError = $state("");
	let docLookupMatched = $state("");
	let lifetimeMonths = $state<number | null>(null);
	let title = $state("");
	let selectedWorkAreas = $state<string[]>([]);
	let workAreaPickerOpen = $state(false);
	let workAreaQuery = $state("");
	let newWorkArea = $state("");
	let addingWorkArea = $state(false);
	let deletingWorkArea = $state<string | null>(null);
	let selectedStaff = $state<StaffMember[]>([]);
	let staffInput = $state("");
	let staffLookupPending = $state(false);
	let staffError = $state("");
	let staffSuggestions = $state<StaffMember[]>([]);
	let staffDropdownOpen = $state(false);
	let staffSuggestSeq = 0;
	let staffSuggestTimer: ReturnType<typeof setTimeout> | null = null;
	let filename = $state("");
	let videoPickerOpen = $state(false);
	let videoQuery = $state("");
	let visible = $state(true);
	let moduleFileholdOverride = $state<SyncOverride>("global");
	let moduleSwpOverride = $state<SyncOverride>("global");
	let existingThumbnailUrl = $state<string | null>(null);
	let stagedThumbnailBlob = $state<Blob | null>(null);
	let stagedPreviewUrl = $state<string | null>(null);
	let removeThumbnail = $state(false);
	let thumbnailError = $state("");
	let thumbnailProcessing = $state(false);
	let thumbnailDragOver = $state(false);
	let savedModuleId = $state<string | null>(null);
	let fileInputEl = $state<HTMLInputElement | null>(null);
	let segments = $state<DraftSegment[]>([blankSegment()]);
	let loadSeq = 0;
	let prevOpen = false;
	let prevEditingId: string | null = null;

	const previewThumbnailUrl = $derived(
		removeThumbnail ? null : (stagedPreviewUrl ?? existingThumbnailUrl),
	);
	const hasCustomThumbnail = $derived(previewThumbnailUrl !== null);

	const totalDraftQuestions = $derived(
		segments.reduce((sum, segment) => sum + segment.questions.length, 0),
	);
	const allWorkAreaOptions = $derived.by(() => {
		const map = new Map<string, string>();
		for (const area of availableWorkAreas) {
			const trimmed = area.trim();
			if (trimmed && !map.has(trimmed.toLowerCase())) {
				map.set(trimmed.toLowerCase(), trimmed);
			}
		}
		for (const area of selectedWorkAreas) {
			const trimmed = area.trim();
			if (trimmed && !map.has(trimmed.toLowerCase())) {
				map.set(trimmed.toLowerCase(), trimmed);
			}
		}
		return Array.from(map.values()).sort((a, b) =>
			a.toLowerCase().localeCompare(b.toLowerCase()),
		);
	});
	const filteredWorkAreas = $derived.by(() => {
		const query = workAreaQuery.trim().toLowerCase();
		if (!query) return allWorkAreaOptions;
		return allWorkAreaOptions.filter((area) => area.toLowerCase().includes(query));
	});
	const filteredVideos = $derived.by(() => {
		const query = videoQuery.trim().toLowerCase();
		if (!query) return availableVideos;
		return availableVideos.filter((video) =>
			video.filename.toLowerCase().includes(query),
		);
	});
	const selectedVideoEntry = $derived(
		availableVideos.find((video) => video.filename === filename.trim()) ?? null,
	);
	const selectedVideoMissing = $derived(
		!!filename.trim() && videoFolderAvailable && !selectedVideoEntry,
	);
	const allocationSummary = $derived.by(() => {
		const areas = selectedWorkAreas.length;
		const staff = selectedStaff.length;
		if (areas === 0 && staff === 0) return "All staff";
		if (areas > 0 && staff === 0) {
			return `${areas} work ${areas === 1 ? "area" : "areas"}`;
		}
		if (areas === 0 && staff > 0) {
			return `${staff} staff ${staff === 1 ? "member" : "members"} only`;
		}
		return `${areas} work ${areas === 1 ? "area" : "areas"} + ${staff} staff ${staff === 1 ? "member" : "members"}`;
	});
	const visibleStaffSuggestions = $derived.by(() => {
		const selected = new Set(
			selectedStaff.map((member) => member.staff_id.toLowerCase()),
		);
		return staffSuggestions.filter(
			(member) => !selected.has(member.staff_id.toLowerCase()),
		);
	});

	$effect(() => {
		const justOpened = open && (!prevOpen || editingId !== prevEditingId);
		const justClosed = !open && prevOpen;
		prevOpen = open;
		prevEditingId = editingId;

		if (justOpened) {
			resetForm();
			if (editingId) {
				void loadModuleDetail(editingId);
			}
		} else if (justClosed) {
			loadSeq += 1;
			resetForm();
		}
	});

	onDestroy(() => {
		if (staffSuggestTimer) {
			clearTimeout(staffSuggestTimer);
			staffSuggestTimer = null;
		}
		revokeStagedPreview();
	});

	function revokeStagedPreview() {
		if (stagedPreviewUrl) {
			URL.revokeObjectURL(stagedPreviewUrl);
			stagedPreviewUrl = null;
		}
	}

	async function handleThumbnailFile(file: File | null | undefined) {
		if (!file) return;
		thumbnailError = "";
		thumbnailProcessing = true;
		try {
			const prepared = await prepareThumbnailUpload(file);
			revokeStagedPreview();
			stagedThumbnailBlob = prepared;
			stagedPreviewUrl = URL.createObjectURL(prepared);
			removeThumbnail = false;
		} catch (err) {
			thumbnailError =
				err instanceof Error ? err.message : "Could not load thumbnail image.";
		} finally {
			thumbnailProcessing = false;
			if (fileInputEl) fileInputEl.value = "";
		}
	}

	function clearThumbnail() {
		revokeStagedPreview();
		stagedThumbnailBlob = null;
		thumbnailError = "";
		if (existingThumbnailUrl) {
			removeThumbnail = true;
		}
	}

	function overrideFromBool(value: boolean | null | undefined): SyncOverride {
		if (value === true) return "on";
		if (value === false) return "off";
		return "global";
	}

	function overrideToBool(value: SyncOverride): boolean | null {
		if (value === "on") return true;
		if (value === "off") return false;
		return null;
	}

	function formatBytes(bytes: number): string {
		if (!Number.isFinite(bytes) || bytes < 1024) return `${Math.max(0, Math.round(bytes))} B`;
		const kb = bytes / 1024;
		if (kb < 1024) return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
		const mb = kb / 1024;
		if (mb < 1024) return `${mb.toFixed(mb >= 100 ? 0 : 1)} MB`;
		return `${(mb / 1024).toFixed(2)} GB`;
	}

	function blankQuestion(): DraftQuestion {
		return { prompt: "", choices: ["", ""], correct_indices: [0] };
	}

	function blankSegment(startSeconds = 0): DraftSegment {
		const start = Number.isFinite(startSeconds) && startSeconds >= 0 ? startSeconds : 0;
		return {
			title: "",
			start_seconds: start,
			gate_seconds: start + 1,
			questions: [blankQuestion()],
		};
	}

	function resetForm() {
		loadingDetail = false;
		docId = "";
		docLookupPending = false;
		docLookupError = "";
		docLookupMatched = "";
		lifetimeMonths = null;
		title = "";
		selectedWorkAreas = [];
		workAreaPickerOpen = false;
		workAreaQuery = "";
		newWorkArea = "";
		addingWorkArea = false;
		deletingWorkArea = null;
		selectedStaff = [];
		staffInput = "";
		staffLookupPending = false;
		staffError = "";
		staffSuggestions = [];
		staffDropdownOpen = false;
		if (staffSuggestTimer) {
			clearTimeout(staffSuggestTimer);
			staffSuggestTimer = null;
		}
		filename = "";
		videoPickerOpen = false;
		videoQuery = "";
		visible = true;
		moduleFileholdOverride = "global";
		moduleSwpOverride = "global";
		revokeStagedPreview();
		existingThumbnailUrl = null;
		stagedThumbnailBlob = null;
		removeThumbnail = false;
		thumbnailError = "";
		thumbnailProcessing = false;
		thumbnailDragOver = false;
		savedModuleId = null;
		if (fileInputEl) fileInputEl.value = "";
		segments = [blankSegment()];
		modalError = "";
	}

	async function loadModuleDetail(id: string) {
		const seq = (loadSeq += 1);
		loadingDetail = true;
		modalError = "";
		try {
			const detail = await api<{
				id: string;
				doc_id: string;
				title: string;
				work_areas: string[];
				staff_ids: string[];
				staff_members: StaffMember[];
				lifetime_months?: number | null;
				filehold_enabled?: boolean | null;
				swp_sync_enabled?: boolean | null;
				visible: boolean;
				video_filename: string;
				thumbnail_url?: string | null;
				segments: {
					title: string;
					start_seconds: number;
					gate_seconds: number;
					questions: { prompt: string; choices: string[]; correct_indices: number[] }[];
				}[];
			}>(`/api/admin/modules/${id}`);
			if (seq !== loadSeq) return;
			docId = detail.doc_id;
			lifetimeMonths = detail.lifetime_months ?? null;
			title = detail.title;
			selectedWorkAreas = [...detail.work_areas];
			selectedStaff = (detail.staff_members ?? detail.staff_ids.map((staffId) => ({
				staff_id: staffId,
				name: "",
				work_area: "",
			}))).slice();
			filename = detail.video_filename;
			visible = detail.visible;
			moduleFileholdOverride = overrideFromBool(detail.filehold_enabled);
			moduleSwpOverride = overrideFromBool(detail.swp_sync_enabled);
			existingThumbnailUrl = detail.thumbnail_url ?? null;
			segments = detail.segments.map((segment) => ({
				title: segment.title,
				start_seconds: segment.start_seconds,
				gate_seconds: segment.gate_seconds,
				questions: segment.questions.map((question) => {
					const choices = [...question.choices];
					while (choices.length < 2) choices.push("");
					const correctIndices = Array.from(
						new Set(
							question.correct_indices.filter(
								(idx) => idx >= 0 && idx < choices.length,
							),
						),
					).sort((a, b) => a - b);
					return {
						prompt: question.prompt,
						choices,
						correct_indices: correctIndices.length > 0 ? correctIndices : [0],
					};
				}),
			}));
		} catch (err) {
			if (seq !== loadSeq) return;
			modalError = err instanceof Error ? err.message : "Could not open the module";
		} finally {
			if (seq === loadSeq) {
				loadingDetail = false;
			}
		}
	}

	function mergeSelectedStaff(member: StaffMember) {
		const needle = member.staff_id.trim().toLowerCase();
		if (
			selectedStaff.some((item) => item.staff_id.toLowerCase() === needle)
		) {
			return;
		}
		selectedStaff = [...selectedStaff, member].sort((a, b) =>
			a.staff_id.toLowerCase().localeCompare(b.staff_id.toLowerCase()),
		);
	}

	function removeStaff(staffId: string) {
		const needle = staffId.trim().toLowerCase();
		selectedStaff = selectedStaff.filter(
			(item) => item.staff_id.toLowerCase() !== needle,
		);
	}

	function scheduleStaffSuggestions(query: string) {
		if (staffSuggestTimer) clearTimeout(staffSuggestTimer);
		staffSuggestTimer = setTimeout(() => {
			void fetchStaffSuggestions(query);
		}, 120);
	}

	async function fetchStaffSuggestions(query: string) {
		const seq = (staffSuggestSeq += 1);
		try {
			const params = query.trim()
				? `?q=${encodeURIComponent(query.trim())}`
				: "";
			const results = await api<StaffMember[]>(`/api/admin/staff${params}`);
			if (seq !== staffSuggestSeq) return;
			staffSuggestions = results;
		} catch {
			if (seq !== staffSuggestSeq) return;
			staffSuggestions = [];
		}
	}

	function selectCachedStaff(member: StaffMember) {
		mergeSelectedStaff(member);
		staffInput = "";
		staffError = "";
		staffDropdownOpen = false;
	}

	async function addStaffById() {
		const raw = staffInput.trim();
		if (!raw || staffLookupPending) return;
		staffError = "";
		const needle = raw.toLowerCase();
		if (
			selectedStaff.some((item) => item.staff_id.toLowerCase() === needle)
		) {
			staffInput = "";
			staffDropdownOpen = false;
			return;
		}
		staffLookupPending = true;
		try {
			const member = await api<StaffMember>("/api/admin/staff/lookup", {
				method: "POST",
				body: JSON.stringify({ staff_id: raw }),
			});
			mergeSelectedStaff(member);
			staffInput = "";
			staffDropdownOpen = false;
		} catch (err) {
			staffError =
				err instanceof Error ? err.message : "Could not verify StaffID";
		} finally {
			staffLookupPending = false;
		}
	}

	function hasWorkArea(area: string): boolean {
		const needle = area.trim().toLowerCase();
		return selectedWorkAreas.some((item) => item.toLowerCase() === needle);
	}

	function toggleWorkArea(area: string) {
		const needle = area.trim().toLowerCase();
		if (hasWorkArea(area)) {
			selectedWorkAreas = selectedWorkAreas.filter(
				(item) => item.toLowerCase() !== needle,
			);
		} else {
			selectedWorkAreas = [...selectedWorkAreas, area].sort((a, b) =>
				a.toLowerCase().localeCompare(b.toLowerCase()),
			);
		}
	}

	async function addCustomWorkArea() {
		const name = newWorkArea.trim();
		if (!name || addingWorkArea) return;
		modalError = "";
		addingWorkArea = true;
		try {
			const saved = await api<{ name: string; work_areas: string[] }>(
				"/api/admin/work-areas",
				{
					method: "POST",
					body: JSON.stringify({ name }),
				},
			);
			onworkareaschange(saved.work_areas);
			if (!hasWorkArea(saved.name)) {
				selectedWorkAreas = [...selectedWorkAreas, saved.name].sort((a, b) =>
					a.toLowerCase().localeCompare(b.toLowerCase()),
				);
			}
			newWorkArea = "";
			workAreaQuery = "";
		} catch (err) {
			modalError =
				err instanceof Error ? err.message : "Could not add work area";
		} finally {
			addingWorkArea = false;
		}
	}

	async function removeWorkArea(area: string) {
		if (deletingWorkArea) return;
		if (!window.confirm(`Remove "${area}" from the work areas list?`)) return;
		modalError = "";
		deletingWorkArea = area;
		try {
			const res = await api<{ work_areas: string[] }>(
				`/api/admin/work-areas?name=${encodeURIComponent(area)}`,
				{ method: "DELETE" },
			);
			onworkareaschange(res.work_areas);
			const needle = area.trim().toLowerCase();
			selectedWorkAreas = selectedWorkAreas.filter(
				(item) => item.toLowerCase() !== needle,
			);
		} catch (err) {
			modalError =
				err instanceof Error ? err.message : "Could not delete work area";
		} finally {
			deletingWorkArea = null;
		}
	}

	async function lookupDocId() {
		const raw = docId.trim();
		if (!raw || docLookupPending) return;
		docLookupError = "";
		docLookupMatched = "";
		docLookupPending = true;
		try {
			const result = await api<{
				doc_id: string;
				name: string;
				lifetime_months?: number | null;
			}>("/api/admin/swp/doc", {
				method: "POST",
				body: JSON.stringify({ doc_id: raw }),
			});
			docId = result.doc_id;
			title = result.name;
			lifetimeMonths = result.lifetime_months ?? null;
			docLookupMatched = lifetimeMonths
				? `${result.name} · Renews every ${lifetimeMonths} ${lifetimeMonths === 1 ? "month" : "months"}`
				: `${result.name} · No renewal`;
		} catch (err) {
			docLookupError =
				err instanceof Error ? err.message : "Could not look up DocID";
		} finally {
			docLookupPending = false;
		}
	}

	function addChoice(question: DraftQuestion) {
		question.choices.push("");
	}

	function toggleCorrectChoice(question: DraftQuestion, index: number) {
		if (question.correct_indices.includes(index)) {
			question.correct_indices = question.correct_indices.filter((i) => i !== index);
		} else {
			question.correct_indices = [...question.correct_indices, index].sort(
				(a, b) => a - b,
			);
		}
	}

	function removeChoice(question: DraftQuestion, index: number) {
		if (question.choices.length <= 2) return;
		question.choices.splice(index, 1);
		question.correct_indices = question.correct_indices
			.filter((i) => i !== index)
			.map((i) => (i > index ? i - 1 : i));
	}

	function normalizeQuestion(question: DraftQuestion):
		| { ok: true; choices: string[]; correct_indices: number[] }
		| { ok: false; message: string } {
		const trimmed = question.choices.map((choice) => choice.trim());
		const correctSet = new Set(question.correct_indices);
		const choices: string[] = [];
		const correctIndices: number[] = [];
		for (let index = 0; index < trimmed.length; index += 1) {
			const choice = trimmed[index];
			if (!choice) continue;
			if (correctSet.has(index)) correctIndices.push(choices.length);
			choices.push(choice);
		}
		if (choices.length < 2) {
			return { ok: false, message: "enter at least two choices." };
		}
		if (correctIndices.length === 0) {
			return {
				ok: false,
				message: "mark at least one filled choice as correct.",
			};
		}
		return { ok: true, choices, correct_indices: correctIndices };
	}

	function handleClose() {
		resetForm();
		onclose();
	}

	async function saveModule(event: Event) {
		event.preventDefault();
		if (loadingDetail) return;
		modalError = "";
		modalPending = true;
		try {
			const payloadSegments: DraftSegment[] = [];
			for (let sIndex = 0; sIndex < segments.length; sIndex += 1) {
				const segment = segments[sIndex];
				const questions: DraftQuestion[] = [];
				for (let qIndex = 0; qIndex < segment.questions.length; qIndex += 1) {
					const normalized = normalizeQuestion(segment.questions[qIndex]);
					if (!normalized.ok) {
						modalError = `Segment ${sIndex + 1}, question ${qIndex + 1}: ${normalized.message}`;
						return;
					}
					questions.push({
						prompt: segment.questions[qIndex].prompt,
						choices: normalized.choices,
						correct_indices: normalized.correct_indices,
					});
				}
				payloadSegments.push({
					title: segment.title,
					start_seconds: Number(segment.start_seconds),
					gate_seconds: Number(segment.gate_seconds),
					questions,
				});
			}
			const saved = await api<{ id: string }>("/api/admin/modules", {
				method: "POST",
				body: JSON.stringify({
					id: editingId ?? savedModuleId,
					doc_id: docId,
					title,
					work_areas: selectedWorkAreas,
					staff_ids: selectedStaff.map((member) => member.staff_id),
					lifetime_months: lifetimeMonths,
					filehold_enabled: overrideToBool(moduleFileholdOverride),
					swp_sync_enabled: overrideToBool(moduleSwpOverride),
					visible,
					video_filename: filename,
					segments: payloadSegments,
				}),
			});
			savedModuleId = saved.id;
			if (stagedThumbnailBlob) {
				const res = await fetch(`/api/admin/modules/${saved.id}/thumbnail`, {
					method: "PUT",
					headers: { "content-type": stagedThumbnailBlob.type || "image/webp" },
					body: stagedThumbnailBlob,
					credentials: "include",
				});
				if (!res.ok) {
					let message = "Could not upload thumbnail";
					try {
						const body = (await res.json()) as { error?: string };
						if (body?.error) message = body.error;
					} catch {
						// Ignore non-JSON error bodies
					}
					throw new Error(message);
				}
			} else if (removeThumbnail && existingThumbnailUrl) {
				await api(`/api/admin/modules/${saved.id}/thumbnail`, {
					method: "DELETE",
				});
			}
			const wasEditing = !!editingId;
			const savedDocId = docId;
			resetForm();
			onclose();
			await onsaved();
			toast.push({
				title: wasEditing ? "Module updated" : "Module created",
				subtitle: savedDocId,
				tone: "compliant",
			});
		} catch (err) {
			modalError = err instanceof Error ? err.message : "Could not save the module";
		} finally {
			modalPending = false;
		}
	}
</script>

<Modal
	{open}
	title={editingId ? `Edit Module · ${docId || "Module"}` : "Create Training Module"}
	maxWidth="max-w-[min(96vw,1560px)] lg:h-[min(90vh,880px)]"
	bodyClass="flex-1 min-h-0 overflow-y-auto p-0 lg:flex lg:flex-col lg:overflow-hidden"
	onclose={handleClose}
>
	<form
		id="module-modal-form"
		class="flex flex-col lg:min-h-0 lg:flex-1"
		onsubmit={saveModule}
	>
		{#if modalError}
			<div class="shrink-0 px-5 pt-3">
				<div
					role="alert"
					tabindex="-1"
					class="rounded-md border border-critical-border bg-critical-bg px-3.5 py-2 text-[13px] font-medium text-critical"
				>
					{modalError}
				</div>
			</div>
		{/if}

		<!-- Region A: Compact Top Details & Sync Band -->
		<div class="shrink-0 space-y-2.5 border-b border-border bg-canvas/60 px-5 py-3">
			<div class="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-[240px_1fr_1.15fr]">
				<!-- DocID -->
				<div>
					<div class="mb-1 flex items-center justify-between gap-2">
						<label for="m-docid" class="text-[12px] font-semibold text-ink">
							DocID
						</label>
						{#if lifetimeMonths !== null}
							<span class="inline-flex items-center rounded-full border border-navy-tint-border bg-navy-tint px-2 py-0.5 text-[10px] font-semibold text-navy tabular-nums">
								Renews: {lifetimeMonths} mo
							</span>
						{/if}
					</div>
					<div class="flex items-center gap-2">
						<input
							id="m-docid"
							type="text"
							bind:value={docId}
							oninput={() => {
								docLookupError = "";
								docLookupMatched = "";
								lifetimeMonths = null;
							}}
							onkeydown={(event) => {
								if (event.key === "Enter") {
									event.preventDefault();
									void lookupDocId();
								}
							}}
							class="field-input h-[36px] flex-1 font-mono text-[13px]"
						/>
						<button
							type="button"
							disabled={docLookupPending || !docId.trim()}
							onclick={() => void lookupDocId()}
							class="btn btn-secondary h-[36px] shrink-0 px-3 text-[12px]"
						>
							{#if docLookupPending}
								<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
							{/if}
							<span>{docLookupPending ? "Checking…" : "Lookup"}</span>
						</button>
					</div>
					{#if docLookupMatched}
						<p class="mt-1 text-[11px] font-medium text-compliant">
							Matched SWP: {docLookupMatched}
						</p>
					{:else if docLookupError}
						<p role="alert" class="mt-1 text-[11px] font-medium text-critical">
							{docLookupError}
						</p>
					{/if}
				</div>

				<!-- Module Title -->
				<div>
					<label for="m-title" class="mb-1 block text-[12px] font-semibold text-ink">
						Module Title
					</label>
					<input
						id="m-title"
						type="text"
						bind:value={title}
						class="field-input h-[36px] text-[13px]"
					/>
				</div>

				<!-- Video File (MP4) -->
				<div class="relative md:col-span-2 xl:col-span-1">
					<div class="mb-1 flex items-center justify-between gap-2">
						<label for="m-file" class="text-[12px] font-semibold text-ink">
							Video File (MP4)
						</label>
						<button
							type="button"
							disabled={loadingVideos}
							onclick={() => void onrefreshvideos()}
							class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-semibold text-navy hover:bg-navy-tint disabled:opacity-50"
						>
							<RefreshCw
								class={`h-3 w-3 ${loadingVideos ? "animate-spin" : ""}`}
								strokeWidth={2}
								aria-hidden="true"
							/>
							<span>{loadingVideos ? "Refreshing…" : "Refresh"}</span>
						</button>
					</div>

					<div class="flex min-h-[36px] items-center justify-between gap-2 rounded-md border border-border bg-white px-2.5 py-1">
						<button
							type="button"
							onclick={() => (videoPickerOpen = !videoPickerOpen)}
							class="min-w-0 flex-1 text-left"
						>
							{#if filename.trim()}
								<span class="font-mono text-[12px] text-ink [overflow-wrap:anywhere]">
									{filename}
								</span>
								{#if selectedVideoEntry}
									<span class="ml-1.5 whitespace-nowrap font-mono text-[11px] text-ink-muted tabular-nums">
										({formatBytes(selectedVideoEntry.size_bytes)})
									</span>
								{/if}
							{:else}
								<span class="text-[13px] text-ink-secondary">
									Select a video file…
								</span>
							{/if}
						</button>
						<button
							type="button"
							onclick={() => (videoPickerOpen = !videoPickerOpen)}
							aria-expanded={videoPickerOpen}
							class="inline-flex shrink-0 items-center gap-1 rounded px-2 py-0.5 text-[12px] font-semibold text-navy hover:bg-navy-tint"
						>
							<span>{videoPickerOpen ? "Done" : "Select"}</span>
							<ChevronDown
								class={`h-3.5 w-3.5 transition-transform duration-150 ${videoPickerOpen ? "rotate-180" : ""}`}
								strokeWidth={2}
								aria-hidden="true"
							/>
						</button>
					</div>

					{#if videoPickerOpen && videoFolderAvailable}
						<div class="absolute top-full right-0 left-0 z-30 mt-1.5 space-y-2 rounded-lg border border-border bg-surface p-2.5 shadow-lg">
							<input
								type="text"
								bind:value={videoQuery}
								placeholder="Filter MP4 files…"
								class="field-input h-[34px] bg-white text-[13px]"
							/>
							{#if loadingVideos && availableVideos.length === 0}
								<p class="py-2 text-center text-[12px] text-ink-muted">
									Loading videos…
								</p>
							{:else if filteredVideos.length === 0}
								<p class="py-2 text-center text-[12px] text-ink-muted">
									{availableVideos.length === 0
										? "No valid .mp4 files found in the video folder."
										: "No matching .mp4 files."}
								</p>
							{:else}
								<div class="max-h-60 space-y-1 overflow-y-auto pr-1">
									{#each filteredVideos as video (video.filename)}
										{@const active = video.filename === filename}
										<button
											type="button"
											onclick={() => {
												filename = video.filename;
												videoPickerOpen = false;
												videoQuery = "";
											}}
											class={`flex w-full items-start justify-between gap-2 rounded px-2.5 py-2 text-left text-[12px] transition-colors ${
												active
													? "bg-navy-tint font-medium text-navy"
													: "text-ink hover:bg-canvas"
											}`}
										>
											<span class="min-w-0 flex-1 font-mono [overflow-wrap:anywhere]">
												{video.filename}
											</span>
											<span class="shrink-0 font-mono text-[11px] text-ink-muted tabular-nums">
												{formatBytes(video.size_bytes)}
											</span>
										</button>
									{/each}
								</div>
							{/if}
						</div>
					{/if}

					{#if !videoFolderAvailable}
						<p role="alert" class="mt-1 text-[11px] font-medium text-warning">
							{videoFolderError || "Video folder is unavailable."} You can enter a filename manually until the folder is back online.
						</p>
						<input
							id="m-file"
							type="text"
							bind:value={filename}
							class="field-input mt-1 h-[36px] font-mono text-[13px]"
						/>
					{:else if selectedVideoMissing}
						<p role="alert" class="mt-1 text-[11px] font-medium text-warning">
							Not found in current video folder — choose an available file below.
						</p>
					{/if}

					{#if videoFolderAvailable && skippedMp4s.length > 0}
						<p class="mt-1 text-[11px] text-ink-muted">
							{skippedMp4s.length} .mp4 {skippedMp4s.length === 1 ? "file" : "files"} hidden because filename has spaces or special characters.
						</p>
					{/if}
				</div>
			</div>

			<!-- Row 2: Inline Delivery & External Sync Bar -->
			<div class="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-md border border-border-subtle bg-surface px-3 py-2">
				<label class="inline-flex cursor-pointer items-center gap-2 text-[12px] font-semibold text-ink">
					<input type="checkbox" bind:checked={visible} class="h-4 w-4 accent-navy" />
					<span>Visible in Staff Catalog</span>
				</label>

				<span aria-hidden="true" class="hidden h-5 w-px bg-border-subtle md:block"></span>

				<div class="flex flex-wrap items-center gap-2">
					<span class="text-[12px] font-semibold text-ink">FileHold</span>
					<div
						role="group"
						aria-label="FileHold PDF Filing"
						class="inline-flex items-center gap-0.5 rounded-md border border-border bg-canvas p-0.5"
					>
						<button
							type="button"
							aria-pressed={moduleFileholdOverride === "global"}
							onclick={() => (moduleFileholdOverride = "global")}
							class={`cursor-pointer rounded px-2 py-1 text-[11px] font-semibold transition-colors ${
								moduleFileholdOverride === "global"
									? "border border-navy-tint-border bg-navy-tint text-navy shadow-[0_1px_1px_rgba(15,23,42,0.05)]"
									: "border border-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							Follow global ({fileholdEnabled ? "On" : "Off"})
						</button>
						<button
							type="button"
							aria-pressed={moduleFileholdOverride === "on"}
							onclick={() => (moduleFileholdOverride = "on")}
							class={`cursor-pointer rounded px-2.5 py-1 text-[11px] font-semibold transition-colors ${
								moduleFileholdOverride === "on"
									? "border border-compliant-border bg-compliant-bg text-compliant shadow-[0_1px_1px_rgba(15,23,42,0.05)]"
									: "border border-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							On
						</button>
						<button
							type="button"
							aria-pressed={moduleFileholdOverride === "off"}
							onclick={() => (moduleFileholdOverride = "off")}
							class={`cursor-pointer rounded px-2.5 py-1 text-[11px] font-semibold transition-colors ${
								moduleFileholdOverride === "off"
									? "border border-border bg-surface-alt text-ink shadow-[0_1px_1px_rgba(15,23,42,0.05)]"
									: "border border-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							Off
						</button>
					</div>
				</div>

				<span aria-hidden="true" class="hidden h-5 w-px bg-border-subtle md:block"></span>

				<div class="flex flex-wrap items-center gap-2">
					<span class="text-[12px] font-semibold text-ink">SWP Write-Back</span>
					<div
						role="group"
						aria-label="SWP Completion Write-Back"
						class="inline-flex items-center gap-0.5 rounded-md border border-border bg-canvas p-0.5"
					>
						<button
							type="button"
							aria-pressed={moduleSwpOverride === "global"}
							onclick={() => (moduleSwpOverride = "global")}
							class={`cursor-pointer rounded px-2 py-1 text-[11px] font-semibold transition-colors ${
								moduleSwpOverride === "global"
									? "border border-navy-tint-border bg-navy-tint text-navy shadow-[0_1px_1px_rgba(15,23,42,0.05)]"
									: "border border-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							Follow global ({swpSyncEnabled ? "On" : "Off"})
						</button>
						<button
							type="button"
							aria-pressed={moduleSwpOverride === "on"}
							onclick={() => (moduleSwpOverride = "on")}
							class={`cursor-pointer rounded px-2.5 py-1 text-[11px] font-semibold transition-colors ${
								moduleSwpOverride === "on"
									? "border border-compliant-border bg-compliant-bg text-compliant shadow-[0_1px_1px_rgba(15,23,42,0.05)]"
									: "border border-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							On
						</button>
						<button
							type="button"
							aria-pressed={moduleSwpOverride === "off"}
							onclick={() => (moduleSwpOverride = "off")}
							class={`cursor-pointer rounded px-2.5 py-1 text-[11px] font-semibold transition-colors ${
								moduleSwpOverride === "off"
									? "border border-border bg-surface-alt text-ink shadow-[0_1px_1px_rgba(15,23,42,0.05)]"
									: "border border-transparent text-ink-secondary hover:text-ink"
							}`}
						>
							Off
						</button>
					</div>
				</div>
			</div>
		</div>

		<!-- Region B: Two-Column Split -->
		<div class="grid grid-cols-1 lg:min-h-0 lg:flex-1 lg:grid-cols-[340px_1fr] xl:grid-cols-[380px_1fr]">
			<!-- Left Pane: Allocation ONLY -->
			<div class="space-y-3.5 border-b border-border-subtle bg-canvas/30 p-4 lg:overflow-y-auto lg:border-b-0 lg:border-r">
				<div class="flex items-center justify-between gap-2">
					<h3 class="font-display text-[13px] font-semibold text-ink">
						Allocation
					</h3>
					<span class="rounded-full border border-navy-tint-border bg-navy-tint px-2.5 py-0.5 text-[11px] font-semibold text-navy">
						{allocationSummary}
					</span>
				</div>

				<div class="space-y-2">
					<div class="flex items-center justify-between gap-2">
						<span class="block text-[12px] font-semibold text-ink">
							Work Areas
						</span>
						{#if selectedWorkAreas.length > 0}
							<span class="text-[12px] font-medium text-navy tabular-nums">
								{selectedWorkAreas.length} selected
							</span>
						{/if}
					</div>

					<div class="flex min-h-[40px] flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-white px-3 py-1.5">
						<div class="flex flex-1 flex-wrap items-center gap-1.5">
							{#if selectedWorkAreas.length === 0}
								<button
									type="button"
									onclick={() => (workAreaPickerOpen = !workAreaPickerOpen)}
									class="text-left text-[13px] text-ink-secondary"
								>
									{selectedStaff.length === 0
										? "All work areas (all staff)"
										: "None (staff-only allocation)"}
								</button>
							{:else}
								{#each selectedWorkAreas as area}
									<span class="inline-flex items-center gap-1 rounded bg-navy-tint px-2 py-0.5 text-[12px] font-medium text-navy">
										<span>{area}</span>
										<button
											type="button"
											onclick={() => toggleWorkArea(area)}
											aria-label={`Remove ${area}`}
											class="rounded p-0.5 text-navy hover:bg-navy/10"
										>
											<X class="h-3 w-3" strokeWidth={2} aria-hidden="true" />
										</button>
									</span>
								{/each}
							{/if}
						</div>
						<button
							type="button"
							onclick={() => (workAreaPickerOpen = !workAreaPickerOpen)}
							aria-expanded={workAreaPickerOpen}
							class="inline-flex shrink-0 items-center gap-1 rounded px-2 py-1 text-[12px] font-semibold text-navy hover:bg-navy-tint"
						>
							<span>{workAreaPickerOpen ? "Done" : "Select"}</span>
							<ChevronDown
								class={`h-3.5 w-3.5 transition-transform duration-150 ${workAreaPickerOpen ? "rotate-180" : ""}`}
								strokeWidth={2}
								aria-hidden="true"
							/>
						</button>
					</div>

					{#if workAreaPickerOpen}
						<div class="space-y-2.5 rounded-lg border border-border bg-surface p-3">
							<div class="flex flex-wrap items-center gap-2">
								<input
									type="text"
									bind:value={workAreaQuery}
									placeholder="Filter work areas…"
									class="field-input h-[34px] flex-1 bg-white text-[13px]"
								/>
								{#if selectedWorkAreas.length > 0}
									<button
										type="button"
										onclick={() => (selectedWorkAreas = [])}
										class="btn btn-secondary h-[34px] px-2.5 text-[12px]"
									>
										Clear (All)
									</button>
								{/if}
							</div>

							{#if filteredWorkAreas.length === 0}
								<p class="py-2 text-center text-[12px] text-ink-muted">
									No matching work areas. Add one below.
								</p>
							{:else}
								<div class="grid max-h-52 grid-cols-1 gap-1 overflow-y-auto pr-1">
									{#each filteredWorkAreas as area}
										{@const checked = hasWorkArea(area)}
										<div
											class={`flex items-center justify-between gap-1 rounded px-2 py-1 text-[12px] transition-colors ${
												checked
													? "bg-navy-tint font-medium text-navy"
													: "text-ink hover:bg-canvas"
											}`}
										>
											<label class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5">
												<input
													type="checkbox"
													{checked}
													onchange={() => toggleWorkArea(area)}
													class="h-3.5 w-3.5 shrink-0 accent-navy"
												/>
												<span class="truncate leading-snug">{area}</span>
											</label>
											<button
												type="button"
												disabled={deletingWorkArea === area}
												onclick={() => void removeWorkArea(area)}
												aria-label={`Delete ${area}`}
												title={`Delete ${area}`}
												class="shrink-0 rounded p-1 text-ink-muted transition-colors hover:bg-critical-bg hover:text-critical disabled:opacity-40"
											>
												<Trash2 class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
											</button>
										</div>
									{/each}
								</div>
							{/if}

							<div class="flex items-center gap-2 border-t border-border-subtle pt-2.5">
								<input
									type="text"
									bind:value={newWorkArea}
									placeholder="Add new work area…"
									onkeydown={(event) => {
										if (event.key === "Enter") {
											event.preventDefault();
											void addCustomWorkArea();
										}
									}}
									class="field-input h-[34px] flex-1 bg-white text-[13px]"
								/>
								<button
									type="button"
									disabled={addingWorkArea || !newWorkArea.trim()}
									onclick={() => void addCustomWorkArea()}
									class="btn btn-secondary h-[34px] px-3 text-[12px]"
								>
									<Plus class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
									<span>{addingWorkArea ? "Adding…" : "Add"}</span>
								</button>
							</div>
						</div>
					{/if}
				</div>

				<div class="space-y-2 border-t border-border-subtle pt-3">
					<div class="flex items-center justify-between gap-2">
						<label for="m-staff-id" class="block text-[12px] font-semibold text-ink">
							Staff Members
						</label>
						{#if selectedStaff.length > 0}
							<button
								type="button"
								onclick={() => (selectedStaff = [])}
								class="text-[12px] font-medium text-ink-muted hover:text-critical"
							>
								Clear ({selectedStaff.length})
							</button>
						{/if}
					</div>

					<div class="relative">
						<div class="flex items-center gap-2">
							<input
								id="m-staff-id"
								type="text"
								bind:value={staffInput}
								placeholder="Enter StaffID or search cached…"
								autocomplete="off"
								onfocus={() => {
									staffDropdownOpen = true;
									void fetchStaffSuggestions(staffInput);
								}}
								oninput={() => {
									staffError = "";
									staffDropdownOpen = true;
									scheduleStaffSuggestions(staffInput);
								}}
								onkeydown={(event) => {
									if (event.key === "Enter") {
										event.preventDefault();
										void addStaffById();
									} else if (event.key === "Escape") {
										staffDropdownOpen = false;
									}
								}}
								onblur={() => {
									setTimeout(() => {
										staffDropdownOpen = false;
									}, 150);
								}}
								class="field-input h-[36px] flex-1 bg-white font-mono text-[13px]"
							/>
							<button
								type="button"
								disabled={staffLookupPending || !staffInput.trim()}
								onclick={() => void addStaffById()}
								class="btn btn-secondary h-[36px] shrink-0 px-3 text-[12px]"
							>
								{#if staffLookupPending}
									<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
								{:else}
									<Plus class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
								{/if}
								<span>Add</span>
							</button>
						</div>

						{#if staffDropdownOpen && visibleStaffSuggestions.length > 0}
							<div class="mt-1 max-h-44 overflow-y-auto rounded-md border border-border bg-surface shadow-sm">
								<p class="border-b border-border-subtle bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink-muted">
									Cached staff — or click Add to verify any StaffID
								</p>
								{#each visibleStaffSuggestions as member}
									<button
										type="button"
										onmousedown={(event) => {
											event.preventDefault();
											selectCachedStaff(member);
										}}
										class="flex w-full items-center justify-between gap-2 px-2.5 py-1.5 text-left text-[12px] hover:bg-navy-tint"
									>
										<span class="min-w-0">
											<span class="font-mono font-semibold text-navy">{member.staff_id}</span>
											{#if member.name}
												<span class="ml-1.5 text-ink">{member.name}</span>
											{/if}
										</span>
										{#if member.work_area}
											<span class="shrink-0 text-[11px] text-ink-muted">
												{member.work_area}
											</span>
										{/if}
									</button>
								{/each}
							</div>
						{/if}
					</div>

					{#if staffError}
						<p role="alert" class="text-[12px] font-medium text-critical">
							{staffError}
						</p>
					{/if}

					{#if selectedStaff.length > 0}
						<div class="flex flex-wrap gap-1.5 rounded-md border border-border bg-white p-2">
							{#each selectedStaff as member}
								<span class="inline-flex max-w-full items-center gap-1 rounded bg-navy-tint px-2 py-0.5 text-[12px] font-medium text-navy">
									<span class="font-mono font-semibold">{member.staff_id}</span>
									{#if member.name}
										<span class="text-navy/80">— {member.name}</span>
									{/if}
									<button
										type="button"
										onclick={() => removeStaff(member.staff_id)}
										aria-label={`Remove ${member.staff_id}`}
										class="shrink-0 rounded p-0.5 text-navy hover:bg-navy/10"
									>
										<X class="h-3 w-3" strokeWidth={2} aria-hidden="true" />
									</button>
								</span>
							{/each}
						</div>
					{:else}
						<p class="text-[12px] text-ink-muted">
							No individual staff selected.
						</p>
					{/if}
				</div>

				<div class="space-y-2.5 border-t border-border-subtle pt-3.5">
					<div class="flex items-center justify-between gap-2">
						<span class="block text-[12px] font-semibold text-ink">
							Card Thumbnail
						</span>
						<span
							class={`rounded-full border px-2 py-0.5 text-[11px] font-semibold ${
								hasCustomThumbnail
									? "border-navy-tint-border bg-navy-tint text-navy"
									: "border-border-subtle bg-surface-alt text-ink-secondary"
							}`}
						>
							{hasCustomThumbnail ? "Custom" : "Default fallback"}
						</span>
					</div>

					<div
						role="region"
						aria-label="Card thumbnail drop zone"
						ondragover={(event) => {
							event.preventDefault();
							thumbnailDragOver = true;
						}}
						ondragleave={() => {
							thumbnailDragOver = false;
						}}
						ondrop={(event) => {
							event.preventDefault();
							thumbnailDragOver = false;
							const dropped = event.dataTransfer?.files?.[0];
							void handleThumbnailFile(dropped);
						}}
						class={`max-w-[264px] overflow-hidden rounded-lg border transition-colors ${
							thumbnailDragOver
								? "border-navy ring-2 ring-navy/30"
								: "border-border-subtle"
						}`}
					>
						<ModuleThumbnail thumbnailUrl={previewThumbnailUrl} />
					</div>

					<div class="flex flex-wrap items-center gap-2">
						<input
							bind:this={fileInputEl}
							type="file"
							accept="image/jpeg,image/png,image/webp"
							class="sr-only"
							onchange={(event) => {
								const file = (event.currentTarget as HTMLInputElement).files?.[0];
								void handleThumbnailFile(file);
							}}
						/>
						<button
							type="button"
							disabled={thumbnailProcessing}
							onclick={() => fileInputEl?.click()}
							class="btn btn-secondary h-[34px] px-3 text-[12px]"
						>
							{#if thumbnailProcessing}
								<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
								<span>Preparing…</span>
							{:else}
								<ImagePlus class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
								<span>{hasCustomThumbnail ? "Replace" : "Upload Image"}</span>
							{/if}
						</button>
						{#if hasCustomThumbnail}
							<button
								type="button"
								disabled={thumbnailProcessing}
								onclick={clearThumbnail}
								class="btn btn-ghost h-[34px] px-2.5 text-[12px] text-critical"
							>
								<Trash2 class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
								<span>Remove</span>
							</button>
						{/if}
					</div>

					<p class="text-[11px] leading-[1.4] text-ink-muted">
						16:9 recommended · Auto-resized to 1280px · JPG, PNG, WebP (max 2 MB)
					</p>

					{#if thumbnailError}
						<p role="alert" class="text-[12px] font-medium text-critical">
							{thumbnailError}
						</p>
					{/if}
				</div>
			</div>

			<!-- Right Pane: Segments & Quiz Checkpoints -->
			<div class="space-y-3 p-4 lg:overflow-y-auto">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex flex-wrap items-center gap-2">
						<h3 class="font-display text-[14px] font-semibold text-ink">
							Segments &amp; Quiz Checkpoints
						</h3>
						<span class="rounded-full border border-border-subtle bg-surface-alt px-2.5 py-0.5 text-[11px] font-semibold text-ink-secondary tabular-nums">
							{#if segments.length === 0}
								Watch-only · No checkpoints
							{:else}
								{segments.length} {segments.length === 1 ? "segment" : "segments"} · {totalDraftQuestions} {totalDraftQuestions === 1 ? "question" : "questions"}
							{/if}
						</span>
					</div>
					<button
						type="button"
						onclick={() => {
							const prev = segments[segments.length - 1];
							const prevGate = prev ? Number(prev.gate_seconds) : 0;
							segments.push(blankSegment(Number.isFinite(prevGate) && prevGate >= 0 ? prevGate : 0));
						}}
						class="btn btn-secondary h-[32px] px-2.5 text-[12px]"
					>
						<Plus class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
						<span>Add Segment</span>
					</button>
				</div>

				{#if segments.length === 0}
					<div class="rounded-lg border border-dashed border-border bg-canvas p-5 text-center">
						<p class="text-[13px] font-semibold text-ink">Watch-only module (no quiz checkpoints)</p>
						<p class="mt-1 text-[12px] text-ink-secondary">
							Learners must watch the full video before sign-off unlocks. Click Add Segment to add quiz checkpoints.
						</p>
					</div>
				{/if}

				<div class={`grid grid-cols-1 gap-3 ${segments.length >= 2 ? "xl:grid-cols-2 items-start" : ""}`}>
					{#each segments as segment, sIndex}
						<fieldset class="space-y-2.5 rounded-lg border border-border bg-canvas p-3">
							<div class="flex items-center justify-between gap-2">
								<legend class="text-[12px] font-bold uppercase tracking-[0.04em] text-navy">
									Segment {sIndex + 1}
								</legend>
								<button
									type="button"
									onclick={() => segments.splice(sIndex, 1)}
									aria-label={`Remove segment ${sIndex + 1}`}
									class="btn btn-ghost h-7 px-2 text-[11px] text-critical"
								>
									<Trash2 class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
									<span>Remove</span>
								</button>
							</div>

							<div class="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_104px_104px]">
								<div>
									<label for={`seg-title-${sIndex}`} class="mb-1 block text-[11px] font-semibold text-ink-secondary">
										Title
									</label>
									<input
										id={`seg-title-${sIndex}`}
										type="text"
										bind:value={segment.title}
										class="field-input h-[34px] text-[13px]"
									/>
								</div>
								<div>
									<div class="mb-1 flex items-baseline justify-between gap-1">
										<label
											for={`seg-start-${sIndex}`}
											title="Rewind point on fail"
											class="text-[11px] font-semibold text-ink-secondary"
										>
											Start (s)
										</label>
										<span class="font-mono text-[10px] text-ink-muted tabular-nums">
											{formatTime(Number(segment.start_seconds))}
										</span>
									</div>
									<input
										id={`seg-start-${sIndex}`}
										type="number"
										step="0.1"
										title="Rewind point on fail"
										bind:value={segment.start_seconds}
										class="field-input h-[34px] font-mono text-[13px]"
									/>
								</div>
								<div>
									<div class="mb-1 flex items-baseline justify-between gap-1">
										<label
											for={`seg-cp-${sIndex}`}
											title="Pause and open quiz"
											class="text-[11px] font-semibold text-ink-secondary"
										>
											Gate (s)
										</label>
										<span class="font-mono text-[10px] text-ink-muted tabular-nums">
											{formatTime(Number(segment.gate_seconds))}
										</span>
									</div>
									<input
										id={`seg-cp-${sIndex}`}
										type="number"
										step="0.1"
										title="Pause and open quiz"
										bind:value={segment.gate_seconds}
										class="field-input h-[34px] font-mono text-[13px]"
									/>
								</div>
							</div>

							<div class="space-y-2 border-t border-border-subtle pt-2">
								{#each segment.questions as question, qIndex}
									{@const correctCount = question.correct_indices.length}
									<div class="space-y-2 rounded-md border border-border-subtle bg-surface p-2.5">
										<div class="flex flex-wrap items-center justify-between gap-2">
											<div class="flex items-center gap-2">
												<span class="text-[11px] font-semibold text-ink-muted">
													Question {qIndex + 1}
												</span>
												{#if correctCount === 0}
													<span class="rounded-full border border-critical-border bg-critical-bg px-2 py-0.5 text-[11px] font-semibold text-critical">
														Mark at least 1 correct
													</span>
												{:else if correctCount === 1}
													<span class="rounded-full border border-border-subtle bg-surface-alt px-2 py-0.5 text-[11px] font-medium text-ink-secondary">
														Single choice
													</span>
												{:else}
													<span class="rounded-full border border-navy-tint-border bg-navy-tint px-2 py-0.5 text-[11px] font-semibold text-navy tabular-nums">
														Multi-select · {correctCount} correct
													</span>
												{/if}
											</div>
											{#if segment.questions.length > 1}
												<button
													type="button"
													onclick={() => segment.questions.splice(qIndex, 1)}
													class="text-[11px] font-semibold text-critical hover:underline"
												>
													Remove
												</button>
											{/if}
										</div>
										<div>
											<label for={`q-p-${sIndex}-${qIndex}`} class="mb-1 block text-[11px] font-semibold text-ink-secondary">
												Prompt
											</label>
											<input
												id={`q-p-${sIndex}-${qIndex}`}
												type="text"
												bind:value={question.prompt}
												class="field-input h-[34px] text-[13px]"
											/>
										</div>
										<div class="space-y-1.5">
											<p class="text-[11px] font-semibold text-ink-secondary">
												Choices (check all correct answers)
											</p>
											{#each question.choices as _, cIndex}
												{@const isCorrect = question.correct_indices.includes(cIndex)}
												<div class="flex items-center gap-1.5">
													<label
														class={`inline-flex h-[32px] shrink-0 cursor-pointer items-center gap-1.5 rounded-md border px-2 text-[11px] font-semibold transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-[0.97] focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-navy ${
															isCorrect
																? "border-compliant-border bg-compliant-bg text-compliant"
																: "border-border bg-surface text-ink-secondary hover:bg-surface-alt"
														}`}
													>
														<input
															type="checkbox"
															checked={isCorrect}
															onchange={() => toggleCorrectChoice(question, cIndex)}
															class="sr-only"
														/>
														<span
															aria-hidden="true"
															class={`flex h-4 w-4 shrink-0 items-center justify-center rounded border transition-colors duration-150 ease-[var(--ease-out)] ${
																isCorrect
																	? "border-compliant bg-compliant text-white"
																	: "border-border bg-white text-transparent"
															}`}
														>
															<Check class="h-3 w-3" strokeWidth={2.75} />
														</span>
														<span>Correct</span>
													</label>
													<input
														id={`q-c-${sIndex}-${qIndex}-${cIndex}`}
														type="text"
														bind:value={question.choices[cIndex]}
														aria-label={`Choice ${cIndex + 1}`}
														class="field-input h-[32px] min-w-0 flex-1 text-[13px]"
													/>
													{#if question.choices.length > 2}
														<button
															type="button"
															onclick={() => removeChoice(question, cIndex)}
															aria-label="Remove choice"
															title="Remove choice"
															class="btn btn-ghost h-[32px] w-[32px] shrink-0 p-0 text-critical"
														>
															<X class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
														</button>
													{/if}
												</div>
											{/each}
											<button
												type="button"
												onclick={() => addChoice(question)}
												class="text-[11px] font-semibold text-navy-light hover:underline"
											>
												+ Add Choice
											</button>
										</div>
									</div>
								{/each}
								<button
									type="button"
									onclick={() => segment.questions.push(blankQuestion())}
									class="text-[11px] font-semibold text-navy-light hover:underline"
								>
									+ Add Question
								</button>
							</div>
						</fieldset>
					{/each}
				</div>
			</div>
		</div>
	</form>

	{#snippet footer()}
		<button
			type="button"
			onclick={handleClose}
			class="btn btn-secondary h-[36px] px-4 text-[12px]"
		>
			Cancel
		</button>
		<button
			type="submit"
			form="module-modal-form"
			disabled={modalPending || loadingDetail}
			class="btn btn-primary h-[36px] px-4 text-[12px]"
		>
			{#if modalPending || loadingDetail}
				<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
				<span>{loadingDetail ? "Loading…" : "Saving…"}</span>
			{:else}
				<span>{editingId ? "Save Changes" : "Create Module"}</span>
			{/if}
		</button>
	{/snippet}
</Modal>
