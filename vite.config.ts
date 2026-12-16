import { sveltekit } from "@sveltejs/kit/vite";
import lmsAdapter from "./scripts/static-adapter.js";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

declare const process: { env: Record<string, string | undefined> };

export default defineConfig({
	plugins: [
		tailwindcss(),
		sveltekit({
			preprocess: vitePreprocess(),
			adapter: lmsAdapter(),
			alias: {
				$lib: "src/lib",
			},
		}),
	],
	server: {
		host: "127.0.0.1",
		port: 5181,
		strictPort: true,
		proxy: {
			"/api": process.env.API_PROXY ?? "http://127.0.0.1:8081",
			"/videos": process.env.API_PROXY ?? "http://127.0.0.1:8081",
		},
	},
});
