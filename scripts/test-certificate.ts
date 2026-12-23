import assert from "node:assert/strict";
import fs from "node:fs";
import { registerHooks } from "node:module";
import path from "node:path";
import test from "node:test";
import zlib from "node:zlib";
import { PDFDocument } from "pdf-lib";

registerHooks({
	resolve(specifier, context, nextResolve) {
		if (
			(specifier.startsWith("./") || specifier.startsWith("../")) &&
			!path.extname(specifier) &&
			context.parentURL
		) {
			const candidate = new URL(`${specifier}.ts`, context.parentURL);
			if (fs.existsSync(candidate)) {
				return { url: candidate.href, shortCircuit: true };
			}
		}
		return nextResolve(specifier, context);
	},
});

const { buildCertificate } = await import("../src/lib/certificate.ts");

const templateBytes = fs.readFileSync(
	path.resolve("static/certificate-template.pdf"),
);
const SIGNATURE_PNG =
	"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

function isPdfHeader(bytes: Uint8Array): boolean {
	return Buffer.from(bytes.subarray(0, 4)).toString("ascii") === "%PDF";
}

function extractRenderedText(bytes: Uint8Array): string {
	const raw = Buffer.from(bytes);
	const out: string[] = [];
	const streamMarker = Buffer.from("stream\n");
	const endMarker = Buffer.from("endstream");
	let offset = 0;

	while (offset < raw.length) {
		const startIdx = raw.indexOf(streamMarker, offset);
		if (startIdx === -1) break;
		const dataStart = startIdx + streamMarker.length;
		const endIdx = raw.indexOf(endMarker, dataStart);
		if (endIdx === -1) break;
		const chunk = raw.subarray(dataStart, endIdx).subarray(0);
		offset = endIdx + endMarker.length;

		let text: string;
		try {
			text = zlib.inflateSync(chunk).toString("latin1");
		} catch {
			continue;
		}
		for (const match of text.matchAll(/<([0-9A-Fa-f]+)>/g)) {
			out.push(Buffer.from(match[1], "hex").toString("latin1"));
		}
		for (const match of text.matchAll(/\(([^()]*)\)/g)) {
			out.push(match[1]);
		}
	}
	return out.join(" ");
}

test("watch-only module produces a 1-page valid PDF", async () => {
	const bytes = await buildCertificate(
		{
			module_id: "mod-watch",
			doc_id: "SWP-001",
			title: "VT - Workshop Orientation",
			staff_id: "1001",
			staff_name: "Alex Smith",
			work_area: "Workshop",
			segments: [],
		},
		SIGNATURE_PNG,
		new Date("2026-12-22T01:00:00Z"),
		templateBytes,
	);

	assert.ok(isPdfHeader(bytes), "expected %PDF header");
	const doc = await PDFDocument.load(bytes);
	assert.equal(doc.getPageCount(), 1);
});

test("multi-segment quiz module produces >= 2 pages with mixed pass/fail and non-ASCII text", async () => {
	const longPrompt =
		"Verify lockout and tagout procedures before servicing high-voltage equipment across the entire manufacturing line including isolation switches, stored energy release, and supervisor sign-off.";
	const bytes = await buildCertificate(
		{
			module_id: "mod-quiz",
			doc_id: "SWP-042",
			title: "VT - Lockout Tagout & Electrical Safety ⚠️",
			staff_id: "2042",
			staff_name: "Nguyễn Đặng Bảo Trâm",
			work_area: "Electrical / Maintenance",
			segments: [
				{
					title: "Isolation & Zero Energy Verification",
					result: "tick",
					questions: [
						{
							prompt: longPrompt,
							choices: [
								"Isolate power and apply personal lock 🔒",
								"Verify zero energy with calibrated tester",
								"Skip testing if breaker looks off",
							],
							chosen_indices: [0, 1],
							correct_indices: [0, 1],
						},
					],
				},
				{
					title: "Re-energisation & Area Clearance",
					result: "cross",
					questions: [
						{
							prompt: "Who may remove a personal danger lock?",
							choices: [
								"Only the person who fitted it",
								"Any shift colleague",
								"The area visitor",
							],
							chosen_indices: [1],
							correct_indices: [0],
						},
					],
				},
			],
		},
		SIGNATURE_PNG,
		new Date("2026-12-22T04:15:00Z"),
		templateBytes,
	);

	assert.ok(isPdfHeader(bytes), "expected %PDF header");
	const doc = await PDFDocument.load(bytes);
	assert.ok(
		doc.getPageCount() >= 2,
		`expected >= 2 pages, got ${doc.getPageCount()}`,
	);
});

test("UTC boundary date formats in Australia/Brisbane timezone", async () => {
	const utcBoundary = new Date("2026-12-22T22:30:00Z");
	const expected = utcBoundary.toLocaleString("en-AU", {
		timeZone: "Australia/Brisbane",
		dateStyle: "medium",
		timeStyle: "short",
	});

	const bytes = await buildCertificate(
		{
			module_id: "mod-tz",
			doc_id: "SWP-099",
			title: "Time Zone Boundary Check",
			staff_id: "3003",
			staff_name: "Jordan Lee",
			work_area: "Logistics",
			segments: [],
		},
		SIGNATURE_PNG,
		utcBoundary,
		templateBytes,
	);

	assert.ok(isPdfHeader(bytes), "expected %PDF header");
	const doc = await PDFDocument.load(bytes);
	assert.equal(doc.getPageCount(), 1);

	const rendered = extractRenderedText(bytes);
	assert.ok(
		rendered.includes(expected),
		`expected rendered PDF text to include Brisbane date "${expected}"`,
	);
});
