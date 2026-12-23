<script lang="ts">
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		ArrowLeft,
		Check,
		CheckCircle2,
		ChevronDown,
		Download,
		FileCheck2,
		KeyRound,
		LayoutGrid,
		Loader2,
		LogOut,
		Plus,
		RefreshCw,
		Save,
		Search,
		Settings,
		Trash2,
		Upload,
		Users,
		Wrench,
		X,
	} from "lucide-svelte";
	import BrandLockup from "$lib/components/BrandLockup.svelte";
	import Modal from "$lib/components/Modal.svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { formatTime } from "$lib/player";
	import { toast } from "$lib/toast.svelte";

	type ModuleRow = {
		id: string;
		doc_id: string;
		title: string;
		work_areas: string[];
		staff_ids: string[];
		lifetime_months?: number | null;
		filehold_enabled?: boolean | null;
		swp_sync_enabled?: boolean | null;
		visible: boolean;
		video_filename: string;
	};
	type SyncOverride = "global" | "on" | "off";
	type VideoFile = {
		filename: string;
		size_bytes: number;
	};
	type VideoListing = {
		base_path: string;
		available: boolean;
		error: string | null;
		videos: VideoFile[];
		skipped_mp4s: string[];
	};
	type StaffMember = {
		staff_id: string;
		name: string;
		work_area: string;
	};
	type ExceptionRow = {
		id: string;
		staff_id: string | null;
		kind: string;
		message: string;
		created_at: string;
		resolved_at: string | null;
	};
	type CompletionRow = {
		id: string;
		staff_id: string;
		staff_name: string;
		work_area: string;
		module_id: string;
		doc_id: string;
		module_title: string;
		completed_at: string;
		swp_status: string;
		filehold_status: string;
		filehold_id: string | null;
		pdf_size_bytes: number;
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
	type AdminUserRow = {
		id: string;
		username: string;
		active: boolean;
		created_at: string;
		updated_at: string;
	};
	type AdminTab = "modules" | "records" | "exceptions" | "settings" | "users" | "maintenance";

	let activeTab = $state<AdminTab>("modules");
	let currentAdmin = $state<{ id: string; username: string } | null>(null);
	let adminUsers = $state<AdminUserRow[]>([]);
	let newAdminUsername = $state("");
	let newAdminPassword = $state("");
	let creatingAdmin = $state(false);
	let editingAdminId = $state<string | null>(null);
	let editAdminUsername = $state("");
	let editAdminActive = $state(true);
	let editAdminPassword = $state("");
	let savingAdminId = $state<string | null>(null);
	let resettingAdminId = $state<string | null>(null);
	let deletingAdminId = $state<string | null>(null);
	let currentPassword = $state("");
	let nextPassword = $state("");
	let confirmNextPassword = $state("");
	let changingPassword = $state(false);
	let ready = $state(false);
	let error = $state("");
	let videoPath = $state("");
	let staffBase = $state("");
	let staffEndpoint = $state("");
	let staffKey = $state("");
	let staffKeySet = $state(false);
	let fileholdEnabled = $state(true);
	let fileholdFolderPath = $state("Human Resources/Scanned Personnel Records/{StaffID}");
	let fileholdSchema = $state("HR-WHS");
	let savingFilehold = $state(false);
	let swpSyncEnabled = $state(false);
	let savingSwpSync = $state(false);
	let maintenance = $state(false);
	let forceBuild = $state(false);
	let updating = $state(false);
	let updateLog = $state("");
	let countdown = $state(0);
	let modules = $state<ModuleRow[]>([]);
	let records = $state<CompletionRow[]>([]);
	let loadingRecords = $state(false);
	let recordQuery = $state("");
	let recordWorkArea = $state("");
	let recordModuleId = $state("");
	let reuploadingId = $state<string | null>(null);
	let exceptions = $state<ExceptionRow[]>([]);
	let retryingId = $state<string | null>(null);
	let togglingId = $state<string | null>(null);
	let savingPath = $state(false);
	let savingStaffApi = $state(false);
	let savingMaintenance = $state(false);

	// Modal state for Create / Edit Module
	let modalOpen = $state(false);
	let modalError = $state("");
	let modalPending = $state(false);
	let docId = $state("");
	let docLookupPending = $state(false);
	let docLookupError = $state("");
	let docLookupMatched = $state("");
	let lifetimeMonths = $state<number | null>(null);
	let title = $state("");
	let availableWorkAreas = $state<string[]>([]);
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
	let availableVideos = $state<VideoFile[]>([]);
	let videoFolderAvailable = $state(true);
	let videoFolderError = $state("");
	let skippedMp4s = $state<string[]>([]);
	let loadingVideos = $state(false);
	let videoPickerOpen = $state(false);
	let videoQuery = $state("");
	let visible = $state(true);
	let moduleFileholdOverride = $state<SyncOverride>("global");
	let moduleSwpOverride = $state<SyncOverride>("global");
	let editing = $state<string | null>(null);
	let segments = $state<DraftSegment[]>([blankSegment()]);

	const openExceptionsCount = $derived(
		exceptions.filter((item) => !item.resolved_at).length,
	);
	const visibleModulesCount = $derived(
		modules.filter((item) => item.visible).length,
	);
	const moduleById = $derived(new Map(modules.map((item) => [item.id, item])));
	const tabTitle = $derived.by(() => {
		if (activeTab === "records") return "Completion Records";
		if (activeTab === "exceptions") return "External Sync Exceptions";
		if (activeTab === "settings") return "Integrations & Storage";
		if (activeTab === "users") return "Admin Users";
		if (activeTab === "maintenance") return "Maintenance & Updates";
		return "Training Modules";
	});
	const hasRecordFilters = $derived(
		Boolean(recordQuery.trim() || recordWorkArea || recordModuleId),
	);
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

	function effectiveSync(
		override: boolean | null | undefined,
		globalEnabled: boolean,
	): boolean {
		return override ?? globalEnabled;
	}

	function syncTooltip(item: ModuleRow): string {
		const describe = (
			label: string,
			override: boolean | null | undefined,
			globalEnabled: boolean,
		) => {
			if (override === true) return `${label}: On (module override)`;
			if (override === false) return `${label}: Off (module override)`;
			return `${label}: ${globalEnabled ? "On" : "Off"} (global)`;
		};
		return `${describe("FileHold", item.filehold_enabled, fileholdEnabled)} · ${describe("SWP", item.swp_sync_enabled, swpSyncEnabled)}`;
	}

	function recordFileholdEnabled(item: CompletionRow): boolean {
		const mod = moduleById.get(item.module_id);
		return effectiveSync(mod?.filehold_enabled, fileholdEnabled);
	}

	function formatAllocation(item: ModuleRow): string {
		const areas = item.work_areas;
		const staff = item.staff_ids ?? [];
		if (areas.length === 0 && staff.length === 0) return "All staff";
		if (staff.length === 0) return areas.join(", ");
		const staffLabel =
			staff.length <= 3
				? `${staff.length} staff (${staff.join(", ")})`
				: `${staff.length} staff (${staff.slice(0, 3).join(", ")} +${staff.length - 3})`;
		if (areas.length === 0) return staffLabel;
		return `${areas.join(", ")} + ${staff.length} staff`;
	}

	function allocationTitle(item: ModuleRow): string {
		const parts: string[] = [];
		if (item.work_areas.length > 0) {
			parts.push(`Work areas: ${item.work_areas.join(", ")}`);
		}
		const staff = item.staff_ids ?? [];
		if (staff.length > 0) {
			parts.push(`Staff IDs: ${staff.join(", ")}`);
		}
		return parts.length > 0 ? parts.join(" · ") : "All staff";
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
			availableWorkAreas = saved.work_areas;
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
			availableWorkAreas = res.work_areas;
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

	function formatBytes(bytes: number): string {
		if (!Number.isFinite(bytes) || bytes < 1024) return `${Math.max(0, Math.round(bytes))} B`;
		const kb = bytes / 1024;
		if (kb < 1024) return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
		const mb = kb / 1024;
		if (mb < 1024) return `${mb.toFixed(mb >= 100 ? 0 : 1)} MB`;
		return `${(mb / 1024).toFixed(2)} GB`;
	}

	async function loadVideos() {
		loadingVideos = true;
		try {
			const listing = await api<VideoListing>("/api/admin/videos");
			availableVideos = listing.videos;
			videoFolderAvailable = listing.available;
			videoFolderError = listing.error ?? "";
			skippedMp4s = listing.skipped_mp4s ?? [];
		} catch (err) {
			availableVideos = [];
			videoFolderAvailable = false;
			videoFolderError =
				err instanceof Error ? err.message : "Could not load video folder";
			skippedMp4s = [];
		} finally {
			loadingVideos = false;
		}
	}

	function syncStatusTone(status: string): "compliant" | "critical" | "pending" {
		if (status === "ok" || status === "synced") return "compliant";
		if (status === "failed") return "critical";
		return "pending";
	}

	async function loadRecords() {
		loadingRecords = true;
		try {
			const params = new URLSearchParams();
			if (recordQuery.trim()) params.set("q", recordQuery.trim());
			if (recordWorkArea) params.set("work_area", recordWorkArea);
			if (recordModuleId) params.set("module_id", recordModuleId);
			const qs = params.toString();
			records = await api<CompletionRow[]>(
				`/api/admin/completions${qs ? `?${qs}` : ""}`,
			);
		} catch (err) {
			error =
				err instanceof Error ? err.message : "Could not load completion records";
		} finally {
			loadingRecords = false;
		}
	}

	function clearRecordFilters() {
		recordQuery = "";
		recordWorkArea = "";
		recordModuleId = "";
		void loadRecords();
	}

	async function reuploadFilehold(item: CompletionRow) {
		error = "";
		reuploadingId = item.id;
		try {
			await api(`/api/admin/completions/${item.id}/filehold`, {
				method: "POST",
			});
			toast.push({
				title: "Sent to FileHold",
				subtitle: `${item.staff_id} · ${item.module_title}`,
				tone: "compliant",
			});
			await Promise.all([
				loadRecords(),
				api<ExceptionRow[]>("/api/admin/exceptions").then((rows) => {
					exceptions = rows;
				}),
			]);
		} catch (err) {
			error =
				err instanceof Error ? err.message : "Could not upload to FileHold";
		} finally {
			reuploadingId = null;
		}
	}

	async function load() {
		const me = await api<{ ok: boolean; id: string; username: string }>("/api/admin/me");
		currentAdmin = { id: me.id, username: me.username };
		ready = true;
		const settings = await api<{
			video_base_path: string;
			staff_api_base: string;
			staff_api_endpoint: string;
			staff_api_key_set: boolean;
			filehold_enabled: boolean;
			filehold_folder_path: string;
			filehold_schema: string;
			swp_sync_enabled: boolean;
			maintenance: boolean;
		}>("/api/admin/settings");
		videoPath = settings.video_base_path;
		staffBase = settings.staff_api_base;
		staffEndpoint = settings.staff_api_endpoint;
		staffKeySet = settings.staff_api_key_set;
		fileholdEnabled = settings.filehold_enabled;
		fileholdFolderPath = settings.filehold_folder_path;
		fileholdSchema = settings.filehold_schema;
		swpSyncEnabled = settings.swp_sync_enabled === true;
		maintenance = settings.maintenance;
		staffKey = "";
		modules = await api<ModuleRow[]>("/api/admin/modules");
		exceptions = await api<ExceptionRow[]>("/api/admin/exceptions");
		availableWorkAreas = await api<string[]>("/api/admin/work-areas");
		adminUsers = await api<AdminUserRow[]>("/api/admin/users");
		void loadVideos();
		void loadRecords();
	}

	async function refreshAdminUsers() {
		adminUsers = await api<AdminUserRow[]>("/api/admin/users");
	}

	async function createAdminUser(event: Event) {
		event.preventDefault();
		if (!newAdminUsername.trim() || creatingAdmin) return;
		error = "";
		creatingAdmin = true;
		try {
			await api<AdminUserRow>("/api/admin/users", {
				method: "POST",
				body: JSON.stringify({
					username: newAdminUsername.trim(),
					password: newAdminPassword || undefined,
				}),
			});
			const createdName = newAdminUsername.trim();
			const usedDefault = !newAdminPassword;
			newAdminUsername = "";
			newAdminPassword = "";
			await refreshAdminUsers();
			toast.push({
				title: "Operator added",
				subtitle: usedDefault
					? `${createdName} created with default password TripleM.`
					: `${createdName} created.`,
				tone: "compliant",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not add operator";
		} finally {
			creatingAdmin = false;
		}
	}

	function startEditAdmin(user: AdminUserRow) {
		editingAdminId = user.id;
		editAdminUsername = user.username;
		editAdminActive = user.active;
		editAdminPassword = "";
	}

	function cancelEditAdmin() {
		editingAdminId = null;
		editAdminUsername = "";
		editAdminActive = true;
		editAdminPassword = "";
	}

	async function saveEditAdmin(user: AdminUserRow) {
		if (!editAdminUsername.trim() || savingAdminId) return;
		error = "";
		savingAdminId = user.id;
		try {
			const updated = await api<AdminUserRow>(`/api/admin/users/${user.id}`, {
				method: "PUT",
				body: JSON.stringify({
					username: editAdminUsername.trim(),
					active: editAdminActive,
					password: editAdminPassword || undefined,
				}),
			});
			if (currentAdmin?.id === updated.id) {
				currentAdmin = { id: updated.id, username: updated.username };
			}
			cancelEditAdmin();
			await refreshAdminUsers();
			toast.push({
				title: "Operator updated",
				subtitle: updated.username,
				tone: "compliant",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not update operator";
		} finally {
			savingAdminId = null;
		}
	}

	async function resetAdminPassword(user: AdminUserRow) {
		if (resettingAdminId) return;
		if (!window.confirm(`Reset password for "${user.username}" back to default TripleM?`)) {
			return;
		}
		error = "";
		resettingAdminId = user.id;
		try {
			const res = await api<{ ok: boolean; default_password: string }>(
				`/api/admin/users/${user.id}/reset-password`,
				{ method: "POST" },
			);
			await refreshAdminUsers();
			toast.push({
				title: "Password reset",
				subtitle: `${user.username} reset to ${res.default_password}.`,
				tone: "compliant",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not reset password";
		} finally {
			resettingAdminId = null;
		}
	}

	async function deleteAdminUser(user: AdminUserRow) {
		if (deletingAdminId) return;
		if (!window.confirm(`Delete operator "${user.username}"?`)) return;
		error = "";
		deletingAdminId = user.id;
		try {
			await api(`/api/admin/users/${user.id}`, { method: "DELETE" });
			if (editingAdminId === user.id) cancelEditAdmin();
			await refreshAdminUsers();
			toast.push({
				title: "Operator deleted",
				subtitle: user.username,
				tone: "info",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not delete operator";
		} finally {
			deletingAdminId = null;
		}
	}

	async function changeOwnPassword(event: Event) {
		event.preventDefault();
		error = "";
		if (!currentPassword || !nextPassword) {
			error = "Enter your current password and a new password.";
			return;
		}
		if (nextPassword !== confirmNextPassword) {
			error = "New passwords do not match.";
			return;
		}
		changingPassword = true;
		try {
			await api("/api/admin/me/password", {
				method: "POST",
				body: JSON.stringify({
					current_password: currentPassword,
					new_password: nextPassword,
				}),
			});
			currentPassword = "";
			nextPassword = "";
			confirmNextPassword = "";
			await refreshAdminUsers();
			toast.push({
				title: "Password updated",
				subtitle: "Your admin password has been changed.",
				tone: "compliant",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not change password";
		} finally {
			changingPassword = false;
		}
	}

	onMount(() => {
		void load().catch(() => {
			window.location.href = "/admin/login";
		});
	});

	async function savePath(event: Event) {
		event.preventDefault();
		error = "";
		savingPath = true;
		try {
			const saved = await api<{ video_base_path: string }>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({ video_base_path: videoPath }),
			});
			videoPath = saved.video_base_path;
			void loadVideos();
			toast.push({
				title: "Video folder saved",
				subtitle: videoPath || "Updated MP4 base path",
				tone: "compliant",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the folder";
		} finally {
			savingPath = false;
		}
	}

	async function saveStaffApi(event: Event) {
		event.preventDefault();
		error = "";
		savingStaffApi = true;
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
			toast.push({
				title: "Vision API saved",
				subtitle: "Lookup and filing settings updated on server.",
				tone: "compliant",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not save the Vision API";
		} finally {
			savingStaffApi = false;
		}
	}

	async function saveFileholdSettings(event: Event) {
		event.preventDefault();
		error = "";
		savingFilehold = true;
		try {
			const saved = await api<{
				filehold_enabled: boolean;
				filehold_folder_path: string;
				filehold_schema: string;
			}>("/api/admin/settings", {
				method: "PUT",
				body: JSON.stringify({
					filehold_enabled: fileholdEnabled,
					filehold_folder_path: fileholdFolderPath,
					filehold_schema: fileholdSchema,
				}),
			});
			fileholdEnabled = saved.filehold_enabled;
			fileholdFolderPath = saved.filehold_folder_path;
			fileholdSchema = saved.filehold_schema;
			toast.push({
				title: "FileHold settings saved",
				subtitle: fileholdEnabled
					? `Filing to ${fileholdSchema}`
					: "Certificate uploads paused.",
				tone: "compliant",
			});
		} catch (err) {
			error =
				err instanceof Error ? err.message : "Could not save FileHold settings";
		} finally {
			savingFilehold = false;
		}
	}

	async function saveSwpSyncSettings(event: Event) {
		event.preventDefault();
		error = "";
		savingSwpSync = true;
		try {
			const saved = await api<{ swp_sync_enabled: boolean }>(
				"/api/admin/settings",
				{
					method: "PUT",
					body: JSON.stringify({
						swp_sync_enabled: swpSyncEnabled,
					}),
				},
			);
			swpSyncEnabled = saved.swp_sync_enabled === true;
			toast.push({
				title: "SWP sync settings saved",
				subtitle: swpSyncEnabled
					? "Completions will write back to SWP."
					: "SWP write-back paused.",
				tone: "compliant",
			});
		} catch (err) {
			error =
				err instanceof Error ? err.message : "Could not save SWP sync settings";
		} finally {
			savingSwpSync = false;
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

	async function setMaintenance(enabled: boolean) {
		error = "";
		savingMaintenance = true;
		try {
			const saved = await api<{ maintenance: boolean }>("/api/admin/maintenance", {
				method: "POST",
				body: JSON.stringify({ enabled }),
			});
			maintenance = saved.maintenance;
			toast.push({
				title: saved.maintenance ? "Maintenance mode enabled" : "Maintenance mode disabled",
				subtitle: saved.maintenance
					? "Learner portal now displays the maintenance screen."
					: "Learner portal is live again.",
				tone: saved.maintenance ? "warning" : "compliant",
			});
			if (!saved.maintenance) {
				updateLog = "";
				countdown = 0;
			}
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not change maintenance mode";
		} finally {
			savingMaintenance = false;
		}
	}

	async function runUpdate() {
		error = "";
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
				toast.push({
					title: "Update applied",
					subtitle: result.message,
					tone: "info",
				});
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
		for (;;) {
			try {
				const res = await fetch("/api/health");
				if (res.ok) {
					window.location.reload();
					return;
				}
			} catch {
				// Process is restarting
			}
			await new Promise((resolve) => setTimeout(resolve, 1000));
		}
	}

	async function toggle(item: ModuleRow) {
		error = "";
		togglingId = item.id;
		try {
			await api(`/api/admin/modules/${item.id}/visible`, {
				method: "POST",
				body: JSON.stringify({ visible: !item.visible }),
			});
			await load();
			toast.push({
				title: item.visible ? "Module hidden" : "Module published",
				subtitle: `${item.doc_id} · ${item.title}`,
				tone: "info",
			});
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not update visibility";
		} finally {
			togglingId = null;
		}
	}

	async function retry(item: ExceptionRow) {
		error = "";
		retryingId = item.id;
		try {
			await api(`/api/admin/exceptions/${item.id}/retry`, { method: "POST" });
			toast.push({
				title: "Retry succeeded",
				subtitle: `Resolved ${item.kind} for StaffID ${item.staff_id ?? "—"}`,
				tone: "compliant",
			});
			await load();
		} catch (err) {
			error = err instanceof Error ? err.message : "Retry failed";
		} finally {
			retryingId = null;
		}
	}

	function resetForm() {
		editing = null;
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
		segments = [blankSegment()];
		modalError = "";
	}

	function openNewModal() {
		resetForm();
		modalOpen = true;
		void loadVideos();
	}

	async function edit(item: ModuleRow) {
		error = "";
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
				segments: {
					title: string;
					start_seconds: number;
					gate_seconds: number;
					questions: { prompt: string; choices: string[]; correct_indices: number[] }[];
				}[];
			}>(`/api/admin/modules/${item.id}`);
			editing = detail.id;
			docId = detail.doc_id;
			docLookupPending = false;
			docLookupError = "";
			docLookupMatched = "";
			lifetimeMonths = detail.lifetime_months ?? null;
			title = detail.title;
			selectedWorkAreas = [...detail.work_areas];
			workAreaPickerOpen = false;
			workAreaQuery = "";
			newWorkArea = "";
			selectedStaff = (detail.staff_members ?? detail.staff_ids.map((id) => ({
				staff_id: id,
				name: "",
				work_area: "",
			}))).slice();
			staffInput = "";
			staffError = "";
			staffSuggestions = [];
			staffDropdownOpen = false;
			filename = detail.video_filename;
			videoPickerOpen = false;
			videoQuery = "";
			visible = detail.visible;
			moduleFileholdOverride = overrideFromBool(detail.filehold_enabled);
			moduleSwpOverride = overrideFromBool(detail.swp_sync_enabled);
			void loadVideos();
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
			modalOpen = true;
		} catch (err) {
			error = err instanceof Error ? err.message : "Could not open the module";
		}
	}

	async function saveModule(event: Event) {
		event.preventDefault();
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
			await api("/api/admin/modules", {
				method: "POST",
				body: JSON.stringify({
					id: editing,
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
			const wasEditing = !!editing;
			const savedDocId = docId;
			modalOpen = false;
			resetForm();
			await load();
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

	async function logout() {
		await api("/api/admin/logout", { method: "POST" });
		window.location.href = "/admin/login";
	}

	function formatShortWhen(iso: string) {
		return new Date(iso).toLocaleString("en-AU", {
			dateStyle: "short",
			timeStyle: "short",
		});
	}
</script>

{#if ready}
	<div class="flex min-h-screen bg-canvas text-ink">
		<!-- Fixed 256px White Left Sidebar (Forklift Console Parity) -->
		<aside class="hidden w-64 shrink-0 flex-col justify-between border-r border-border-subtle bg-surface lg:flex">
			<div>
				<div class="flex h-16 flex-col justify-center border-b border-border-subtle px-5">
					<BrandLockup variant="navy" size="sm" label="WHS ADMIN" />
				</div>

				<div class="p-3">
					<p class="px-3 pb-1.5 text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
						Compliance Portal
					</p>
					<nav aria-label="Admin navigation" class="space-y-1">
						<button
							type="button"
							onclick={() => (activeTab = "modules")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "modules"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<LayoutGrid class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Modules</span>
							</span>
							<span class="rounded-full border border-navy-tint-border bg-surface px-2 py-0.5 font-mono text-[11px] text-navy tabular-nums">
								{modules.length}
							</span>
						</button>

						<button
							type="button"
							onclick={() => (activeTab = "records")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "records"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<FileCheck2 class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Records</span>
							</span>
							<span class="rounded-full border border-border-subtle bg-surface-alt px-2 py-0.5 font-mono text-[11px] text-ink-muted tabular-nums">
								{records.length}
							</span>
						</button>

						<button
							type="button"
							onclick={() => (activeTab = "exceptions")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "exceptions"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<AlertTriangle class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Exceptions</span>
							</span>
							<span
								class={`rounded-full border px-2 py-0.5 font-mono text-[11px] tabular-nums ${
									openExceptionsCount > 0
										? "border-critical-border bg-critical-bg text-critical"
										: "border-border-subtle bg-surface-alt text-ink-muted"
								}`}
							>
								{openExceptionsCount}
							</span>
						</button>

						<button
							type="button"
							onclick={() => (activeTab = "settings")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "settings"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<Settings class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Integrations</span>
							</span>
						</button>

						<button
							type="button"
							onclick={() => (activeTab = "users")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "users"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<Users class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Admin Users</span>
							</span>
							<span class="rounded-full border border-border-subtle bg-surface-alt px-2 py-0.5 font-mono text-[11px] text-ink-muted tabular-nums">
								{adminUsers.length}
							</span>
						</button>

						<button
							type="button"
							onclick={() => (activeTab = "maintenance")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "maintenance"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<Wrench class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Maintenance</span>
							</span>
							{#if maintenance}
								<span class="rounded-full border border-warning-border bg-warning-bg px-2 py-0.5 text-[10px] font-bold uppercase text-warning">
									On
								</span>
							{/if}
						</button>
					</nav>
				</div>
			</div>

			<div class="border-t border-border-subtle p-3">
				<a href="/" class="btn btn-secondary h-[36px] w-full px-3 text-[12px]">
					<ArrowLeft class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
					<span>Staff Training Portal</span>
				</a>
			</div>
		</aside>

		<div class="flex min-w-0 flex-1 flex-col">
			<!-- Sticky 64px Top Action Bar -->
			<header class="sticky top-0 z-20 flex h-16 shrink-0 items-center justify-between gap-3 border-b border-border-subtle bg-surface px-4 sm:px-6">
				<div class="flex min-w-0 items-center gap-3">
					<div class="lg:hidden">
						<BrandLockup variant="navy" size="sm" label="" />
					</div>
					<h1 class="truncate font-display text-[18px] font-bold tracking-[-0.02em] text-ink sm:text-[20px]">
						{tabTitle}
					</h1>
				</div>

				<div class="flex shrink-0 items-center gap-2">
					{#if currentAdmin}
						<span class="hidden rounded-full border border-border bg-surface-alt px-2.5 py-1 text-[12px] font-medium text-ink-secondary sm:inline-flex">
							{currentAdmin.username}
						</span>
					{/if}
					<button
						type="button"
						onclick={openNewModal}
						class="btn btn-primary h-[36px] px-3.5 text-[12px]"
					>
						<Plus class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
						<span>New Module</span>
					</button>
					<button
						type="button"
						onclick={() => void logout()}
						class="btn btn-ghost h-[36px] px-3 text-[12px]"
					>
						<LogOut class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
						<span>Log Out</span>
					</button>
				</div>
			</header>

			<!-- Tablet Section Tabs (<1024px) -->
			<div class="flex gap-1.5 overflow-x-auto border-b border-border-subtle bg-surface px-4 py-2 lg:hidden">
				<button
					type="button"
					onclick={() => (activeTab = "modules")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "modules"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Modules ({modules.length})
				</button>
				<button
					type="button"
					onclick={() => (activeTab = "records")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "records"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Records ({records.length})
				</button>
				<button
					type="button"
					onclick={() => (activeTab = "exceptions")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "exceptions"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Exceptions ({openExceptionsCount})
				</button>
				<button
					type="button"
					onclick={() => (activeTab = "settings")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "settings"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Integrations
				</button>
				<button
					type="button"
					onclick={() => (activeTab = "users")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "users"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Admin Users ({adminUsers.length})
				</button>
				<button
					type="button"
					onclick={() => (activeTab = "maintenance")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "maintenance"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Maintenance
				</button>
			</div>

			<main class="flex-1 space-y-5 p-4 sm:p-6">
				{#if error}
					<div
						role="alert"
						class="flex items-center justify-between gap-3 rounded-lg border border-critical-border bg-critical-bg px-4 py-3 text-[13px] font-medium text-critical"
					>
						<span>{error}</span>
						<button type="button" onclick={() => (error = "")} class="text-xs underline">
							Dismiss
						</button>
					</div>
				{/if}

				{#if activeTab === "modules"}
					{#if modules.length === 0}
						<div class="card-surface flex flex-wrap items-center justify-between gap-4 border-border p-6">
							<div>
								<p class="font-display text-[16px] font-semibold text-ink">No training modules yet</p>
								<p class="mt-0.5 text-[13px] text-ink-secondary">
									Create your first SWP video module and add quiz checkpoints.
								</p>
							</div>
							<button type="button" onclick={openNewModal} class="btn btn-primary h-[36px] px-4 text-[12px]">
								<Plus class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
								<span>New Module</span>
							</button>
						</div>
					{:else}
						<div class="overflow-hidden rounded-lg border border-border bg-surface">
							<div class="overflow-x-auto">
								<table class="w-full border-collapse text-left">
									<thead>
										<tr class="border-b border-border bg-surface-alt text-[12px] font-semibold text-ink-secondary">
											<th class="px-4 py-2.5">DocID</th>
											<th class="px-4 py-2.5">Module Title</th>
											<th class="px-4 py-2.5">Allocation</th>
											<th class="px-4 py-2.5">Video File</th>
											<th class="px-4 py-2.5">Sync</th>
											<th class="px-4 py-2.5">Status</th>
											<th class="px-4 py-2.5 text-right">Actions</th>
										</tr>
									</thead>
									<tbody class="divide-y divide-border-subtle text-[13px]">
										{#each modules as item, idx}
											{@const fhEffective = effectiveSync(item.filehold_enabled, fileholdEnabled)}
											{@const swpEffective = effectiveSync(item.swp_sync_enabled, swpSyncEnabled)}
											{@const hasOverride = item.filehold_enabled != null || item.swp_sync_enabled != null}
											<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"} h-[40px] hover:bg-navy-tint`}>
												<td class="whitespace-nowrap px-4 py-2 font-mono font-medium text-navy">
													{item.doc_id}
												</td>
												<td class="px-4 py-2 font-medium text-ink">{item.title}</td>
												<td
													class="px-4 py-2 text-ink-secondary"
													title={allocationTitle(item)}
												>
													{formatAllocation(item)}
												</td>
												<td class="px-4 py-2 font-mono text-[12px] text-ink-muted">
													{item.video_filename}
												</td>
												<td class="whitespace-nowrap px-4 py-2" title={syncTooltip(item)}>
													<div class="inline-flex flex-wrap items-center gap-1">
														{#if !fhEffective && !swpEffective}
															<span class="inline-flex items-center rounded-full border border-pending-border bg-pending-bg px-2 py-0.5 text-[11px] font-medium text-pending">
																Local only
															</span>
														{:else}
															{#if fhEffective}
																<span class="inline-flex items-center rounded-full border border-navy-tint-border bg-navy-tint px-2 py-0.5 text-[11px] font-semibold text-navy">
																	FileHold
																</span>
															{/if}
															{#if swpEffective}
																<span class="inline-flex items-center rounded-full border border-navy-tint-border bg-navy-tint px-2 py-0.5 text-[11px] font-semibold text-navy">
																	SWP
																</span>
															{/if}
														{/if}
														{#if hasOverride}
															<span class="inline-flex items-center rounded-full border border-warning-border bg-warning-bg px-1.5 py-0.5 text-[10px] font-semibold text-warning">
																Override
															</span>
														{/if}
													</div>
												</td>
												<td class="px-4 py-2">
													<StatusBadge
														tone={item.visible ? "compliant" : "pending"}
														label={item.visible ? "Visible" : "Hidden"}
													/>
												</td>
												<td class="whitespace-nowrap px-4 py-2 text-right">
													<button
														type="button"
														onclick={() => void edit(item)}
														class="btn btn-secondary mr-1.5 h-[32px] px-2.5 text-[12px]"
													>
														Edit
													</button>
													<button
														type="button"
														disabled={togglingId === item.id}
														onclick={() => void toggle(item)}
														class={`btn h-[32px] px-2.5 text-[12px] ${
															item.visible ? "btn-secondary" : "btn-primary"
														}`}
													>
														{item.visible ? "Hide" : "Show"}
													</button>
												</td>
											</tr>
										{/each}
									</tbody>
								</table>
							</div>
						</div>
					{/if}
				{:else if activeTab === "records"}
					<div class="space-y-4">
						<form
							class="card-surface grid grid-cols-1 gap-3 border-border p-4 md:grid-cols-[1.4fr_1fr_1.2fr_auto]"
							onsubmit={(event) => {
								event.preventDefault();
								void loadRecords();
							}}
						>
							<div>
								<label for="rec-q" class="mb-1 block text-[12px] font-semibold text-ink">
									Search Staff or DocID
								</label>
								<div class="relative">
									<Search
										class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-ink-muted"
										strokeWidth={2}
										aria-hidden="true"
									/>
									<input
										id="rec-q"
										type="text"
										bind:value={recordQuery}
										placeholder="StaffID, name, or DocID…"
										class="field-input h-[40px] pl-9 text-[13px]"
									/>
								</div>
							</div>

							<div>
								<label for="rec-area" class="mb-1 block text-[12px] font-semibold text-ink">
									Work Area
								</label>
								<select
									id="rec-area"
									bind:value={recordWorkArea}
									onchange={() => void loadRecords()}
									class="field-input h-[40px] text-[13px]"
								>
									<option value="">All work areas</option>
									{#each availableWorkAreas as area}
										<option value={area}>{area}</option>
									{/each}
								</select>
							</div>

							<div>
								<label for="rec-module" class="mb-1 block text-[12px] font-semibold text-ink">
									Module
								</label>
								<select
									id="rec-module"
									bind:value={recordModuleId}
									onchange={() => void loadRecords()}
									class="field-input h-[40px] text-[13px]"
								>
									<option value="">All modules</option>
									{#each modules as mod}
										<option value={mod.id}>{mod.doc_id} · {mod.title}</option>
									{/each}
								</select>
							</div>

							<div class="flex items-end gap-2">
								<button
									type="submit"
									disabled={loadingRecords}
									class="btn btn-primary h-[40px] px-3.5 text-[12px]"
								>
									<RefreshCw
										class={`h-3.5 w-3.5 ${loadingRecords ? "animate-spin" : ""}`}
										strokeWidth={2}
										aria-hidden="true"
									/>
									<span>{loadingRecords ? "Loading…" : "Filter"}</span>
								</button>
								{#if hasRecordFilters}
									<button
										type="button"
										onclick={clearRecordFilters}
										class="btn btn-secondary h-[40px] px-3 text-[12px]"
									>
										Clear
									</button>
								{/if}
							</div>
						</form>

						{#if loadingRecords && records.length === 0}
							<div class="card-surface flex items-center gap-2.5 border-border p-6 text-[13px] text-ink-secondary">
								<Loader2 class="h-4 w-4 animate-spin text-navy" strokeWidth={2} aria-hidden="true" />
								<span>Loading completion records…</span>
							</div>
						{:else if records.length === 0}
							<div class="card-surface flex flex-wrap items-center justify-between gap-3 border-border p-6">
								<div class="flex items-center gap-3">
									<FileCheck2 class="h-6 w-6 shrink-0 text-ink-muted" strokeWidth={1.75} aria-hidden="true" />
									<div>
										<p class="font-display text-[16px] font-semibold text-ink">
											No completion records found
										</p>
										<p class="mt-0.5 text-[13px] text-ink-secondary">
											{hasRecordFilters
												? "Try clearing or broadening your filters."
												: "Completed modules and signed PDF certificates will appear here."}
										</p>
									</div>
								</div>
								{#if hasRecordFilters}
									<button
										type="button"
										onclick={clearRecordFilters}
										class="btn btn-secondary h-[36px] px-3 text-[12px]"
									>
										Clear Filters
									</button>
								{/if}
							</div>
						{:else}
							<div class="overflow-hidden rounded-lg border border-border bg-surface">
								<div class="overflow-x-auto">
									<table class="w-full border-collapse text-left">
										<thead>
											<tr class="border-b border-border bg-surface-alt text-[12px] font-semibold text-ink-secondary">
												<th class="px-4 py-2.5">Completed</th>
												<th class="px-4 py-2.5">Staff</th>
												<th class="px-4 py-2.5">Module</th>
												<th class="px-4 py-2.5">SWP</th>
												<th class="px-4 py-2.5">FileHold</th>
												<th class="px-4 py-2.5 text-right">Actions</th>
											</tr>
										</thead>
										<tbody class="divide-y divide-border-subtle text-[13px]">
											{#each records as item, idx (item.id)}
												<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"} hover:bg-navy-tint`}>
													<td class="whitespace-nowrap px-4 py-2.5 text-[12px] text-ink-muted tabular-nums">
														{formatShortWhen(item.completed_at)}
													</td>
													<td class="px-4 py-2.5">
														<p class="font-medium text-ink">
															{item.staff_name || item.staff_id}
														</p>
														<p class="font-mono text-[11px] text-ink-muted">
															{item.staff_id}{#if item.work_area} · {item.work_area}{/if}
														</p>
													</td>
													<td class="px-4 py-2.5">
														<p class="font-medium text-ink">{item.module_title}</p>
														<p class="font-mono text-[11px] text-navy">{item.doc_id}</p>
													</td>
													<td class="whitespace-nowrap px-4 py-2.5">
														<StatusBadge
															tone={syncStatusTone(item.swp_status)}
															label={item.swp_status}
														/>
													</td>
													<td class="whitespace-nowrap px-4 py-2.5">
														<StatusBadge
															tone={syncStatusTone(item.filehold_status)}
															label={item.filehold_status}
														/>
													</td>
													<td class="whitespace-nowrap px-4 py-2.5 text-right">
														<div class="inline-flex items-center justify-end gap-1.5">
															<a
																href={`/api/admin/completions/${item.id}/pdf`}
																download
																title={`Download stored PDF (${formatBytes(item.pdf_size_bytes)})`}
																class="btn btn-secondary h-[32px] px-2.5 text-[12px]"
															>
																<Download class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
																<span>PDF</span>
															</a>
															{#if item.filehold_status !== "ok" && recordFileholdEnabled(item)}
																<button
																	type="button"
																	disabled={reuploadingId === item.id}
																	onclick={() => void reuploadFilehold(item)}
																	class="btn btn-primary h-[32px] px-2.5 text-[12px]"
																>
																	{#if reuploadingId === item.id}
																		<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
																		<span>Sending…</span>
																	{:else}
																		<Upload class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
																		<span>Send to FileHold</span>
																	{/if}
																</button>
															{/if}
														</div>
													</td>
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
							</div>
						{/if}
					</div>
				{:else if activeTab === "exceptions"}
					{#if exceptions.length === 0}
						<div class="card-surface flex items-center gap-3 border-border p-6">
							<CheckCircle2 class="h-6 w-6 shrink-0 text-compliant" strokeWidth={2} aria-hidden="true" />
							<div>
								<p class="font-display text-[16px] font-semibold text-ink">
									No external sync exceptions
								</p>
								<p class="mt-0.5 text-[13px] text-ink-secondary">
									All SWP updates and FileHold uploads are clear.
								</p>
							</div>
						</div>
					{:else}
						<div class="overflow-hidden rounded-lg border border-border bg-surface">
							<div class="overflow-x-auto">
								<table class="w-full border-collapse text-left">
									<thead>
										<tr class="border-b border-border bg-surface-alt text-[12px] font-semibold text-ink-secondary">
											<th class="px-4 py-2.5">Kind</th>
											<th class="px-4 py-2.5">StaffID</th>
											<th class="px-4 py-2.5">Created</th>
											<th class="px-4 py-2.5">Message</th>
											<th class="px-4 py-2.5">Status</th>
											<th class="px-4 py-2.5 text-right">Action</th>
										</tr>
									</thead>
									<tbody class="divide-y divide-border-subtle text-[13px]">
										{#each exceptions as item, idx}
											<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"} h-[40px] hover:bg-navy-tint`}>
												<td class="whitespace-nowrap px-4 py-2 font-mono text-ink">
													{item.kind}
												</td>
												<td class="whitespace-nowrap px-4 py-2 font-mono text-ink">
													{item.staff_id ?? "—"}
												</td>
												<td class="whitespace-nowrap px-4 py-2 text-[12px] text-ink-muted tabular-nums">
													{formatShortWhen(item.created_at)}
												</td>
												<td class="px-4 py-2 text-ink-secondary">{item.message}</td>
												<td class="px-4 py-2">
													<StatusBadge
														tone={item.resolved_at ? "compliant" : "critical"}
														label={item.resolved_at ? "Resolved" : "Open"}
													/>
												</td>
												<td class="whitespace-nowrap px-4 py-2 text-right">
													{#if !item.resolved_at}
														<button
															type="button"
															disabled={retryingId === item.id}
															onclick={() => void retry(item)}
															class="btn btn-primary h-[32px] px-3 text-[12px]"
														>
															{#if retryingId === item.id}
																<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
																<span>Retrying…</span>
															{:else}
																<RefreshCw class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
																<span>Retry</span>
															{/if}
														</button>
													{:else}
														<span class="text-[12px] text-ink-muted">—</span>
													{/if}
												</td>
											</tr>
										{/each}
									</tbody>
								</table>
							</div>
						</div>
					{/if}
				{:else if activeTab === "settings"}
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
									bind:value={videoPath}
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
									bind:value={staffBase}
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
									bind:value={staffEndpoint}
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
								{:else if fileholdEnabled}
									<StatusBadge tone="compliant" label="Active" />
								{:else}
									<StatusBadge tone="pending" label="Paused" />
								{/if}
							</div>

							<label class="flex cursor-pointer items-center gap-2.5 rounded-md border border-border-subtle bg-canvas px-3.5 py-2.5 text-[13px] font-semibold text-ink">
								<input
									type="checkbox"
									bind:checked={fileholdEnabled}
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
										bind:value={fileholdFolderPath}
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
										bind:value={fileholdSchema}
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
								{:else if swpSyncEnabled}
									<StatusBadge tone="compliant" label="Active" />
								{:else}
									<StatusBadge tone="pending" label="Paused" />
								{/if}
							</div>

							<label class="flex cursor-pointer items-center gap-2.5 rounded-md border border-border-subtle bg-canvas px-3.5 py-2.5 text-[13px] font-semibold text-ink">
								<input
									type="checkbox"
									bind:checked={swpSyncEnabled}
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
				{:else if activeTab === "users"}
					<div class="grid grid-cols-1 gap-5 xl:grid-cols-[1.6fr_1fr]">
						<section class="card-surface space-y-4 border-border p-5">
							<div>
								<h2 class="font-display text-[16px] font-semibold text-ink">
									Admin Operators
								</h2>
								<p class="mt-0.5 text-[13px] text-ink-secondary">
									Manage who can sign in to the WHS Admin Console. Resetting a password restores the default <code class="font-mono text-[12px]">TripleM</code>.
								</p>
							</div>

							<form
								class="grid grid-cols-1 gap-3 rounded-lg border border-border-subtle bg-canvas p-3.5 sm:grid-cols-[1fr_1fr_auto]"
								onsubmit={createAdminUser}
							>
								<div>
									<label for="new-admin-user" class="mb-1 block text-[12px] font-semibold text-ink">
										New Username
									</label>
									<input
										id="new-admin-user"
										type="text"
										maxlength={64}
										bind:value={newAdminUsername}
										placeholder="e.g. Alex"
										class="field-input h-[38px] text-[13px]"
									/>
								</div>
								<div>
									<label for="new-admin-pass" class="mb-1 block text-[12px] font-semibold text-ink">
										Password (optional)
									</label>
									<input
										id="new-admin-pass"
										type="password"
										autocomplete="new-password"
										bind:value={newAdminPassword}
										placeholder="Defaults to TripleM"
										class="field-input h-[38px] text-[13px]"
									/>
								</div>
								<div class="flex items-end">
									<button
										type="submit"
										disabled={creatingAdmin || !newAdminUsername.trim()}
										class="btn btn-primary h-[38px] w-full px-3.5 text-[12px] sm:w-auto"
									>
										<Plus class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
										<span>{creatingAdmin ? "Adding…" : "Add Operator"}</span>
									</button>
								</div>
							</form>

							<div class="overflow-hidden rounded-lg border border-border bg-surface">
								<div class="overflow-x-auto">
									<table class="w-full border-collapse text-left">
										<thead>
											<tr class="border-b border-border bg-surface-alt text-[12px] font-semibold text-ink-secondary">
												<th class="px-4 py-2.5">Username</th>
												<th class="px-4 py-2.5">Status</th>
												<th class="px-4 py-2.5">Updated</th>
												<th class="px-4 py-2.5 text-right">Actions</th>
											</tr>
										</thead>
										<tbody class="divide-y divide-border-subtle text-[13px]">
											{#each adminUsers as user, idx (user.id)}
												{@const isSelf = currentAdmin?.id === user.id}
												{@const isEditing = editingAdminId === user.id}
												<tr class={`${idx % 2 === 1 ? "bg-canvas" : "bg-surface"} hover:bg-navy-tint`}>
													{#if isEditing}
														<td class="px-4 py-2.5" colspan="3">
															<div class="flex flex-wrap items-center gap-2">
																<input
																	type="text"
																	aria-label="Edit username"
																	bind:value={editAdminUsername}
																	class="field-input h-[34px] w-40 text-[13px]"
																/>
																<input
																	type="password"
																	aria-label="New password optional"
																	autocomplete="new-password"
																	bind:value={editAdminPassword}
																	placeholder="New password (optional)"
																	class="field-input h-[34px] w-48 text-[13px]"
																/>
																<label class="inline-flex cursor-pointer items-center gap-1.5 text-[12px] font-semibold text-ink">
																	<input
																		type="checkbox"
																		bind:checked={editAdminActive}
																		disabled={isSelf}
																		class="h-4 w-4 accent-navy"
																	/>
																	<span>Active</span>
																</label>
															</div>
														</td>
														<td class="whitespace-nowrap px-4 py-2.5 text-right">
															<div class="inline-flex items-center justify-end gap-1.5">
																<button
																	type="button"
																	disabled={savingAdminId === user.id || !editAdminUsername.trim()}
																	onclick={() => void saveEditAdmin(user)}
																	class="btn btn-primary h-[32px] px-2.5 text-[12px]"
																>
																	<span>{savingAdminId === user.id ? "Saving…" : "Save"}</span>
																</button>
																<button
																	type="button"
																	onclick={cancelEditAdmin}
																	class="btn btn-secondary h-[32px] px-2.5 text-[12px]"
																>
																	<span>Cancel</span>
																</button>
															</div>
														</td>
													{:else}
														<td class="px-4 py-2.5 font-medium text-ink">
															<span>{user.username}</span>
															{#if isSelf}
																<span class="ml-1.5 inline-flex items-center rounded-full border border-navy-tint-border bg-navy-tint px-2 py-0.5 text-[10px] font-semibold text-navy">
																	You
																</span>
															{/if}
														</td>
														<td class="px-4 py-2.5">
															<StatusBadge
																tone={user.active ? "compliant" : "pending"}
																label={user.active ? "Active" : "Disabled"}
															/>
														</td>
														<td class="whitespace-nowrap px-4 py-2.5 text-[12px] text-ink-muted tabular-nums">
															{formatShortWhen(user.updated_at)}
														</td>
														<td class="whitespace-nowrap px-4 py-2.5 text-right">
															<div class="inline-flex items-center justify-end gap-1.5">
																<button
																	type="button"
																	onclick={() => startEditAdmin(user)}
																	class="btn btn-secondary h-[32px] px-2.5 text-[12px]"
																>
																	Edit
																</button>
																<button
																	type="button"
																	disabled={resettingAdminId === user.id}
																	onclick={() => void resetAdminPassword(user)}
																	class="btn btn-secondary h-[32px] px-2.5 text-[12px]"
																>
																	<KeyRound class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
																	<span>{resettingAdminId === user.id ? "Resetting…" : "Reset Password"}</span>
																</button>
																{#if !isSelf}
																	<button
																		type="button"
																		disabled={deletingAdminId === user.id}
																		onclick={() => void deleteAdminUser(user)}
																		aria-label={`Delete ${user.username}`}
																		class="btn btn-ghost h-[32px] px-2 text-[12px] text-critical hover:bg-critical-bg"
																	>
																		<Trash2 class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
																	</button>
																{/if}
															</div>
														</td>
													{/if}
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
							</div>
						</section>

						<form class="card-surface space-y-4 border-border p-5" onsubmit={changeOwnPassword}>
							<div>
								<h2 class="font-display text-[16px] font-semibold text-ink">
									Change My Password
								</h2>
								<p class="mt-0.5 text-[13px] text-ink-secondary">
									Update the password for <strong>{currentAdmin?.username ?? "your account"}</strong>. Minimum 6 characters.
								</p>
							</div>
							<div>
								<label for="pw-current" class="mb-1 block text-[12px] font-semibold text-ink">
									Current Password
								</label>
								<input
									id="pw-current"
									type="password"
									autocomplete="current-password"
									bind:value={currentPassword}
									class="field-input h-[40px] text-[13px]"
								/>
							</div>
							<div>
								<label for="pw-new" class="mb-1 block text-[12px] font-semibold text-ink">
									New Password
								</label>
								<input
									id="pw-new"
									type="password"
									autocomplete="new-password"
									bind:value={nextPassword}
									class="field-input h-[40px] text-[13px]"
								/>
							</div>
							<div>
								<label for="pw-confirm" class="mb-1 block text-[12px] font-semibold text-ink">
									Confirm New Password
								</label>
								<input
									id="pw-confirm"
									type="password"
									autocomplete="new-password"
									bind:value={confirmNextPassword}
									class="field-input h-[40px] text-[13px]"
								/>
							</div>
							<button
								type="submit"
								disabled={changingPassword}
								class="btn btn-primary h-[36px] px-4 text-[12px]"
							>
								<Save class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
								<span>{changingPassword ? "Updating…" : "Update Password"}</span>
							</button>
						</form>
					</div>
				{:else}
					<!-- Maintenance & Updates -->
					<section class="card-surface max-w-2xl space-y-4 border-border p-5">
						<div class="flex flex-wrap items-start justify-between gap-3">
							<div>
								<h2 class="font-display text-[16px] font-semibold text-ink">
									Maintenance &amp; Remote Update
								</h2>
								<p class="mt-0.5 text-[13px] text-ink-secondary">
									Turn on maintenance mode to pause learner access before running a pull, build, and restart.
								</p>
							</div>
							<StatusBadge
								tone={maintenance ? "warning" : "compliant"}
								label={maintenance ? "Maintenance On" : "Portal Live"}
							/>
						</div>

						<label class="flex cursor-pointer items-center gap-2.5 rounded-md border border-border-subtle bg-canvas px-3.5 py-2.5 text-[14px] font-semibold text-ink">
							<input
								id="maintenance"
								type="checkbox"
								checked={maintenance}
								disabled={updating || savingMaintenance}
								onchange={() => void setMaintenance(!maintenance)}
								class="h-4 w-4 accent-navy"
							/>
							<span>Enable maintenance mode</span>
						</label>

						{#if maintenance}
							<div class="space-y-4 border-t border-border-subtle pt-4">
								<label class="flex cursor-pointer items-center gap-2.5 text-[13px] text-ink-secondary">
									<input
										id="force-build"
										type="checkbox"
										bind:checked={forceBuild}
										disabled={updating}
										class="h-4 w-4 accent-navy"
									/>
									<span>Force <code class="font-mono text-[12px]">npm install</code> and <code class="font-mono text-[12px]">cargo build</code></span>
								</label>

								<button
									type="button"
									onclick={() => void runUpdate()}
									disabled={updating}
									class="btn btn-primary h-[36px] px-4 text-[12px]"
								>
									{#if updating}
										<Loader2 class="h-4 w-4 animate-spin" strokeWidth={2} aria-hidden="true" />
										<span>Running Update…</span>
									{:else}
										<RefreshCw class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
										<span>Pull, Build &amp; Restart</span>
									{/if}
								</button>

								{#if updating}
									<p class="text-[13px] text-ink-secondary">
										Running update commands. Output will appear below when complete.
									</p>
								{/if}

								{#if countdown > 0}
									<div class="rounded-md border border-info-border bg-info-bg px-3.5 py-2.5 text-[13px] font-medium text-info tabular-nums">
										Server restarting. Reloading in {countdown}s…
									</div>
								{/if}

								{#if updateLog}
									<pre class="max-h-80 overflow-auto whitespace-pre-wrap rounded-md border border-navy-dark bg-navy-dark p-3.5 font-mono text-[12px] text-industrial-grey">{updateLog}</pre>
								{/if}
							</div>
						{/if}
					</section>
				{/if}
			</main>

			<!-- 32px Deep Command Navy Telemetry Footer Bar -->
			<footer class="flex h-8 shrink-0 items-center justify-between bg-navy-dark px-4 text-[11px] text-industrial-grey tabular-nums">
				<div class="flex items-center gap-3">
					<span class="inline-flex items-center gap-1.5">
						<span class="h-2 w-2 rounded-full bg-compliant"></span>
						<span>{modules.length} Modules</span>
					</span>
					<span class="text-silver">·</span>
					<span>{visibleModulesCount} Visible</span>
					<span class="text-silver">·</span>
					<span class={openExceptionsCount > 0 ? "font-semibold text-alert-yellow" : ""}>
						{openExceptionsCount} Open {openExceptionsCount === 1 ? "Exception" : "Exceptions"}
					</span>
					{#if maintenance}
						<span class="text-silver">·</span>
						<span class="font-semibold text-alert-yellow">Maintenance Active</span>
					{/if}
				</div>
				<div class="hidden items-center gap-2 text-silver sm:flex">
					<kbd class="rounded bg-white/10 px-1.5 py-0.5 font-mono text-[10px] text-industrial-grey">Esc</kbd>
					<span>Close modal</span>
				</div>
			</footer>
		</div>
	</div>

	<!-- Create / Edit Module Modal -->
	<Modal
		open={modalOpen}
		title={editing ? `Edit Module · ${docId || "Module"}` : "Create Training Module"}
		maxWidth="max-w-[min(96vw,1560px)] lg:h-[min(90vh,880px)]"
		bodyClass="flex-1 min-h-0 overflow-y-auto p-0 lg:flex lg:flex-col lg:overflow-hidden"
		onclose={() => {
			modalOpen = false;
			resetForm();
		}}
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
								onclick={() => void loadVideos()}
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
				onclick={() => {
					modalOpen = false;
					resetForm();
				}}
				class="btn btn-secondary h-[36px] px-4 text-[12px]"
			>
				Cancel
			</button>
			<button
				type="submit"
				form="module-modal-form"
				disabled={modalPending}
				class="btn btn-primary h-[36px] px-4 text-[12px]"
			>
				{#if modalPending}
					<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
					<span>Saving…</span>
				{:else}
					<span>{editing ? "Save Changes" : "Create Module"}</span>
				{/if}
			</button>
		{/snippet}
	</Modal>
{/if}
