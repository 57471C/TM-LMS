// @ts-nocheck
import fs from "node:fs";
import path from "node:path";

/** Writes the browser build plus one fallback page so Axum can serve every route. */
export default function adapter() {
	return {
		name: "tm-lms-static",
		async adapt(builder) {
			const dest = path.resolve("build");
			fs.rmSync(dest, { recursive: true, force: true });
			fs.mkdirSync(dest, { recursive: true });
			builder.writeClient(dest);
			await builder.generateFallback(path.join(dest, "index.html"));
		},
	};
}
