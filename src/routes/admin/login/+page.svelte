<script lang="ts">
	import { goto } from "$app/navigation";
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

<section class="mx-auto max-w-md rounded-md bg-paper p-6 text-ink">
	<p class="text-sm uppercase tracking-wide text-pine">Admin</p>
	<h1 class="mt-1 text-3xl font-semibold">Sign in</h1>
	<form class="mt-6 grid gap-3" onsubmit={submit}>
		<label class="grid gap-1" for="user">
			Username
			<input id="user" class="border border-line px-3 py-2" bind:value={username} autocomplete="username" />
		</label>
		<label class="grid gap-1" for="pass">
			Password
			<input id="pass" class="border border-line px-3 py-2" type="password" bind:value={password} autocomplete="current-password" />
		</label>
		{#if error}
			<p class="text-brick">{error}</p>
		{/if}
		<button type="submit" class="w-fit bg-amber px-4 py-3 font-semibold" disabled={pending}>
			{pending ? "Checking…" : "Sign in"}
		</button>
	</form>
</section>
