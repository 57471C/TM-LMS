<script lang="ts">
	import { goto } from "$app/navigation";
	import { ArrowLeft, Loader2, LogIn } from "lucide-svelte";
	import BrandLockup from "$lib/components/BrandLockup.svelte";
	import { api } from "$lib/http";

	let username = $state("");
	let password = $state("");
	let error = $state("");
	let pending = $state(false);

	async function submit(event: Event) {
		event.preventDefault();
		pending = true;
		error = "";
		try {
			await api("/api/admin/login", {
				method: "POST",
				body: JSON.stringify({ username, password }),
			});
			await goto("/admin");
		} catch (err) {
			error = err instanceof Error ? err.message : "Login failed";
		} finally {
			pending = false;
		}
	}
</script>

<div class="flex min-h-screen flex-col items-center justify-center bg-canvas px-4 py-8">
	<section class="w-full max-w-md overflow-hidden rounded-xl border border-border bg-surface shadow-[0_1px_2px_rgba(15,23,42,0.05)]">
		<div class="border-b border-navy-dark bg-navy px-6 py-6 text-white">
			<BrandLockup variant="white" size="lg" label="WHS ADMIN CONSOLE" />
		</div>

		<div class="p-6">
			<h1 class="font-display text-[22px] font-bold tracking-[-0.02em] text-ink">
				Administrator Sign-In
			</h1>
			<p class="mt-1 text-[14px] text-ink-secondary">
				Manage training modules, checkpoints, storage settings, and sync exceptions.
			</p>

			<form class="mt-5 space-y-4" onsubmit={submit}>
				<div>
					<label for="user" class="mb-1 block text-[12px] font-semibold tracking-[0.02em] text-ink">
						Username
					</label>
					<input
						id="user"
						type="text"
						autocomplete="username"
						bind:value={username}
						aria-invalid={error ? "true" : undefined}
						class={`field-input h-[40px] text-[14px] ${error ? "field-input-error" : ""}`}
					/>
				</div>

				<div>
					<label for="pass" class="mb-1 block text-[12px] font-semibold tracking-[0.02em] text-ink">
						Password
					</label>
					<input
						id="pass"
						type="password"
						autocomplete="current-password"
						bind:value={password}
						aria-invalid={error ? "true" : undefined}
						class={`field-input h-[40px] text-[14px] ${error ? "field-input-error" : ""}`}
					/>
				</div>

				{#if error}
					<p role="alert" class="rounded-md border border-critical-border bg-critical-bg px-3 py-2 text-[12px] font-medium text-critical">
						{error}
					</p>
				{/if}

				<button
					type="submit"
					disabled={pending}
					class="btn btn-primary h-[40px] w-full px-4 text-[13px]"
				>
					{#if pending}
						<Loader2 class="h-4 w-4 animate-spin" strokeWidth={2} aria-hidden="true" />
						<span>Signing In…</span>
					{:else}
						<LogIn class="h-4 w-4" strokeWidth={2} aria-hidden="true" />
						<span>Sign In to Admin Console</span>
					{/if}
				</button>
			</form>

			<div class="mt-5 border-t border-border-subtle pt-4 text-center">
				<a
					href="/"
					class="inline-flex items-center gap-1.5 text-[13px] font-semibold text-navy-light hover:underline"
				>
					<ArrowLeft class="h-3.5 w-3.5" strokeWidth={2} aria-hidden="true" />
					<span>Return to Staff Training Portal</span>
				</a>
			</div>
		</div>
	</section>
</div>
