import { getDevStaff, markDevSignedOut } from "$lib/dev/breakFixtures";

export type StaffSession = {
	staff_id: string;
	name: string;
	work_area: string;
};

const KEY = "tm-lms-staff";

export function loadStaff(): StaffSession | null {
	if (import.meta.env.DEV) {
		const devStaff = getDevStaff();
		if (devStaff !== undefined) return devStaff;
	}
	const raw = sessionStorage.getItem(KEY);
	if (!raw) return null;
	try {
		const parsed = JSON.parse(raw) as StaffSession;
		if (!parsed.staff_id || !parsed.name) return null;
		return parsed;
	} catch {
		return null;
	}
}

export function saveStaff(staff: StaffSession) {
	sessionStorage.setItem(KEY, JSON.stringify(staff));
	if (typeof window !== "undefined") {
		window.dispatchEvent(new Event("tm-lms-staff-change"));
	}
}

export function clearStaff() {
	if (import.meta.env.DEV) {
		markDevSignedOut();
	}
	sessionStorage.removeItem(KEY);
	if (typeof window !== "undefined") {
		window.dispatchEvent(new Event("tm-lms-staff-change"));
	}
}
