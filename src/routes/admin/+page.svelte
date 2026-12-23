<script lang="ts">
	import { onMount } from "svelte";
	import {
		AlertTriangle,
		ArrowLeft,
		BarChart3,
		CheckCircle2,
		Download,
		FileCheck2,
		LayoutGrid,
		Loader2,
		LogOut,
		Plus,
		RefreshCw,
		Search,
		Settings,
		Upload,
		Users,
		Wrench,
	} from "lucide-svelte";
	import BrandLockup from "$lib/components/BrandLockup.svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { toast } from "$lib/toast.svelte";
	import AdminUsersTab from "./AdminUsersTab.svelte";
	import InsightsTab from "./InsightsTab.svelte";
	import IntegrationsTab from "./IntegrationsTab.svelte";
	import ModuleEditorModal from "./ModuleEditorModal.svelte";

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
	type AdminUserRow = {
		id: string;
		username: string;
		active: boolean;
		created_at: string;
		updated_at: string;
	};
	type AdminTab = "modules" | "insights" | "records" | "exceptions" | "settings" | "users" | "maintenance";

	const RECORDS_PAGE_SIZE = 200;

	let activeTab = $state<AdminTab>("modules");
	let currentAdmin = $state<{ id: string; username: string } | null>(null);
	let adminUsers = $state<AdminUserRow[]>([]);
	let ready = $state(false);
	let error = $state("");
	let videoPath = $state("");
	let staffBase = $state("");
	let staffEndpoint = $state("");
	let staffKeySet = $state(false);
	let fileholdEnabled = $state(true);
	let fileholdFolderPath = $state("Human Resources/Scanned Personnel Records/{StaffID}");
	let fileholdSchema = $state("HR-WHS");
	let swpSyncEnabled = $state(false);
	let maintenance = $state(false);
	let forceBuild = $state(false);
	let updating = $state(false);
	let updateLog = $state("");
	let countdown = $state(0);
	let modules = $state<ModuleRow[]>([]);
	let records = $state<CompletionRow[]>([]);
	let hasMoreRecords = $state(false);
	let loadingMoreRecords = $state(false);
	let loadingRecords = $state(false);
	let recordQuery = $state("");
	let recordWorkArea = $state("");
	let recordModuleId = $state("");
	let reuploadingId = $state<string | null>(null);
	let exceptions = $state<ExceptionRow[]>([]);
	let retryingId = $state<string | null>(null);
	let togglingId = $state<string | null>(null);
	let savingMaintenance = $state(false);

	// Shared data for ModuleEditorModal
	let modalOpen = $state(false);
	let editingId = $state<string | null>(null);
	let availableWorkAreas = $state<string[]>([]);
	let availableVideos = $state<VideoFile[]>([]);
	let videoFolderAvailable = $state(true);
	let videoFolderError = $state("");
	let skippedMp4s = $state<string[]>([]);
	let loadingVideos = $state(false);

	const openExceptionsCount = $derived(
		exceptions.filter((item) => !item.resolved_at).length,
	);
	const visibleModulesCount = $derived(
		modules.filter((item) => item.visible).length,
	);
	const moduleById = $derived(new Map(modules.map((item) => [item.id, item])));
	const tabTitle = $derived.by(() => {
		if (activeTab === "insights") return "Training Insights";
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

	function formatBytes(bytes: number): string {
		if (!Number.isFinite(bytes) || bytes < 1024) return `${Math.max(0, Math.round(bytes))} B`;
		const kb = bytes / 1024;
		if (kb < 1024) return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
		const mb = kb / 1024;
		if (mb < 1024) return `${mb.toFixed(mb >= 100 ? 0 : 1)} MB`;
		return `${(mb / 1024).toFixed(2)} GB`;
	}

	function formatShortWhen(iso: string) {
		return new Date(iso).toLocaleString("en-AU", {
			dateStyle: "short",
			timeStyle: "short",
		});
	}

	function syncStatusTone(status: string): "compliant" | "critical" | "pending" {
		if (status === "ok" || status === "synced") return "compliant";
		if (status === "failed") return "critical";
		return "pending";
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

	async function loadRecords(append = false) {
		if (append) {
			loadingMoreRecords = true;
		} else {
			loadingRecords = true;
		}
		try {
			const params = new URLSearchParams();
			if (recordQuery.trim()) params.set("q", recordQuery.trim());
			if (recordWorkArea) params.set("work_area", recordWorkArea);
			if (recordModuleId) params.set("module_id", recordModuleId);
			params.set("limit", String(RECORDS_PAGE_SIZE + 1));
			params.set("offset", String(append ? records.length : 0));
			const rows = await api<CompletionRow[]>(
				`/api/admin/completions?${params.toString()}`,
			);
			hasMoreRecords = rows.length > RECORDS_PAGE_SIZE;
			const page = rows.slice(0, RECORDS_PAGE_SIZE);
			records = append ? [...records, ...page] : page;
		} catch (err) {
			error =
				err instanceof Error ? err.message : "Could not load completion records";
		} finally {
			if (append) {
				loadingMoreRecords = false;
			} else {
				loadingRecords = false;
			}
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

	function handleSettingsUpdated(next: {
		video_base_path?: string;
		staff_api_base?: string;
		staff_api_endpoint?: string;
		staff_api_key_set?: boolean;
		filehold_enabled?: boolean;
		filehold_folder_path?: string;
		filehold_schema?: string;
		swp_sync_enabled?: boolean;
	}) {
		if (next.video_base_path !== undefined) videoPath = next.video_base_path;
		if (next.staff_api_base !== undefined) staffBase = next.staff_api_base;
		if (next.staff_api_endpoint !== undefined) staffEndpoint = next.staff_api_endpoint;
		if (next.staff_api_key_set !== undefined) staffKeySet = next.staff_api_key_set;
		if (next.filehold_enabled !== undefined) fileholdEnabled = next.filehold_enabled;
		if (next.filehold_folder_path !== undefined) fileholdFolderPath = next.filehold_folder_path;
		if (next.filehold_schema !== undefined) fileholdSchema = next.filehold_schema;
		if (next.swp_sync_enabled !== undefined) swpSyncEnabled = next.swp_sync_enabled;
	}

	onMount(() => {
		void load().catch(() => {
			window.location.href = "/admin/login";
		});
	});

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

	function openNewModal() {
		editingId = null;
		modalOpen = true;
		void loadVideos();
	}

	function openEditModal(item: ModuleRow) {
		error = "";
		editingId = item.id;
		modalOpen = true;
		void loadVideos();
	}

	function closeModal() {
		modalOpen = false;
		editingId = null;
	}

	async function logout() {
		await api("/api/admin/logout", { method: "POST" });
		window.location.href = "/admin/login";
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
							onclick={() => (activeTab = "insights")}
							class={`btn w-full justify-between px-3 py-2 text-[14px] ${
								activeTab === "insights"
									? "border border-navy-tint-border bg-navy-tint font-semibold text-navy shadow-[0_1px_2px_rgba(15,23,42,0.05)]"
									: "border border-transparent font-medium text-ink-secondary hover:bg-surface-alt hover:text-ink"
							}`}
						>
							<span class="flex items-center gap-2.5">
								<BarChart3 class="h-4 w-4 shrink-0" strokeWidth={2} aria-hidden="true" />
								<span>Insights</span>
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
					onclick={() => (activeTab = "insights")}
					class={`btn h-[36px] px-3 text-[12px] whitespace-nowrap ${
						activeTab === "insights"
							? "border border-navy-tint-border bg-navy-tint text-navy"
							: "btn-secondary"
					}`}
				>
					Insights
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
														onclick={() => openEditModal(item)}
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
				{:else if activeTab === "insights"}
					<InsightsTab
						{modules}
						{availableWorkAreas}
						onerror={(msg) => (error = msg)}
					/>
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
								<div class="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle bg-surface-alt px-4 py-2.5 text-[12px] text-ink-secondary">
									<span class="tabular-nums">
										Showing {records.length} completion records{#if hasMoreRecords} (more available){/if}
									</span>
									{#if hasMoreRecords}
										<button
											type="button"
											disabled={loadingMoreRecords}
											onclick={() => void loadRecords(true)}
											class="btn btn-secondary h-[32px] px-3 text-[12px]"
										>
											{#if loadingMoreRecords}
												<Loader2 class="h-3.5 w-3.5 animate-spin" strokeWidth={2} aria-hidden="true" />
												<span>Loading…</span>
											{:else}
												<span>Load More</span>
											{/if}
										</button>
									{/if}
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
					<IntegrationsTab
						{videoPath}
						{staffBase}
						{staffEndpoint}
						{staffKeySet}
						{fileholdEnabled}
						{fileholdFolderPath}
						{fileholdSchema}
						{swpSyncEnabled}
						onerror={(msg) => (error = msg)}
						onupdated={handleSettingsUpdated}
						onvideopathsaved={() => void loadVideos()}
					/>
				{:else if activeTab === "users"}
					<AdminUsersTab
						{currentAdmin}
						{adminUsers}
						onerror={(msg) => (error = msg)}
						onrefresh={refreshAdminUsers}
						oncurrentadminupdate={(admin) => (currentAdmin = admin)}
					/>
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

	<ModuleEditorModal
		open={modalOpen}
		{editingId}
		{availableWorkAreas}
		{availableVideos}
		{videoFolderAvailable}
		{videoFolderError}
		{skippedMp4s}
		{loadingVideos}
		{fileholdEnabled}
		{swpSyncEnabled}
		onclose={closeModal}
		onsaved={load}
		onrefreshvideos={loadVideos}
		onworkareaschange={(areas) => (availableWorkAreas = areas)}
	/>
{/if}
