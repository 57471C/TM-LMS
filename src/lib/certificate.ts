import { PDFDocument, type PDFFont, rgb, StandardFonts } from "pdf-lib";
import type { Review } from "./player";

function pdfSafe(text: string): string {
	return text.replace(/[^\t\n\r\x20-\x7E]/g, "?");
}

function wrap(
	text: string,
	font: PDFFont,
	size: number,
	maxWidth: number,
): string[] {
	const words = pdfSafe(text).split(/\s+/).filter(Boolean);
	const lines: string[] = [];
	let line = "";
	for (const word of words) {
		const next = line ? `${line} ${word}` : word;
		if (font.widthOfTextAtSize(next, size) > maxWidth && line) {
			lines.push(line);
			line = word;
		} else {
			line = next;
		}
	}
	if (line) lines.push(line);
	return lines.length ? lines : [""];
}

export async function buildCertificate(
	review: Review,
	signatureDataUrl: string,
	completedAt: Date,
): Promise<Uint8Array> {
	const template = await fetch("/certificate-template.pdf");
	if (!template.ok) throw new Error("Certificate template is missing");
	const doc = await PDFDocument.load(await template.arrayBuffer());
	const font = await doc.embedFont(StandardFonts.Helvetica);
	const bold = await doc.embedFont(StandardFonts.HelveticaBold);
	const pngBytes = dataUrlBytes(signatureDataUrl);
	const signature = await doc.embedPng(pngBytes);
	const ink = rgb(0.1, 0.11, 0.08);
	const muted = rgb(0.33, 0.35, 0.3);

	let page = doc.getPages()[0];
	let y = page.getHeight() - 96;
	const margin = 48;
	const width = page.getWidth() - margin * 2;

	const draw = (
		text: string,
		size: number,
		used: PDFFont,
		color = ink,
		gap = 4,
	) => {
		const lines = wrap(text, used, size, width);
		for (const line of lines) {
			if (y < 64) {
				page = doc.addPage([595.28, 841.89]);
				y = page.getHeight() - 48;
			}
			page.drawText(line, { x: margin, y, size, font: used, color });
			y -= size + gap;
		}
	};

	draw(review.title, 16, bold, ink, 6);
	draw(`${review.doc_id}  ·  ${formatWhen(completedAt)}`, 10, font, muted, 10);
	draw(`${review.staff_name}  ·  StaffID ${review.staff_id}`, 12, bold);
	draw(
		review.work_area ? `Work area  ${review.work_area}` : "Work area  All",
		11,
		font,
		ink,
		12,
	);
	draw(
		"The worker confirmed this is their training record.",
		11,
		font,
		ink,
		14,
	);

	for (const segment of review.segments) {
		const mark = segment.result === "tick" ? "Passed" : "Not passed";
		draw(`${segment.title}  —  ${mark}`, 12, bold, ink, 6);
		for (const question of segment.questions) {
			draw(question.prompt, 11, bold, ink, 3);
			const chosen = question.choices[question.chosen_index] ?? "(no answer)";
			const correct = question.choices[question.correct_index] ?? "";
			const right = question.chosen_index === question.correct_index;
			draw(
				`Answer: ${chosen}${right ? "" : " (not the keyed answer)"}`,
				10,
				font,
			);
			if (!right) draw(`Keyed answer: ${correct}`, 10, font, muted, 8);
			else y -= 4;
		}
		y -= 6;
	}

	draw("Signature", 12, bold, ink, 8);
	if (y < 120) {
		page = doc.addPage([595.28, 841.89]);
		y = page.getHeight() - 48;
	}
	const sigWidth = 180;
	const sigHeight = (signature.height / signature.width) * sigWidth;
	page.drawImage(signature, {
		x: margin,
		y: y - sigHeight,
		width: sigWidth,
		height: sigHeight,
	});

	return doc.save();
}

function formatWhen(date: Date): string {
	return date.toLocaleString("en-AU", {
		dateStyle: "medium",
		timeStyle: "short",
	});
}

function dataUrlBytes(dataUrl: string): Uint8Array {
	const base64 = dataUrl.split(",")[1] ?? dataUrl;
	const binary = atob(base64);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
	return bytes;
}
