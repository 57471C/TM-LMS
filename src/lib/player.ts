export type PlayQuestion = {
	id: string;
	position: number;
	prompt: string;
	choices: string[];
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
	chosen_index: number;
	correct_index: number;
};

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

export function formatTime(seconds: number): string {
	if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
	const whole = Math.floor(seconds);
	const minutes = Math.floor(whole / 60);
	const remain = whole % 60;
	return `${minutes}:${remain.toString().padStart(2, "0")}`;
}

export function bytesToBase64(bytes: Uint8Array): string {
	let binary = "";
	const chunk = 0x8000;
	for (let i = 0; i < bytes.length; i += chunk) {
		binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
	}
	return btoa(binary);
}
