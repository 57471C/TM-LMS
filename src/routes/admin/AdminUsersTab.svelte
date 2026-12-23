<script lang="ts">
	import { KeyRound, Plus, Save, Trash2 } from "lucide-svelte";
	import StatusBadge from "$lib/components/StatusBadge.svelte";
	import { api } from "$lib/http";
	import { toast } from "$lib/toast.svelte";

	type AdminUserRow = {
		id: string;
		username: string;
		active: boolean;
		created_at: string;
		updated_at: string;
	};

	type Props = {
		currentAdmin: { id: string; username: string } | null;
		adminUsers: AdminUserRow[];
		onerror: (message: string) => void;
		onrefresh: () => Promise<void>;
		oncurrentadminupdate: (admin: { id: string; username: string }) => void;
	};

	let {
		currentAdmin,
		adminUsers,
		onerror,
		onrefresh,
		oncurrentadminupdate,
	}: Props = $props();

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

	function formatShortWhen(iso: string) {
		return new Date(iso).toLocaleString("en-AU", {
			dateStyle: "short",
			timeStyle: "short",
		});
	}

	async function createAdminUser(event: Event) {
		event.preventDefault();
		if (!newAdminUsername.trim() || creatingAdmin) return;
		onerror("");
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
			await onrefresh();
			toast.push({
				title: "Operator added",
				subtitle: usedDefault
					? `${createdName} created with default password TripleM.`
					: `${createdName} created.`,
				tone: "compliant",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not add operator");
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
		onerror("");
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
				oncurrentadminupdate({ id: updated.id, username: updated.username });
			}
			cancelEditAdmin();
			await onrefresh();
			toast.push({
				title: "Operator updated",
				subtitle: updated.username,
				tone: "compliant",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not update operator");
		} finally {
			savingAdminId = null;
		}
	}

	async function resetAdminPassword(user: AdminUserRow) {
		if (resettingAdminId) return;
		if (!window.confirm(`Reset password for "${user.username}" back to default TripleM?`)) {
			return;
		}
		onerror("");
		resettingAdminId = user.id;
		try {
			const res = await api<{ ok: boolean; default_password: string }>(
				`/api/admin/users/${user.id}/reset-password`,
				{ method: "POST" },
			);
			await onrefresh();
			toast.push({
				title: "Password reset",
				subtitle: `${user.username} reset to ${res.default_password}.`,
				tone: "compliant",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not reset password");
		} finally {
			resettingAdminId = null;
		}
	}

	async function deleteAdminUser(user: AdminUserRow) {
		if (deletingAdminId) return;
		if (!window.confirm(`Delete operator "${user.username}"?`)) return;
		onerror("");
		deletingAdminId = user.id;
		try {
			await api(`/api/admin/users/${user.id}`, { method: "DELETE" });
			if (editingAdminId === user.id) cancelEditAdmin();
			await onrefresh();
			toast.push({
				title: "Operator deleted",
				subtitle: user.username,
				tone: "info",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not delete operator");
		} finally {
			deletingAdminId = null;
		}
	}

	async function changeOwnPassword(event: Event) {
		event.preventDefault();
		onerror("");
		if (!currentPassword || !nextPassword) {
			onerror("Enter your current password and a new password.");
			return;
		}
		if (nextPassword !== confirmNextPassword) {
			onerror("New passwords do not match.");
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
			await onrefresh();
			toast.push({
				title: "Password updated",
				subtitle: "Your admin password has been changed.",
				tone: "compliant",
			});
		} catch (err) {
			onerror(err instanceof Error ? err.message : "Could not change password");
		} finally {
			changingPassword = false;
		}
	}
</script>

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
