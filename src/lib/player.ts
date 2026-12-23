export type PlayQuestion = {
	id: string;
	position: number;
	prompt: string;
	choices: string[];
	select_count: number;
};

export type PlaySegment = {
	id: string;
	position: number;
	title: string;
	start_seconds: number;
	gate_seconds: number;
	questions: PlayQuestion[];
};

export type PlayState = {
	module_id: string;
	doc_id: string;
	title: string;
	video_url: string;
	can_seek: boolean;
	cycle: number;
	unlocked_segment: number;
	position_seconds: number;
	segment_results: Record<string, string>;
	segments: PlaySegment[];
	has_completion: boolean;
	cycle_completed?: boolean;
};

export type AnswerResponse = {
	passed: boolean;
	attempt_number: number;
	attempts_allowed: number;
	action: "restart" | "continue";
	restart_at_seconds: number;
	segment_result: "tick" | "cross" | null;
	unlocked_segment: number;
};

export type ReviewQuestion = {
	prompt: string;
	choices: string[];
	chosen_indices: number[];
	correct_indices: number[];
};

export function normalizeIndices(indices: number[]): number[] {
	return Array.from(
		new Set(indices.filter((idx) => Number.isInteger(idx) && idx >= 0)),
	).sort((a, b) => a - b);
}

export function isQuestionCorrect(
	question: Pick<ReviewQuestion, "chosen_indices" | "correct_indices">,
): boolean {
	const chosen = normalizeIndices(question.chosen_indices);
	const correct = normalizeIndices(question.correct_indices);
	if (chosen.length === 0 || chosen.length !== correct.length) return false;
	return chosen.every((value, idx) => value === correct[idx]);
}

export function formatChoices(
	choices: string[],
	indices: number[],
	emptyLabel = "(no answer)",
): string {
	const labels = normalizeIndices(indices)
		.map((idx) => choices[idx])
		.filter(
			(text): text is string => typeof text === "string" && text.length > 0,
		);
	return labels.length > 0 ? labels.join("; ") : emptyLabel;
}

export type ReviewSegment = {
	title: string;
	result: "tick" | "cross" | string;
	questions: ReviewQuestion[];
};

export type Review = {
	module_id: string;
	doc_id: string;
	title: string;
	staff_id: string;
	staff_name: string;
	work_area: string;
	segments: ReviewSegment[];
};

export type CompletionResult = {
	completion_id: string;
	completed_at: string;
	swp_status: string;
	filehold_status: string;
	exceptions: { id: string; kind: string; message: string }[];
};

const COUNT_FMT = new Intl.NumberFormat("en-AU");

export function formatCount(value: number): string {
	if (!Number.isFinite(value)) return "0";
	return COUNT_FMT.format(value);
}

export function formatTime(seconds: number): string {
	if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
	const whole = Math.floor(seconds);
	const hours = Math.floor(whole / 3600);
	const minutes = Math.floor((whole % 3600) / 60);
	const remain = whole % 60;
	if (hours > 0) {
		return `${hours}:${minutes.toString().padStart(2, "0")}:${remain.toString().padStart(2, "0")}`;
	}
	return `${minutes}:${remain.toString().padStart(2, "0")}`;
}

const LEARNER_TITLE_PREFIX = /^\s*vt\s*[-–—]\s*/i;

export function learnerModuleTitle(title: string): string {
	const stripped = title.replace(LEARNER_TITLE_PREFIX, "").trim();
	return stripped || title;
}

export function bytesToBase64(bytes: Uint8Array): string {
	let binary = "";
	const chunk = 0x8000;
	for (let i = 0; i < bytes.length; i += chunk) {
		binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
	}
	return btoa(binary);
}
