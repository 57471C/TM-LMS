export type ToastTone = "compliant" | "info" | "warning" | "critical";

export type ToastItem = {
	id: number;
	title: string;
	subtitle?: string;
	tone: ToastTone;
	closing?: boolean;
};

class ToastStore {
	items = $state<ToastItem[]>([]);
	private nextId = 1;
	private timers = new Map<number, ReturnType<typeof setTimeout>>();
	private exitTimers = new Map<number, ReturnType<typeof setTimeout>>();

	push(input: { title: string; subtitle?: string; tone?: ToastTone }) {
		const id = this.nextId++;
		const item: ToastItem = {
			id,
			title: input.title,
			subtitle: input.subtitle,
			tone: input.tone ?? "compliant",
		};
		this.items = [...this.items, item];
		this.schedule(id);
	}

	dismiss(id: number) {
		const timer = this.timers.get(id);
		if (timer) {
			clearTimeout(timer);
			this.timers.delete(id);
		}
		const target = this.items.find((item) => item.id === id);
		if (!target || target.closing) return;
		this.items = this.items.map((item) =>
			item.id === id ? { ...item, closing: true } : item,
		);
		const exitMs =
			typeof window !== "undefined" &&
			window.matchMedia("(prefers-reduced-motion: reduce)").matches
				? 160
				: 200;
		const exitTimer = setTimeout(() => {
			this.exitTimers.delete(id);
			this.items = this.items.filter((item) => item.id !== id);
		}, exitMs);
		this.exitTimers.set(id, exitTimer);
	}

	pause(id: number) {
		const timer = this.timers.get(id);
		if (timer) {
			clearTimeout(timer);
			this.timers.delete(id);
		}
	}

	resume(id: number) {
		if (
			!this.timers.has(id) &&
			this.items.some((item) => item.id === id && !item.closing)
		) {
			this.schedule(id, 2200);
		}
	}

	private schedule(id: number, delay = 3600) {
		if (typeof document !== "undefined" && document.hidden) return;
		const timer = setTimeout(() => this.dismiss(id), delay);
		this.timers.set(id, timer);
	}
}

export const toast = new ToastStore();
