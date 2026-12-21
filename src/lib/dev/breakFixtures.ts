import type {
	AnswerResponse,
	CompletionResult,
	PlayState,
	Review,
} from "$lib/player";
import type { StaffSession } from "$lib/staff";

export type BreakDataset = "live" | "demo" | "worst" | "empty" | "one" | "huge";

export const BREAK_DATASETS: { id: BreakDataset; label: string }[] = [
	{ id: "live", label: "Live" },
	{ id: "demo", label: "Demo" },
	{ id: "worst", label: "Worst case" },
	{ id: "empty", label: "Empty" },
	{ id: "one", label: "One" },
	{ id: "huge", label: "1,000 rows" },
];

type CompletionSummary = {
	doc_id: string;
	title: string;
	completed_at: string;
};

type ModuleItem = {
	id: string;
	doc_id: string;
	title: string;
	work_areas: string[];
	last_completed_at: string | null;
	in_progress: boolean;
	position_seconds: number;
	completed_segments: number;
	segment_count: number;
};

type DatasetBundle = {
	staff: StaffSession;
	completions: CompletionSummary[];
	work_areas: string[];
	modules: ModuleItem[];
	play: PlayState;
	review: Review;
	completionResult: CompletionResult;
};

const STORAGE_KEY = "tm-lms-dev-data";
const VALID_DATASETS = new Set<string>(BREAK_DATASETS.map((item) => item.id));
const WORST_WORK_AREA =
	"Accessory Processing & Heavy Structural Fabrication — Benachrichtigungseinstellungen (APHSF-QLD)";
const DEFAULT_MODULE_ID = "11111111-1111-4111-8111-111111111111";

const SEEDED_WORK_AREAS = [
	"Accessory Processing (ASP)",
	"Accounts (ACC)",
	"Alum Assembly (ASE)",
	"Alum Processing (ALU)",
	"Design (DES)",
	"Engineering (ENG)",
	"Fit On Site (FOS)",
	"HR & Training (HRT)",
	"Info Tech (IT)",
	"Operations (OPS)",
	"Packaging (PAK)",
	"Paint (PAI)",
	"Production (PROD)",
	"QHS",
	"Sales (SAL)",
	"Sheet Proc (SHE)",
	"Steel Assembly (STE)",
	"Steel Proc (PRO)",
	"Stock Control (STO)",
	"TM Plating (TMP)",
	"TM1 Cafe (CAF)",
	"TMSAP",
	"TMSDS",
	"TMSQLD",
	"TMSSA",
	"TMSTG",
	"TMSTV",
	"TMSWA",
	"TMSWP",
	"Truck Assembly (TRK)",
	"Welding (WEL)",
];

let devSignedOut = false;
let silentMediaUrl: string | null = null;
const activeUnlocks = new Map<string, number>();

function isValidDataset(value: string | null): value is BreakDataset {
	return value !== null && VALID_DATASETS.has(value);
}

function getSilentMediaUrl(): string {
	if (typeof window === "undefined") return "";
	if (silentMediaUrl) return silentMediaUrl;
	const sampleRate = 8000;
	const seconds = 10;
	const numSamples = sampleRate * seconds;
	const buffer = new ArrayBuffer(44 + numSamples);
	const view = new DataView(buffer);
	const writeStr = (offset: number, str: string) => {
		for (let i = 0; i < str.length; i += 1) {
			view.setUint8(offset + i, str.charCodeAt(i));
		}
	};
	writeStr(0, "RIFF");
	view.setUint32(4, 36 + numSamples, true);
	writeStr(8, "WAVE");
	writeStr(12, "fmt ");
	view.setUint32(16, 16, true);
	view.setUint16(20, 1, true);
	view.setUint16(22, 1, true);
	view.setUint32(24, sampleRate, true);
	view.setUint32(28, sampleRate, true);
	view.setUint16(32, 1, true);
	view.setUint16(34, 8, true);
	writeStr(36, "data");
	view.setUint32(40, numSamples, true);
	new Uint8Array(buffer, 44).fill(0x80);
	const blob = new Blob([buffer], { type: "audio/wav" });
	silentMediaUrl = URL.createObjectURL(blob);
	return silentMediaUrl;
}

export function getBreakDataset(): BreakDataset {
	if (typeof window === "undefined") return "live";
	const url = new URL(window.location.href);
	const fromUrl = url.searchParams.get("data");
	if (isValidDataset(fromUrl)) {
		if (fromUrl === "live") {
			sessionStorage.removeItem(STORAGE_KEY);
		} else {
			sessionStorage.setItem(STORAGE_KEY, fromUrl);
		}
		return fromUrl;
	}
	const stored = sessionStorage.getItem(STORAGE_KEY);
	if (isValidDataset(stored) && stored !== "live") {
		url.searchParams.set("data", stored);
		window.history.replaceState(window.history.state, "", url.toString());
		return stored;
	}
	return "live";
}

export function setBreakDataset(mode: BreakDataset): void {
	if (typeof window === "undefined") return;
	devSignedOut = false;
	activeUnlocks.clear();
	const url = new URL(window.location.href);
	if (mode === "live") {
		sessionStorage.removeItem(STORAGE_KEY);
		url.searchParams.delete("data");
	} else {
		sessionStorage.setItem(STORAGE_KEY, mode);
		url.searchParams.set("data", mode);
	}
	window.history.replaceState(window.history.state, "", url.toString());
	window.dispatchEvent(new Event("tm-lms-staff-change"));
	window.dispatchEvent(new Event("tm-lms-dev-data-change"));
}

export function markDevSignedOut(): void {
	devSignedOut = true;
}

export function getDevStaff(): StaffSession | null | undefined {
	const mode = getBreakDataset();
	if (mode === "live") return undefined;
	if (devSignedOut) return null;
	return buildDataset(mode, DEFAULT_MODULE_ID).staff;
}

function buildDemo(moduleId: string): DatasetBundle {
	const staff: StaffSession = {
		staff_id: "1001",
		name: "Jane Carter",
		work_area: "Workshop",
	};
	return {
		staff,
		completions: [
			{
				doc_id: "SWP-1001",
				title: "Manual Handling Refresher",
				completed_at: "2026-12-10T04:15:00Z",
			},
			{
				doc_id: "SWP-1002",
				title: "Site Induction",
				completed_at: "2026-11-22T01:40:00Z",
			},
			{
				doc_id: "SWP-1004",
				title: "Workshop Forklift Safety",
				completed_at: "2026-10-08T23:05:00Z",
			},
		],
		work_areas: ["Workshop", "Warehouse", "QHS"],
		modules: [
			{
				id: DEFAULT_MODULE_ID,
				doc_id: "SWP-1001",
				title: "Manual Handling Refresher",
				work_areas: ["Workshop"],
				last_completed_at: null,
				in_progress: true,
				position_seconds: 95,
				completed_segments: 1,
				segment_count: 2,
			},
			{
				id: "22222222-2222-4222-8222-222222222222",
				doc_id: "SWP-1002",
				title: "Site Induction",
				work_areas: [],
				last_completed_at: "2026-11-22T01:40:00Z",
				in_progress: false,
				position_seconds: 0,
				completed_segments: 1,
				segment_count: 1,
			},
			{
				id: "33333333-3333-4333-8333-333333333333",
				doc_id: "SWP-1005",
				title: "Hearing Protection Essentials",
				work_areas: ["Workshop", "Production (PROD)"],
				last_completed_at: null,
				in_progress: false,
				position_seconds: 0,
				completed_segments: 0,
				segment_count: 2,
			},
		],
		play: {
			module_id: moduleId,
			doc_id: "SWP-1001",
			title: "Manual Handling Refresher",
			video_url: getSilentMediaUrl(),
			can_seek: false,
			cycle: 1,
			unlocked_segment: 0,
			position_seconds: 2.2,
			segment_results: {},
			has_completion: false,
			segments: [
				{
					id: "a1111111-1111-4111-8111-111111111111",
					position: 0,
					title: "Assess the load",
					start_seconds: 0,
					gate_seconds: 2.2,
					questions: [
						{
							id: "b1111111-1111-4111-8111-111111111201",
							position: 0,
							prompt: "What do you check before you lift?",
							choices: [
								"The weight, the path, and where you will put it down",
								"Only the colour of the box",
								"Whether someone else is watching",
							],
							select_count: 1,
						},
						{
							id: "b1111111-1111-4111-8111-111111111202",
							position: 1,
							prompt: "Select the two steps required for a safe team lift:",
							choices: [
								"Agree on who leads the count",
								"Confirm a clear path to the drop point",
								"Lift as fast as possible",
							],
							select_count: 2,
						},
					],
				},
				{
					id: "a1111111-1111-4111-8111-111111111112",
					position: 1,
					title: "Lift and move",
					start_seconds: 2.2,
					gate_seconds: 4.6,
					questions: [
						{
							id: "b1111111-1111-4111-8111-111111111203",
							position: 0,
							prompt: "When should you twist your back while carrying a load?",
							choices: [
								"Never. Turn your feet instead",
								"When you need to hurry",
								"Only above shoulder height",
							],
							select_count: 1,
						},
					],
				},
			],
		},
		review: {
			module_id: moduleId,
			doc_id: "SWP-1001",
			title: "Manual Handling Refresher",
			staff_id: staff.staff_id,
			staff_name: staff.name,
			work_area: staff.work_area,
			segments: [
				{
					title: "Assess the load",
					result: "tick",
					questions: [
						{
							prompt: "What do you check before you lift?",
							choices: [
								"The weight, the path, and where you will put it down",
								"Only the colour of the box",
								"Whether someone else is watching",
							],
							chosen_indices: [0],
							correct_indices: [0],
						},
					],
				},
				{
					title: "Lift and move",
					result: "tick",
					questions: [
						{
							prompt: "When should you twist your back while carrying a load?",
							choices: [
								"Never. Turn your feet instead",
								"When you need to hurry",
								"Only above shoulder height",
							],
							chosen_indices: [0],
							correct_indices: [0],
						},
					],
				},
			],
		},
		completionResult: {
			completion_id: "c1111111-1111-4111-8111-111111111111",
			completed_at: "2026-12-21T00:00:00Z",
			swp_status: "ok",
			filehold_status: "ok",
			exceptions: [],
		},
	};
}

function buildWorst(moduleId: string): DatasetBundle {
	const staff: StaffSession = {
		staff_id: "EMP-NORTHWIND-QLD-HEAVY-FABRICATION-2026-000048291-A7B9C3D5E1F2",
		name: "Aleksandra Wiśniewska-Kowalczyk",
		work_area: WORST_WORK_AREA,
	};
	const worstTitle =
		"Overhead Gantry Crane Isolation, Lockout/Tagout & Rigging Safety Refresher — Heavy Structural Fabrication Bay 4 (Đặng Thị Ngọc Hân)";
	const worstDocId = "SWP-WHS-2026-OVERHEAD-CRANE-LOCKOUT-TAGOUT-REV14";

	return {
		staff,
		completions: [
			{
				doc_id:
					"SWP-WHS-2026-HEAVY-FABRICATION-OVERHEAD-GANTRY-CRANE-ISOLATION-REV14",
				title:
					"Overhead Gantry Crane Isolation, Lockout/Tagout & Rigging Safety Refresher — Heavy Structural Fabrication Bay 4 (Revised Q4 2026)",
				completed_at: "2025-12-31T23:30:00-08:00",
			},
			{
				doc_id: "SWP-VN-02",
				title:
					"Đặng Thị Ngọc Hân — Safe Chemical Handling & Ventilation (Thử nghiệm tiếng Việt)",
				completed_at: "2026-12-20T04:15:00Z",
			},
			{
				doc_id: "SWP-ESC-03",
				title:
					"<script>alert(1)</script> &amp; **Escaping Check** — Q3 Board Deck — FINAL (revised) v12 [approved].pdf",
				completed_at: "2026-11-05T11:20:00Z",
			},
			{
				doc_id: "SWP-RTL-04",
				title: "نور الهدى عبد الرحمن — إجراءات السلامة المهنية في الورشة",
				completed_at: "2026-09-14T08:00:00Z",
			},
			{
				doc_id: "SWP-1970",
				title: "J",
				completed_at: "1970-01-01T00:00:00Z",
			},
			{
				doc_id: "SWP-DE-06",
				title:
					"Benachrichtigungseinstellungen — Arbeitssicherheit & Brandschutzunterweisung",
				completed_at: "2026-06-01T00:00:00Z",
			},
			{
				doc_id: "SWP-CJK-07",
				title: "王秀英 — 车间安全操作规程与紧急疏散演练",
				completed_at: "2026-04-12T06:30:00Z",
			},
			{
				doc_id: "SWP-EM-08",
				title: "🦊 Fox & 👩🏽‍💻 Priya — Forklift Pedestrian Exclusion Zones",
				completed_at: "2026-02-19T14:45:00Z",
			},
		],
		work_areas: [...SEEDED_WORK_AREAS, WORST_WORK_AREA],
		modules: [
			{
				id: DEFAULT_MODULE_ID,
				doc_id: "SWP-WHS-2026-OVERHEAD-CRANE-LOCKOUT-REV14",
				title:
					"Overhead Gantry Crane Isolation, Lockout/Tagout, Sling Inspection & Load Path Clearance Procedure — Heavy Fabrication Bays 1–4",
				work_areas: [
					"AccessoryProcessingAndHeavyStructuralFabricationDepartment",
					"Steel Assembly (STE)",
					"Welding (WEL)",
					"Paint (PAI)",
					"Packaging (PAK)",
					"Alum Assembly (ASE)",
					"Alum Processing (ALU)",
					"Engineering (ENG)",
					"Fit On Site (FOS)",
					"QHS",
					"Operations (OPS)",
					"Truck Assembly (TRK)",
				],
				last_completed_at: null,
				in_progress: true,
				position_seconds: 6305,
				completed_segments: 2,
				segment_count: 6,
			},
			{
				id: "22222222-2222-4222-8222-222222222202",
				doc_id: "SWP-VN-02",
				title:
					"Đặng Thị Ngọc Hân — Quy trình an toàn hóa chất và thông gió xưởng sản xuất",
				work_areas: [
					WORST_WORK_AREA,
					"Sheet Metal & Heavy Plate Processing (SHE-LONG-BAY)",
				],
				last_completed_at: "2025-12-31T23:30:00-08:00",
				in_progress: false,
				position_seconds: 0,
				completed_segments: 3,
				segment_count: 3,
			},
			{
				id: "22222222-2222-4222-8222-222222222203",
				doc_id: "9f8e7d6c-5b4a-4c3d-8e2f-1a0b9c8d7e6f",
				title:
					"Benachrichtigungseinstellungen: Arbeitssicherheitsunterweisung_2026_Final_v12.pdf",
				work_areas: [],
				last_completed_at: null,
				in_progress: false,
				position_seconds: 0,
				completed_segments: 0,
				segment_count: 2,
			},
			{
				id: "22222222-2222-4222-8222-222222222204",
				doc_id: "A",
				title:
					"<script>alert(1)</script> &amp; **Manual Handling**\nLine two check",
				work_areas: ["QHS"],
				last_completed_at: null,
				in_progress: false,
				position_seconds: 0,
				completed_segments: 0,
				segment_count: 1,
			},
			{
				id: "22222222-2222-4222-8222-222222222205",
				doc_id: "SWP-2",
				title: "J",
				work_areas: ["TM1 Cafe (CAF)"],
				last_completed_at: null,
				in_progress: true,
				position_seconds: 77040,
				completed_segments: 4,
				segment_count: 5,
			},
			{
				id: "22222222-2222-4222-8222-222222222206",
				doc_id: "SWP-RTL-06",
				title: "نور الهدى عبد الرحمن — إجراءات الإخلاء الطارئ في الموقع",
				work_areas: ["TMSQLD"],
				last_completed_at: "1970-01-01T00:00:00Z",
				in_progress: false,
				position_seconds: 0,
				completed_segments: 2,
				segment_count: 2,
			},
			{
				id: "22222222-2222-4222-8222-222222222207",
				doc_id: "SWP-EL-07",
				title:
					"👩🏽‍💻 Priya & 王秀英 — Electrical Isolation & Residual Current Device Testing",
				work_areas: ["Info Tech (IT)", "Engineering (ENG)", "TMSWP"],
				last_completed_at: null,
				in_progress: false,
				position_seconds: 0,
				completed_segments: 0,
				segment_count: 3,
			},
		],
		play: {
			module_id: moduleId,
			doc_id: worstDocId,
			title: worstTitle,
			video_url: getSilentMediaUrl(),
			can_seek: false,
			cycle: 1,
			unlocked_segment: 2,
			position_seconds: 4.0,
			segment_results: { "0": "tick", "1": "cross" },
			has_completion: true,
			segments: [
				{
					id: "w-seg-0",
					position: 0,
					title:
						"Pre-Start Inspection & Overhead Crane Load Path Clearance Verification",
					start_seconds: 0,
					gate_seconds: 2.0,
					questions: [],
				},
				{
					id: "w-seg-1",
					position: 1,
					title:
						"Benachrichtigungseinstellungen: Arbeitssicherheitsunterweisung_Lockout_Tagout_2026",
					start_seconds: 2.0,
					gate_seconds: 3.0,
					questions: [],
				},
				{
					id: "w-seg-2",
					position: 2,
					title:
						"Đặng Thị Ngọc Hân — Multi-Point Energy Isolation, Tag Verification & Supervisor Sign-Off Procedure",
					start_seconds: 3.0,
					gate_seconds: 4.0,
					questions: [
						{
							id: "w-q-1",
							position: 0,
							prompt:
								"Before isolating Bay 4 gantry crane, review the latest controlled procedure at https://example.com/workspaces/triple-m/whs/procedures/9f8e7d6c5b4a?tab=lockout&filter=unresolved — which step must happen first?",
							choices: [
								"Notify the area supervisor, clear all personnel from the suspended load exclusion zone, verify the crane pendant is lowered to rest height, apply personal danger locks and completed out-of-service tags at the main isolator panel, and attempt a controlled start test to confirm zero energy state before starting work.",
								"Email bartholomew.fitzgerald@northwind-industries-holdings.example.com — submit SWP_WHS_2026_CRANE_ISOLATION_VERIFICATION_FORM_FINAL_V12.pdf",
								"J",
								"<script>alert(1)</script> &amp; **Lock out and test for dead before touching the gantry**",
							],
							select_count: 1,
						},
						{
							id: "w-q-2",
							position: 1,
							prompt:
								"Đặng Thị Ngọc Hân — Kiểm tra an toàn Benachrichtigungseinstellungen: select all three mandatory isolation checks required before removing any guard or structural cover.",
							choices: [
								"Apply your individual padlock with current contact details and date on the Danger Tag",
								"Verify stored hydraulic, pneumatic, and gravitational energy has been dissipated or physically blocked",
								"Perform a documented try-start verification after the isolator is switched to OFF",
								"Ask a nearby apprentice to verbally watch the main switchboard instead of locking it out",
								"Short",
								"Leave the pendant key in the crane control box while waiting for replacement slings from Stock Control (STO)",
							],
							select_count: 3,
						},
						{
							id: "w-q-3",
							position: 2,
							prompt:
								"نور الهدى عبد الرحمن — ماذا تفعل إذا لاحظت تلفاً في حزام الرفع أثناء الفحص اليومي؟",
							choices: [
								"أوقف الاستخدام فوراً وأبلغ المشرف وضع بطاقة خارج الخدمة",
								"استمر في الرفع بحذر حتى نهاية الوردية",
							],
							select_count: 1,
						},
					],
				},
				{
					id: "w-seg-3",
					position: 3,
					title: "J",
					start_seconds: 4.0,
					gate_seconds: 6.0,
					questions: [],
				},
				{
					id: "w-seg-4",
					position: 4,
					title: "نور الهدى عبد الرحمن — إجراءات الإخلاء",
					start_seconds: 6.0,
					gate_seconds: 3665,
					questions: [],
				},
				{
					id: "w-seg-5",
					position: 5,
					title:
						"Final Load Testing & Post-Maintenance Re-Energisation Audit (Bay 4)",
					start_seconds: 3665,
					gate_seconds: 7384,
					questions: [],
				},
			],
		},
		review: {
			module_id: moduleId,
			doc_id: worstDocId,
			title: worstTitle,
			staff_id: staff.staff_id,
			staff_name: staff.name,
			work_area: staff.work_area,
			segments: [
				{
					title:
						"Pre-Start Inspection & Overhead Crane Load Path Clearance Verification",
					result: "tick",
					questions: [
						{
							prompt:
								"Review https://example.com/workspaces/triple-m/whs/procedures/9f8e7d6c5b4a?tab=lockout&filter=unresolved — which isolation confirmation must be completed before lifting?",
							choices: [
								"Notify the area supervisor, clear all personnel from the suspended load exclusion zone, verify the crane pendant is lowered to rest height, apply personal danger locks and completed out-of-service tags at the main isolator panel, and confirm zero energy state.",
								"Email bartholomew.fitzgerald@northwind-industries-holdings.example.com — submit SWP_WHS_2026_CRANE_ISOLATION_VERIFICATION_FORM_FINAL_V12.pdf",
							],
							chosen_indices: [0],
							correct_indices: [0],
						},
					],
				},
				{
					title:
						"Benachrichtigungseinstellungen: Arbeitssicherheitsunterweisung_Lockout_Tagout_2026",
					result: "cross",
					questions: [
						{
							prompt:
								"Đặng Thị Ngọc Hân — Select all required checks before removing a guard:",
							choices: [
								"Apply personal padlock with name and date on the Danger Tag",
								"Dissipate or block stored hydraulic, pneumatic, and gravitational energy",
								"Complete a try-start test after isolation",
							],
							chosen_indices: [0, 1],
							correct_indices: [0, 1, 2],
						},
					],
				},
				{
					title:
						"<script>alert(1)</script> &amp; **Escaping & Unanswered Check**",
					result: "cross",
					questions: [
						{
							prompt:
								"Confirm submission contact: bartholomew.fitzgerald@northwind-industries-holdings.example.com",
							choices: ["Confirmed", "Not confirmed"],
							chosen_indices: [],
							correct_indices: [0],
						},
					],
				},
				{
					title: "نور الهدى عبد الرحمن — إجراءات الإخلاء",
					result: "tick",
					questions: [
						{
							prompt:
								"ماذا تفعل إذا لاحظت تلفاً في حزام الرفع أثناء الفحص اليومي؟",
							choices: [
								"أوقف الاستخدام فوراً وأبلغ المشرف وضع بطاقة خارج الخدمة",
								"استمر في الرفع بحذر",
							],
							chosen_indices: [0],
							correct_indices: [0],
						},
					],
				},
			],
		},
		completionResult: {
			completion_id: "c-worst-1",
			completed_at: "2025-12-31T23:30:00-08:00",
			swp_status: "failed",
			filehold_status: "failed",
			exceptions: [
				{
					id: "ex-1",
					kind: "swp_update",
					message:
						"Upstream MSSQL/SWP API returned HTTP 503 Service Unavailable for EMP-NORTHWIND-QLD-HEAVY-FABRICATION-2026-000048291-A7B9C3D5E1F2",
				},
				{
					id: "ex-2",
					kind: "filehold_upload",
					message:
						"FileHold rejected upload filename exceeding 128 bytes for HR-WHS schema",
				},
			],
		},
	};
}

function buildEmpty(moduleId: string): DatasetBundle {
	const staff: StaffSession = {
		staff_id: "1004",
		name: "Jo",
		work_area: "",
	};
	return {
		staff,
		completions: [],
		work_areas: [],
		modules: [],
		play: {
			module_id: moduleId,
			doc_id: "SWP-EMPTY",
			title: "Empty Module",
			video_url: getSilentMediaUrl(),
			can_seek: false,
			cycle: 1,
			unlocked_segment: 0,
			position_seconds: 0,
			segment_results: {},
			has_completion: false,
			segments: [],
		},
		review: {
			module_id: moduleId,
			doc_id: "SWP-EMPTY",
			title: "Empty Module",
			staff_id: staff.staff_id,
			staff_name: staff.name,
			work_area: staff.work_area,
			segments: [],
		},
		completionResult: {
			completion_id: "c-empty-1",
			completed_at: "2026-12-21T00:00:00Z",
			swp_status: "ok",
			filehold_status: "ok",
			exceptions: [],
		},
	};
}

function buildOne(moduleId: string): DatasetBundle {
	const staff: StaffSession = {
		staff_id: "1",
		name: "J",
		work_area: "QHS",
	};
	return {
		staff,
		completions: [
			{
				doc_id: "SWP-1",
				title: "Manual Handling Refresher",
				completed_at: "2026-12-20T09:00:00Z",
			},
		],
		work_areas: ["QHS"],
		modules: [
			{
				id: DEFAULT_MODULE_ID,
				doc_id: "SWP-1",
				title: "Manual Handling Refresher",
				work_areas: ["QHS"],
				last_completed_at: null,
				in_progress: false,
				position_seconds: 0,
				completed_segments: 0,
				segment_count: 1,
			},
		],
		play: {
			module_id: moduleId,
			doc_id: "SWP-1",
			title: "Manual Handling Refresher",
			video_url: getSilentMediaUrl(),
			can_seek: false,
			cycle: 1,
			unlocked_segment: 0,
			position_seconds: 2.0,
			segment_results: {},
			has_completion: false,
			segments: [
				{
					id: "one-seg-0",
					position: 0,
					title: "Assess the load",
					start_seconds: 0,
					gate_seconds: 2.0,
					questions: [
						{
							id: "one-q-0",
							position: 0,
							prompt: "Check the load weight before lifting.",
							choices: ["Yes", "No"],
							select_count: 1,
						},
					],
				},
			],
		},
		review: {
			module_id: moduleId,
			doc_id: "SWP-1",
			title: "Manual Handling Refresher",
			staff_id: staff.staff_id,
			staff_name: staff.name,
			work_area: staff.work_area,
			segments: [
				{
					title: "Assess the load",
					result: "tick",
					questions: [
						{
							prompt: "Check the load weight before lifting.",
							choices: ["Yes", "No"],
							chosen_indices: [0],
							correct_indices: [0],
						},
					],
				},
			],
		},
		completionResult: {
			completion_id: "c-one-1",
			completed_at: "2026-12-21T00:00:00Z",
			swp_status: "ok",
			filehold_status: "ok",
			exceptions: [],
		},
	};
}

function buildHuge(moduleId: string): DatasetBundle {
	const staff: StaffSession = {
		staff_id: "1001",
		name: "Christopher Alexander Montgomery III",
		work_area: "Production (PROD)",
	};
	const count = 1284;
	const baseTime = new Date("2026-12-21T00:00:00Z").getTime();
	const completions: CompletionSummary[] = Array.from(
		{ length: count },
		(_, idx) => ({
			doc_id: `SWP-${String(idx + 1).padStart(4, "0")}`,
			title: `Safe Work Procedure Module ${idx + 1} — ${SEEDED_WORK_AREAS[idx % SEEDED_WORK_AREAS.length]}`,
			completed_at: new Date(baseTime - idx * 86_400_000).toISOString(),
		}),
	);
	const modules: ModuleItem[] = Array.from({ length: count }, (_, idx) => {
		const mod = idx % 3;
		const area = SEEDED_WORK_AREAS[idx % SEEDED_WORK_AREAS.length];
		return {
			id:
				idx === 0
					? DEFAULT_MODULE_ID
					: `99999999-9999-4999-8999-${String(idx).padStart(12, "0")}`,
			doc_id: `SWP-${String(idx + 1).padStart(4, "0")}`,
			title: `Safe Work Procedure Refresher #${idx + 1} (${area})`,
			work_areas: mod === 2 ? [] : [area],
			last_completed_at:
				mod === 1 ? new Date(baseTime - idx * 86_400_000).toISOString() : null,
			in_progress: mod === 0,
			position_seconds: mod === 0 ? 45 + (idx % 300) : 0,
			completed_segments: mod === 1 ? 4 : mod === 0 ? (idx % 3) + 1 : 0,
			segment_count: 4,
		};
	});
	const segments = Array.from({ length: 25 }, (_, idx) => ({
		id: `huge-seg-${idx}`,
		position: idx,
		title: `Checkpoint ${idx + 1}: Operational Control Verification`,
		start_seconds: idx * 0.3,
		gate_seconds: idx === 12 ? 2.5 : (idx + 1) * 0.3,
		questions:
			idx === 12
				? [
						{
							id: "huge-q-12",
							position: 0,
							prompt: "Confirm the required PPE before entering the bay.",
							choices: [
								"Safety glasses, hearing protection, and steel-cap boots",
								"No PPE required",
							],
							select_count: 1,
						},
					]
				: [],
	}));
	const segmentResults: Record<string, string> = {};
	for (let i = 0; i < 12; i += 1) {
		segmentResults[String(i)] = i % 5 === 0 ? "cross" : "tick";
	}
	return {
		staff,
		completions,
		work_areas: SEEDED_WORK_AREAS,
		modules,
		play: {
			module_id: moduleId,
			doc_id: "SWP-1284",
			title: "High-Volume Compliance Induction (25 Checkpoints)",
			video_url: getSilentMediaUrl(),
			can_seek: false,
			cycle: 1,
			unlocked_segment: 12,
			position_seconds: 2.5,
			segment_results: segmentResults,
			has_completion: true,
			segments,
		},
		review: {
			module_id: moduleId,
			doc_id: "SWP-1284",
			title: "High-Volume Compliance Induction (25 Checkpoints)",
			staff_id: staff.staff_id,
			staff_name: staff.name,
			work_area: staff.work_area,
			segments: Array.from({ length: 25 }, (_, idx) => ({
				title: `Checkpoint ${idx + 1}: Operational Control Verification`,
				result: idx % 5 === 0 ? "cross" : "tick",
				questions: [
					{
						prompt: `Question ${idx + 1}: Confirm control step before proceeding.`,
						choices: ["Confirmed and verified", "Skipped", "Unsure"],
						chosen_indices: [idx % 5 === 0 ? 1 : 0],
						correct_indices: [0],
					},
				],
			})),
		},
		completionResult: {
			completion_id: "c-huge-1",
			completed_at: "2026-12-21T00:00:00Z",
			swp_status: "ok",
			filehold_status: "ok",
			exceptions: [],
		},
	};
}

function buildDataset(mode: BreakDataset, moduleId: string): DatasetBundle {
	switch (mode) {
		case "worst":
			return buildWorst(moduleId);
		case "empty":
			return buildEmpty(moduleId);
		case "one":
			return buildOne(moduleId);
		case "huge":
			return buildHuge(moduleId);
		default:
			return buildDemo(moduleId);
	}
}

export function maybeStubApi<T>(
	path: string,
	init: RequestInit = {},
): Promise<T> | null {
	const mode = getBreakDataset();
	if (mode === "live") return null;

	const url = new URL(path, "http://local.dev");
	const pathname = url.pathname;
	const method = (init.method ?? "GET").toUpperCase();

	if (method === "POST" && pathname === "/api/staff/validate") {
		devSignedOut = false;
		const bundle = buildDataset(mode, DEFAULT_MODULE_ID);
		return Promise.resolve({
			...bundle.staff,
			completions: bundle.completions,
		} as T);
	}

	if (method === "GET" && pathname === "/api/modules") {
		const bundle = buildDataset(mode, DEFAULT_MODULE_ID);
		const areaFilter = url.searchParams.get("work_area")?.trim() ?? "";
		const modules = areaFilter
			? bundle.modules.filter(
					(mod) =>
						mod.work_areas.length === 0 ||
						mod.work_areas.some(
							(area) => area.toLowerCase() === areaFilter.toLowerCase(),
						),
				)
			: bundle.modules;
		return Promise.resolve({
			staff_id: bundle.staff.staff_id,
			work_area: bundle.staff.work_area,
			work_areas: bundle.work_areas,
			modules,
		} as T);
	}

	const startMatch = pathname.match(/^\/api\/modules\/([^/]+)\/start$/);
	if (method === "POST" && startMatch) {
		const moduleId = startMatch[1];
		const bundle = buildDataset(mode, moduleId);
		const nextUnlock = activeUnlocks.get(`${mode}:${moduleId}`);
		const play =
			nextUnlock !== undefined
				? { ...bundle.play, unlocked_segment: nextUnlock }
				: bundle.play;
		return Promise.resolve(play as T);
	}

	const answerMatch = pathname.match(/^\/api\/modules\/([^/]+)\/answer$/);
	if (method === "POST" && answerMatch) {
		const moduleId = answerMatch[1];
		const bundle = buildDataset(mode, moduleId);
		const currentUnlock =
			activeUnlocks.get(`${mode}:${moduleId}`) ?? bundle.play.unlocked_segment;
		const nextUnlock = Math.min(currentUnlock + 1, bundle.play.segments.length);
		activeUnlocks.set(`${mode}:${moduleId}`, nextUnlock);
		const response: AnswerResponse = {
			passed: true,
			attempt_number: 1,
			attempts_allowed: 2,
			action: "continue",
			restart_at_seconds: 0,
			segment_result: "tick",
			unlocked_segment: nextUnlock,
		};
		return Promise.resolve(response as T);
	}

	if (method === "POST" && pathname === "/api/progress") {
		let position = 0;
		if (typeof init.body === "string") {
			try {
				const parsed = JSON.parse(init.body) as { position_seconds?: number };
				position = parsed.position_seconds ?? 0;
			} catch {
				position = 0;
			}
		}
		return Promise.resolve({ position_seconds: position } as T);
	}

	const reviewMatch = pathname.match(/^\/api\/modules\/([^/]+)\/review$/);
	if (method === "GET" && reviewMatch) {
		const moduleId = reviewMatch[1];
		return Promise.resolve(buildDataset(mode, moduleId).review as T);
	}

	if (method === "POST" && pathname === "/api/completions") {
		return Promise.resolve(
			buildDataset(mode, DEFAULT_MODULE_ID).completionResult as T,
		);
	}

	return null;
}
