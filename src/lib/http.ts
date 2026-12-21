import { maybeStubApi } from "$lib/dev/breakFixtures";

export async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
	if (import.meta.env.DEV) {
		const stubbed = maybeStubApi<T>(path, init);
		if (stubbed !== null) return stubbed;
	}
	const headers = new Headers(init.headers);
	if (init.body && !headers.has("content-type")) {
		headers.set("content-type", "application/json");
	}
	const res = await fetch(path, { ...init, headers, credentials: "include" });
	const text = await res.text();
	let data: { error?: string } | null = null;
	if (text) {
		try {
			data = JSON.parse(text) as { error?: string };
		} catch {
			data = null;
		}
	}
	if (!res.ok) {
		throw new Error(data?.error || res.statusText || "Request failed");
	}
	return data as T;
}
