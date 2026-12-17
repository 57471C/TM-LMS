import {
	PDFDocument,
	type PDFFont,
	type PDFPage,
	rgb,
	StandardFonts,
} from "pdf-lib";
import type { Review } from "./player";

export const ACKNOWLEDGMENT_TEXT =
	"I acknowledge that I have completed the designated training module and associated materials in their entirety. I have read, understood, and agree to adhere to the safety standards, operational guidelines, and required procedures outlined within this training. I understand my responsibilities regarding these practices and commit to helping maintain a safe and secure work environment.";

const PAGE_W = 595.44;
const PAGE_H = 842.04;
const MARGIN_X = 46;
const CONTENT_W = PAGE_W - MARGIN_X * 2;
const FLOOR_Y = 58;

const C = {
	navy: rgb(4 / 255, 36 / 255, 100 / 255),
	frameNavy: rgb(0, 0.2, 0.4),
	ink: rgb(15 / 255, 23 / 255, 42 / 255),
	secondary: rgb(71 / 255, 85 / 255, 105 / 255),
	muted: rgb(100 / 255, 116 / 255, 139 / 255),
	surface: rgb(1, 1, 1),
	canvas: rgb(248 / 255, 250 / 255, 252 / 255),
	recessed: rgb(241 / 255, 245 / 255, 249 / 255),
	border: rgb(203 / 255, 213 / 255, 225 / 255),
	borderSubtle: rgb(226 / 255, 232 / 255, 240 / 255),
	compliant: rgb(30 / 255, 123 / 255, 52 / 255),
	compliantBg: rgb(226 / 255, 239 / 255, 218 / 255),
	compliantBorder: rgb(184 / 255, 218 / 255, 176 / 255),
	critical: rgb(185 / 255, 28 / 255, 28 / 255),
	criticalBg: rgb(254 / 255, 226 / 255, 226 / 255),
	criticalBorder: rgb(254 / 255, 202 / 255, 202 / 255),
	warning: rgb(146 / 255, 64 / 255, 14 / 255),
	warningBg: rgb(255 / 255, 251 / 255, 235 / 255),
	warningBorder: rgb(253 / 255, 230 / 255, 138 / 255),
};

function pdfSafe(text: string): string {
	return text
		.replace(/[\u2018\u2019]/g, "'")
		.replace(/[\u201C\u201D]/g, '"')
		.replace(/[\u2013\u2014]/g, "-")
		.replace(/\u2026/g, "...")
		.replace(/\u00B7/g, "|")
		.replace(/[^\t\n\r\x20-\x7E]/g, "?");
}

const ILLEGAL_FILENAME = /[\\/:*?"<>|]/g;

/** `{staffId}-{module title}-{YYYYMMDD}.pdf` in local time. */
export function certificateFilename(
	staffId: string,
	moduleTitle: string,
	completedAt: Date,
	fallbackDocId?: string,
): string {
	const safeTitle = sanitizeModuleTitle(moduleTitle, fallbackDocId);
	const year = completedAt.getFullYear().toString().padStart(4, "0");
	const month = (completedAt.getMonth() + 1).toString().padStart(2, "0");
	const day = completedAt.getDate().toString().padStart(2, "0");
	return `${staffId}-${safeTitle}-${year}${month}${day}.pdf`;
}

function sanitizeModuleTitle(
	moduleTitle: string,
	fallbackDocId?: string,
): string {
	const replaced = moduleTitle
		.replace(/\p{Cc}/gu, "")
		.replace(ILLEGAL_FILENAME, "-");
	const collapsed = replaced.replace(/\s+/gu, " ");
	let safe = collapsed.trim();
	let previous = "";
	while (safe !== previous) {
		previous = safe;
		safe = safe.replace(/\.+$/u, "").trim();
	}
	if (safe.length > 0) return safe;
	const fallback = fallbackDocId?.trim() ?? "";
	return fallback.length > 0 ? fallback : "module";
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

function truncateToWidth(
	text: string,
	font: PDFFont,
	size: number,
	maxWidth: number,
): string {
	const safe = pdfSafe(text);
	if (font.widthOfTextAtSize(safe, size) <= maxWidth) return safe;
	let out = safe;
	while (
		out.length > 3 &&
		font.widthOfTextAtSize(`${out}...`, size) > maxWidth
	) {
		out = out.slice(0, -1);
	}
	return `${out}...`;
}

function drawPill(
	page: PDFPage,
	rightX: number,
	topY: number,
	label: string,
	font: PDFFont,
	tone: "compliant" | "critical" | "warning",
) {
	const size = 8;
	const textW = font.widthOfTextAtSize(label, size);
	const padX = 7;
	const w = textW + padX * 2;
	const h = 14;
	const x = rightX - w;
	const y = topY - h;

	const bg =
		tone === "compliant"
			? C.compliantBg
			: tone === "warning"
				? C.warningBg
				: C.criticalBg;
	const border =
		tone === "compliant"
			? C.compliantBorder
			: tone === "warning"
				? C.warningBorder
				: C.criticalBorder;
	const fg =
		tone === "compliant"
			? C.compliant
			: tone === "warning"
				? C.warning
				: C.critical;

	page.drawRectangle({
		x,
		y,
		width: w,
		height: h,
		color: bg,
		borderColor: border,
		borderWidth: 0.75,
	});
	page.drawText(label, {
		x: x + padX,
		y: y + 4,
		size,
		font,
		color: fg,
	});
}

function drawFrame(page: PDFPage) {
	page.drawRectangle({
		x: 28.35,
		y: 28.5,
		width: 538.58,
		height: 785.2,
		borderColor: C.frameNavy,
		borderWidth: 5,
	});
}

export async function buildCertificate(
	review: Review,
	signatureDataUrl: string,
	completedAt: Date,
	templateBytes?: ArrayBuffer | Uint8Array,
): Promise<Uint8Array> {
	let rawTemplate = templateBytes;
	if (!rawTemplate) {
		const template = await fetch("/certificate-template.pdf");
		if (!template.ok) throw new Error("Certificate template is missing");
		rawTemplate = await template.arrayBuffer();
	}

	const doc = await PDFDocument.load(rawTemplate);
	const font = await doc.embedFont(StandardFonts.Helvetica);
	const bold = await doc.embedFont(StandardFonts.HelveticaBold);
	const signature = await doc.embedPng(dataUrlBytes(signatureDataUrl));
	const whenStr = formatWhen(completedAt);

	const totalCheckpoints = review.segments.length;
	const passedCheckpoints = review.segments.filter(
		(s) => s.result === "tick",
	).length;
	const allQuestions = review.segments.flatMap((s) => s.questions);
	const totalQuestions = allQuestions.length;
	const correctQuestions = allQuestions.filter(
		(q) => q.chosen_index === q.correct_index,
	).length;
	const scorePct =
		totalQuestions > 0
			? Math.round((correctQuestions / totalQuestions) * 100)
			: 100;

	// ============================================================
	// PAGE 1 — TRAINING COMPLETION CERTIFICATE (OPTION A COVER)
	// ============================================================
	const page1 = doc.getPages()[0];

	// Right-aligned header next to template top-left logo
	const headerTitle = "TRAINING COMPLETION CERTIFICATE";
	const headerTitleW = bold.widthOfTextAtSize(headerTitle, 10.5);
	page1.drawText(headerTitle, {
		x: MARGIN_X + CONTENT_W - headerTitleW,
		y: 788,
		size: 10.5,
		font: bold,
		color: C.navy,
	});
	const headerMeta = pdfSafe(`${review.doc_id}  |  ${whenStr}`);
	const headerMetaW = font.widthOfTextAtSize(headerMeta, 9.5);
	page1.drawText(headerMeta, {
		x: MARGIN_X + CONTENT_W - headerMetaW,
		y: 773,
		size: 9.5,
		font,
		color: C.secondary,
	});

	// Primary divider rule below logo
	page1.drawLine({
		start: { x: MARGIN_X, y: 744 },
		end: { x: MARGIN_X + CONTENT_W, y: 744 },
		thickness: 1.5,
		color: C.navy,
	});

	// Metadata & Result Summary Box
	const titleLines = wrap(review.title, bold, 12, CONTENT_W / 2 - 20);
	const metaBoxH = Math.max(82, 54 + titleLines.length * 14);
	const metaTop = 732;
	const metaBottom = metaTop - metaBoxH;

	page1.drawRectangle({
		x: MARGIN_X,
		y: metaBottom,
		width: CONTENT_W,
		height: metaBoxH,
		color: C.recessed,
		borderColor: C.border,
		borderWidth: 1,
	});

	const leftColX = MARGIN_X + 12;
	const rightColX = MARGIN_X + CONTENT_W / 2 + 10;

	page1.drawText("TRAINING MODULE", {
		x: leftColX,
		y: metaTop - 15,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	let titleY = metaTop - 29;
	for (const line of titleLines) {
		page1.drawText(line, {
			x: leftColX,
			y: titleY,
			size: 12,
			font: bold,
			color: C.ink,
		});
		titleY -= 14;
	}

	page1.drawText("WORKER", {
		x: leftColX,
		y: metaBottom + 24,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	page1.drawText(pdfSafe(`${review.staff_name} (StaffID ${review.staff_id})`), {
		x: leftColX,
		y: metaBottom + 11,
		size: 10,
		font: bold,
		color: C.ink,
	});

	page1.drawText("RESULT SUMMARY", {
		x: rightColX,
		y: metaTop - 15,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	page1.drawText(
		pdfSafe(
			`${passedCheckpoints}/${totalCheckpoints} Checkpoints  |  ${correctQuestions}/${totalQuestions} Correct`,
		),
		{
			x: rightColX,
			y: metaTop - 29,
			size: 10,
			font: bold,
			color: C.ink,
		},
	);
	drawPill(
		page1,
		MARGIN_X + CONTENT_W - 10,
		metaTop - 12,
		`${scorePct}%`,
		bold,
		passedCheckpoints === totalCheckpoints &&
			correctQuestions === totalQuestions
			? "compliant"
			: "warning",
	);

	page1.drawText("WORK AREA & COMPLETED", {
		x: rightColX,
		y: metaBottom + 24,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	page1.drawText(pdfSafe(`${review.work_area || "All areas"}  |  ${whenStr}`), {
		x: rightColX,
		y: metaBottom + 11,
		size: 9.5,
		font,
		color: C.ink,
	});

	// Precompute bottom Acknowledgment + Signature heights so Summary Table fits cleanly above them
	const ackLines = wrap(ACKNOWLEDGMENT_TEXT, font, 9, CONTENT_W - 26);
	const ackBoxH = 22 + ackLines.length * 12;
	const sigBoxH = 66;
	const bottomReserve = FLOOR_Y + sigBoxH + 10 + ackBoxH + 14;

	// Checkpoint Verification Summary Table
	let cursorY = metaBottom - 18;
	page1.drawText(`QUIZ CHECKPOINT VERIFICATION SUMMARY (${totalCheckpoints})`, {
		x: MARGIN_X,
		y: cursorY,
		size: 9,
		font: bold,
		color: C.navy,
	});
	cursorY -= 8;

	const availableTableH = cursorY - bottomReserve - 16;
	const headerH = 20;
	const idealRowH = 21;
	const rowH =
		totalCheckpoints > 0
			? Math.min(
					idealRowH,
					Math.max(
						15,
						Math.floor((availableTableH - headerH) / totalCheckpoints),
					),
				)
			: idealRowH;

	// Table Header
	const tblHeaderY = cursorY - headerH;
	page1.drawRectangle({
		x: MARGIN_X,
		y: tblHeaderY,
		width: CONTENT_W,
		height: headerH,
		color: C.recessed,
		borderColor: C.border,
		borderWidth: 0.75,
	});
	page1.drawText("CHECKPOINT", {
		x: MARGIN_X + 10,
		y: tblHeaderY + 6,
		size: 8,
		font: bold,
		color: C.secondary,
	});
	page1.drawText("SCORE", {
		x: MARGIN_X + 356,
		y: tblHeaderY + 6,
		size: 8,
		font: bold,
		color: C.secondary,
	});
	page1.drawText("RESULT", {
		x: MARGIN_X + CONTENT_W - 48,
		y: tblHeaderY + 6,
		size: 8,
		font: bold,
		color: C.secondary,
	});

	let rowTop = tblHeaderY;
	review.segments.forEach((segment, idx) => {
		const rBottom = rowTop - rowH;
		page1.drawRectangle({
			x: MARGIN_X,
			y: rBottom,
			width: CONTENT_W,
			height: rowH,
			color: idx % 2 === 1 ? C.canvas : C.surface,
			borderColor: C.borderSubtle,
			borderWidth: 0.5,
		});
		const textSize = rowH < 18 ? 8.5 : 9.5;
		const textY = rBottom + (rowH - textSize) / 2 + 1;
		page1.drawText(truncateToWidth(segment.title, font, textSize, 325), {
			x: MARGIN_X + 10,
			y: textY,
			size: textSize,
			font,
			color: C.ink,
		});
		const segTotal = segment.questions.length;
		const segCorrect = segment.questions.filter(
			(q) => q.chosen_index === q.correct_index,
		).length;
		page1.drawText(`${segCorrect} / ${segTotal}`, {
			x: MARGIN_X + 360,
			y: textY,
			size: textSize,
			font,
			color: C.secondary,
		});
		const isPassed = segment.result === "tick";
		drawPill(
			page1,
			MARGIN_X + CONTENT_W - 8,
			rowTop - (rowH - 14) / 2,
			isPassed ? "Passed" : "Not Passed",
			bold,
			isPassed ? "compliant" : "critical",
		);
		rowTop = rBottom;
	});

	// Outer table border
	const tableTotalH = tblHeaderY + headerH - rowTop;
	page1.drawRectangle({
		x: MARGIN_X,
		y: rowTop,
		width: CONTENT_W,
		height: tableTotalH,
		borderColor: C.border,
		borderWidth: 0.75,
	});

	page1.drawText(
		"Full question-and-answer transcript attached on following page(s).",
		{
			x: MARGIN_X,
			y: rowTop - 12,
			size: 8.5,
			font,
			color: C.muted,
		},
	);

	// Worker Acknowledgment Box (anchored cleanly above signature)
	const sigBottom = FLOOR_Y;
	const ackBottom = sigBottom + sigBoxH + 10;
	page1.drawRectangle({
		x: MARGIN_X,
		y: ackBottom,
		width: CONTENT_W,
		height: ackBoxH,
		color: C.canvas,
		borderColor: C.border,
		borderWidth: 0.75,
	});
	page1.drawRectangle({
		x: MARGIN_X,
		y: ackBottom,
		width: 3,
		height: ackBoxH,
		color: C.navy,
	});
	page1.drawText("WORKER ACKNOWLEDGMENT", {
		x: MARGIN_X + 12,
		y: ackBottom + ackBoxH - 13,
		size: 8,
		font: bold,
		color: C.navy,
	});
	let ackY = ackBottom + ackBoxH - 26;
	for (const line of ackLines) {
		page1.drawText(line, {
			x: MARGIN_X + 12,
			y: ackY,
			size: 9,
			font,
			color: C.ink,
		});
		ackY -= 12;
	}

	// Worker Signature Box
	page1.drawRectangle({
		x: MARGIN_X,
		y: sigBottom,
		width: CONTENT_W,
		height: sigBoxH,
		color: C.surface,
		borderColor: C.border,
		borderWidth: 0.75,
	});
	page1.drawText("WORKER SIGNATURE", {
		x: MARGIN_X + 12,
		y: sigBottom + sigBoxH - 13,
		size: 8,
		font: bold,
		color: C.muted,
	});

	const maxSigW = 165;
	const maxSigH = 42;
	const scale = Math.min(maxSigW / signature.width, maxSigH / signature.height);
	const sigW = signature.width * scale;
	const sigH = signature.height * scale;
	page1.drawImage(signature, {
		x: MARGIN_X + 12,
		y: sigBottom + 7,
		width: sigW,
		height: sigH,
	});

	const signedLabel = pdfSafe(`Signed: ${review.staff_name}`);
	const signedW = bold.widthOfTextAtSize(signedLabel, 9.5);
	page1.drawText(signedLabel, {
		x: MARGIN_X + CONTENT_W - 12 - signedW,
		y: sigBottom + 32,
		size: 9.5,
		font: bold,
		color: C.ink,
	});
	const signedSub = pdfSafe(`StaffID ${review.staff_id}  |  ${whenStr}`);
	const signedSubW = font.widthOfTextAtSize(signedSub, 8.5);
	page1.drawText(signedSub, {
		x: MARGIN_X + CONTENT_W - 12 - signedSubW,
		y: sigBottom + 18,
		size: 8.5,
		font,
		color: C.secondary,
	});

	// ============================================================
	// PAGE 2+ — ASSESSMENT Q&A EVIDENCE ANNEX
	// ============================================================
	function startAnnexPage(): { page: PDFPage; y: number } {
		const p = doc.addPage([PAGE_W, PAGE_H]);
		drawFrame(p);
		const titleTxt = truncateToWidth(
			`ASSESSMENT Q&A EVIDENCE ANNEX  |  ${review.title}`,
			bold,
			9.5,
			345,
		);
		p.drawText(titleTxt, {
			x: MARGIN_X,
			y: 784,
			size: 9.5,
			font: bold,
			color: C.navy,
		});
		const rightTxt = pdfSafe(
			`${review.staff_name} (${review.staff_id})  |  ${review.doc_id}`,
		);
		const rightW = font.widthOfTextAtSize(rightTxt, 8.5);
		p.drawText(rightTxt, {
			x: MARGIN_X + CONTENT_W - rightW,
			y: 784,
			size: 8.5,
			font,
			color: C.secondary,
		});
		p.drawLine({
			start: { x: MARGIN_X, y: 774 },
			end: { x: MARGIN_X + CONTENT_W, y: 774 },
			thickness: 1,
			color: C.navy,
		});
		return { page: p, y: 758 };
	}

	let annex = startAnnexPage();
	let qCounter = 0;

	for (const segment of review.segments) {
		const isPassed = segment.result === "tick";
		const segHeaderH = 22;

		// Measure first question so segment header never strands alone at bottom
		const firstQ = segment.questions[0];
		const firstQH = firstQ
			? measureQuestion(qCounter + 1, firstQ, font, bold)
			: 0;
		if (annex.y - (segHeaderH + firstQH + 8) < FLOOR_Y) {
			annex = startAnnexPage();
		}

		// Segment header bar
		const hdrBottom = annex.y - segHeaderH;
		annex.page.drawRectangle({
			x: MARGIN_X,
			y: hdrBottom,
			width: CONTENT_W,
			height: segHeaderH,
			color: isPassed ? C.recessed : C.criticalBg,
			borderColor: isPassed ? C.border : C.criticalBorder,
			borderWidth: 0.75,
		});
		annex.page.drawText(
			truncateToWidth(segment.title, bold, 9.5, CONTENT_W - 85),
			{
				x: MARGIN_X + 10,
				y: hdrBottom + 7,
				size: 9.5,
				font: bold,
				color: C.navy,
			},
		);
		drawPill(
			annex.page,
			MARGIN_X + CONTENT_W - 8,
			annex.y - 4,
			isPassed ? "Passed" : "Not Passed",
			bold,
			isPassed ? "compliant" : "critical",
		);
		annex.y = hdrBottom - 8;

		for (const question of segment.questions) {
			qCounter += 1;
			const blockH = measureQuestion(qCounter, question, font, bold);
			if (annex.y - blockH < FLOOR_Y) {
				annex = startAnnexPage();
				const contTxt = pdfSafe(`${segment.title} (continued)`);
				annex.page.drawText(contTxt, {
					x: MARGIN_X,
					y: annex.y - 10,
					size: 8.5,
					font: bold,
					color: C.muted,
				});
				annex.y -= 20;
			}

			const promptLines = wrap(
				`${qCounter}. ${question.prompt}`,
				bold,
				9.5,
				CONTENT_W - 16,
			);
			const chosen = question.choices[question.chosen_index] ?? "(no answer)";
			const correct = question.choices[question.correct_index] ?? "";
			const right = question.chosen_index === question.correct_index;
			const answerLines = wrap(
				`Answer: ${chosen}${right ? "" : " (not the keyed answer)"}`,
				font,
				9,
				CONTENT_W - 16,
			);
			const keyedLines = right
				? []
				: wrap(`Keyed answer: ${correct}`, bold, 9, CONTENT_W - 16);

			for (const line of promptLines) {
				annex.page.drawText(line, {
					x: MARGIN_X + 8,
					y: annex.y - 9,
					size: 9.5,
					font: bold,
					color: C.ink,
				});
				annex.y -= 12;
			}
			for (const line of answerLines) {
				annex.page.drawText(line, {
					x: MARGIN_X + 12,
					y: annex.y - 9,
					size: 9,
					font,
					color: right ? C.secondary : C.critical,
				});
				annex.y -= 11.5;
			}
			for (const line of keyedLines) {
				annex.page.drawText(line, {
					x: MARGIN_X + 12,
					y: annex.y - 9,
					size: 9,
					font: bold,
					color: C.compliant,
				});
				annex.y -= 11.5;
			}
			annex.y -= 7;
		}
		annex.y -= 6;
	}

	// ============================================================
	// FOOTERS ACROSS ALL PAGES
	// ============================================================
	const pages = doc.getPages();
	const footerLeft = pdfSafe(
		`TRIPLE M LEARNING  |  ${review.doc_id}  |  ${review.staff_name} (${review.staff_id})`,
	);
	pages.forEach((p, idx) => {
		p.drawLine({
			start: { x: MARGIN_X, y: 52 },
			end: { x: MARGIN_X + CONTENT_W, y: 52 },
			thickness: 0.5,
			color: C.borderSubtle,
		});
		p.drawText(footerLeft, {
			x: MARGIN_X,
			y: 40,
			size: 8,
			font,
			color: C.muted,
		});
		const pageNumStr = `Page ${idx + 1} of ${pages.length}`;
		const pageNumW = font.widthOfTextAtSize(pageNumStr, 8);
		p.drawText(pageNumStr, {
			x: MARGIN_X + CONTENT_W - pageNumW,
			y: 40,
			size: 8,
			font,
			color: C.muted,
		});
	});

	return doc.save();
}

function measureQuestion(
	qNum: number,
	question: Review["segments"][number]["questions"][number],
	font: PDFFont,
	bold: PDFFont,
): number {
	const promptLines = wrap(
		`${qNum}. ${question.prompt}`,
		bold,
		9.5,
		CONTENT_W - 16,
	);
	const chosen = question.choices[question.chosen_index] ?? "(no answer)";
	const correct = question.choices[question.correct_index] ?? "";
	const right = question.chosen_index === question.correct_index;
	const answerLines = wrap(
		`Answer: ${chosen}${right ? "" : " (not the keyed answer)"}`,
		font,
		9,
		CONTENT_W - 16,
	);
	const keyedLines = right
		? []
		: wrap(`Keyed answer: ${correct}`, bold, 9, CONTENT_W - 16);
	return (
		promptLines.length * 12 +
		answerLines.length * 11.5 +
		keyedLines.length * 11.5 +
		8
	);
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
