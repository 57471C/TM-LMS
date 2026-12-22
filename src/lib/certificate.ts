import {
	PDFDocument,
	type PDFFont,
	type PDFPage,
	rgb,
	StandardFonts,
} from "pdf-lib";
import {
	formatChoices,
	isQuestionCorrect,
	learnerModuleTitle,
	type Review,
} from "./player";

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
	rule: rgb(148 / 255, 163 / 255, 184 / 255),
	border: rgb(203 / 255, 213 / 255, 225 / 255),
	borderSubtle: rgb(226 / 255, 232 / 255, 240 / 255),
	compliant: rgb(30 / 255, 123 / 255, 52 / 255),
	critical: rgb(185 / 255, 28 / 255, 28 / 255),
	warning: rgb(146 / 255, 64 / 255, 14 / 255),
};

const WIN_ANSI_EXTRA = new Set([
	"\u20AC", // €
	"\u201A", // ‚
	"\u0192", // ƒ
	"\u201E", // „
	"\u2026", // …
	"\u2020", // †
	"\u2021", // ‡
	"\u02C6", // ˆ
	"\u2030", // ‰
	"\u0160", // Š
	"\u2039", // ‹
	"\u0152", // Œ
	"\u017D", // Ž
	"\u2018", // ‘
	"\u2019", // ’
	"\u201C", // “
	"\u201D", // ”
	"\u2022", // •
	"\u2013", // –
	"\u2014", // —
	"\u02DC", // ˜
	"\u2122", // ™
	"\u0161", // š
	"\u203A", // ›
	"\u0153", // œ
	"\u017E", // ž
	"\u0178", // Ÿ
]);

const LATIN_FALLBACK_MAP: Record<string, string> = {
	"\u0110": "D", // Đ
	"\u0111": "d", // đ
	"\u0141": "L", // Ł
	"\u0142": "l", // ł
	"\u0126": "H", // Ħ
	"\u0127": "h", // ħ
	"\u0166": "T", // Ŧ
	"\u0167": "t", // ŧ
	"\u0131": "i", // ı
};

function isWinAnsiChar(ch: string): boolean {
	const code = ch.charCodeAt(0);
	if (ch.length !== 1) return false;
	if (code === 0x09 || code === 0x0a || code === 0x0d) return true;
	if (code >= 0x20 && code <= 0x7e) return true;
	if (code >= 0xa0 && code <= 0xff) return true;
	return WIN_ANSI_EXTRA.has(ch);
}

function pdfSafe(text: string): string {
	const normalized = text
		.replace(/[\u2018\u2019]/g, "'")
		.replace(/[\u201C\u201D]/g, '"')
		.replace(/[\u2013\u2014]/g, "-")
		.replace(/\u2026/g, "...")
		.replace(/[\u200D\uFE0E\uFE0F]/g, "")
		.replace(/\p{Extended_Pictographic}/gu, "");
	let out = "";
	for (const ch of normalized) {
		if (isWinAnsiChar(ch)) {
			out += ch;
			continue;
		}
		const mapped = LATIN_FALLBACK_MAP[ch];
		if (mapped) {
			out += mapped;
			continue;
		}
		const stripped = ch.normalize("NFD").replace(/\p{M}/gu, "");
		if (stripped.length > 0 && [...stripped].every((c) => isWinAnsiChar(c))) {
			out += stripped;
			continue;
		}
		out += "?";
	}
	return out.replace(/ {2,}/g, " ");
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
	const pushToken = (token: string) => {
		if (font.widthOfTextAtSize(token, size) <= maxWidth) {
			lines.push(token);
			return;
		}
		let chunk = "";
		for (const ch of token) {
			const nextChunk = chunk + ch;
			if (font.widthOfTextAtSize(nextChunk, size) > maxWidth && chunk) {
				lines.push(chunk);
				chunk = ch;
			} else {
				chunk = nextChunk;
			}
		}
		if (chunk) lines.push(chunk);
	};
	for (const word of words) {
		const next = line ? `${line} ${word}` : word;
		if (font.widthOfTextAtSize(next, size) <= maxWidth) {
			line = next;
		} else {
			if (line) lines.push(line);
			if (font.widthOfTextAtSize(word, size) > maxWidth) {
				pushToken(word);
				line = "";
			} else {
				line = word;
			}
		}
	}
	if (line) lines.push(line);
	return lines.length ? lines : [""];
}

type AnnexPreset = {
	subSize: number;
	subLead: number;
	hdrBaselineOffset: number;
	hdrRuleOffset: number;
	hdrGap: number;
	promptSize: number;
	promptLead: number;
	answerSize: number;
	answerLead: number;
	qGap: number;
	segGap: number;
};

const ANNEX_PRESETS: AnnexPreset[] = [
	{
		subSize: 9,
		subLead: 11.5,
		hdrBaselineOffset: 11,
		hdrRuleOffset: 5,
		hdrGap: 8,
		promptSize: 9.5,
		promptLead: 12,
		answerSize: 9,
		answerLead: 11.5,
		qGap: 7,
		segGap: 8,
	},
	{
		subSize: 8.5,
		subLead: 10.5,
		hdrBaselineOffset: 10,
		hdrRuleOffset: 4,
		hdrGap: 6,
		promptSize: 8.5,
		promptLead: 10.5,
		answerSize: 8,
		answerLead: 10,
		qGap: 4.5,
		segGap: 6,
	},
	{
		subSize: 8,
		subLead: 9.5,
		hdrBaselineOffset: 9,
		hdrRuleOffset: 3.5,
		hdrGap: 5,
		promptSize: 8,
		promptLead: 9.5,
		answerSize: 7.5,
		answerLead: 9,
		qGap: 3.5,
		segGap: 4.5,
	},
];

type ListPreset = {
	textSize: number;
	lineLead: number;
	padY: number;
};

const LIST_PRESETS: ListPreset[] = [
	{ textSize: 9.5, lineLead: 11.5, padY: 9 },
	{ textSize: 8.5, lineLead: 10.5, padY: 6.5 },
	{ textSize: 8, lineLead: 9.5, padY: 5 },
];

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
	const oblique = await doc.embedFont(StandardFonts.HelveticaOblique);
	const signature = await doc.embedPng(dataUrlBytes(signatureDataUrl));
	const whenStr = formatWhen(completedAt);

	const totalCheckpoints = review.segments.length;
	const displayTitle = learnerModuleTitle(review.title);
	const passedCheckpoints = review.segments.filter(
		(s) => s.result === "tick",
	).length;
	const allQuestions = review.segments.flatMap((s) => s.questions);
	const totalQuestions = allQuestions.length;
	const correctQuestions = allQuestions.filter((q) =>
		isQuestionCorrect(q),
	).length;
	const scorePct =
		totalQuestions > 0
			? Math.round((correctQuestions / totalQuestions) * 100)
			: 100;
	const allPassed =
		passedCheckpoints === totalCheckpoints &&
		correctQuestions === totalQuestions;

	// ============================================================
	// PAGE 1 — TRAINING COMPLETION CERTIFICATE (SWISS EDITORIAL)
	// ============================================================
	const page1 = doc.getPages()[0];

	// Quiet top-right tag next to template top-left logo (zero truncation)
	const headerTitle = "TRAINING RECORD";
	const headerTitleW = bold.widthOfTextAtSize(headerTitle, 9.5);
	page1.drawText(headerTitle, {
		x: MARGIN_X + CONTENT_W - headerTitleW,
		y: 786,
		size: 9.5,
		font: bold,
		color: C.navy,
	});
	const docIdLines = wrap(review.doc_id, font, 9, CONTENT_W * 0.48);
	let docIdY = 773;
	for (const line of docIdLines) {
		const lineW = font.widthOfTextAtSize(line, 9);
		page1.drawText(line, {
			x: MARGIN_X + CONTENT_W - lineW,
			y: docIdY,
			size: 9,
			font,
			color: C.muted,
		});
		docIdY -= 11;
	}

	// Primary divider rule below logo (drops if multi-line doc_id ever needs room)
	const topRuleY = Math.min(746, docIdY + 2);
	page1.drawLine({
		start: { x: MARGIN_X, y: topRuleY },
		end: { x: MARGIN_X + CONTENT_W, y: topRuleY },
		thickness: 1,
		color: C.navy,
	});

	// Hero block
	let heroY = topRuleY - 26;
	page1.drawText("CERTIFICATE OF COMPLETION", {
		x: MARGIN_X,
		y: heroY,
		size: 8,
		font: bold,
		color: C.muted,
	});
	heroY -= 24;

	const titleLines = wrap(displayTitle, bold, 20, CONTENT_W);
	for (const line of titleLines) {
		page1.drawText(line, {
			x: MARGIN_X,
			y: heroY,
			size: 20,
			font: bold,
			color: C.navy,
		});
		heroY -= 24;
	}

	heroY -= 2;
	const workerName = pdfSafe(review.staff_name);
	const workerNameW = bold.widthOfTextAtSize(workerName, 13);
	const workerMeta = pdfSafe(
		`StaffID ${review.staff_id} \u00B7 ${review.work_area || "All areas"} \u00B7 ${whenStr}`,
	);
	const workerMetaWithDot = ` \u00B7 ${workerMeta}`;
	const workerMetaW = font.widthOfTextAtSize(workerMetaWithDot, 10);

	page1.drawText(workerName, {
		x: MARGIN_X,
		y: heroY,
		size: 13,
		font: bold,
		color: C.ink,
	});
	if (workerNameW + workerMetaW <= CONTENT_W) {
		page1.drawText(workerMetaWithDot, {
			x: MARGIN_X + workerNameW,
			y: heroY,
			size: 10,
			font,
			color: C.secondary,
		});
		heroY -= 18;
	} else {
		heroY -= 15;
		const metaLines = wrap(workerMeta, font, 10, CONTENT_W);
		for (const line of metaLines) {
			page1.drawText(line, {
				x: MARGIN_X,
				y: heroY,
				size: 10,
				font,
				color: C.secondary,
			});
			heroY -= 13;
		}
		heroY -= 4;
	}

	const statusColor = allPassed ? C.compliant : C.warning;
	const statusText = pdfSafe(
		totalCheckpoints === 0
			? "COMPLETED \u00B7 Video Module Watched & Acknowledged"
			: allPassed
				? `PASSED \u00B7 ${scorePct}% (${passedCheckpoints}/${totalCheckpoints} Checkpoints \u00B7 ${correctQuestions}/${totalQuestions} Correct)`
				: `COMPLETED WITH REVIEW \u00B7 ${scorePct}% (${passedCheckpoints}/${totalCheckpoints} Checkpoints \u00B7 ${correctQuestions}/${totalQuestions} Correct)`,
	);
	page1.drawCircle({
		x: MARGIN_X + 3,
		y: heroY + 3,
		size: 3,
		color: statusColor,
	});
	page1.drawText(statusText, {
		x: MARGIN_X + 12,
		y: heroY,
		size: 9.5,
		font: bold,
		color: statusColor,
	});
	const heroBottomY = heroY - 22;

	// Bottom sign-off anchor (measured upward from FLOOR_Y)
	const sigLineY = FLOOR_Y + 18; // 76
	const sigTopY = FLOOR_Y + 60; // 118
	const ackLines = wrap(ACKNOWLEDGMENT_TEXT, font, 8.5, CONTENT_W);
	const ackBottomY = sigTopY + 14;
	const ackTopRuleY = ackBottomY + ackLines.length * 12 + 22;

	// Signature baseline row
	const sigLeftW = 290;
	const sigRightW = 185;
	const sigRightX = MARGIN_X + CONTENT_W - sigRightW;

	const maxSigW = 150;
	const maxSigH = 34;
	const scale = Math.min(maxSigW / signature.width, maxSigH / signature.height);
	const sigW = signature.width * scale;
	const sigH = signature.height * scale;
	page1.drawImage(signature, {
		x: MARGIN_X,
		y: sigLineY + 4,
		width: sigW,
		height: sigH,
	});
	page1.drawLine({
		start: { x: MARGIN_X, y: sigLineY },
		end: { x: MARGIN_X + sigLeftW, y: sigLineY },
		thickness: 0.75,
		color: C.rule,
	});
	const signerLabel = pdfSafe(
		`${review.staff_name} \u00B7 StaffID ${review.staff_id}`,
	);
	const signerLines = wrap(signerLabel, bold, 8.5, sigLeftW);
	let sigTextY = sigLineY - 12;
	for (const line of signerLines) {
		page1.drawText(line, {
			x: MARGIN_X,
			y: sigTextY,
			size: 8.5,
			font: bold,
			color: C.ink,
		});
		sigTextY -= 10.5;
	}
	const sigHint = "Worker Signature";
	const sigHintW = font.widthOfTextAtSize(sigHint, 8);
	const firstSignerW = bold.widthOfTextAtSize(signerLines[0], 8.5);
	if (signerLines.length === 1 && firstSignerW + sigHintW + 10 <= sigLeftW) {
		page1.drawText(sigHint, {
			x: MARGIN_X + sigLeftW - sigHintW,
			y: sigLineY - 12,
			size: 8,
			font,
			color: C.muted,
		});
	} else {
		page1.drawText(sigHint, {
			x: MARGIN_X,
			y: sigTextY,
			size: 7.5,
			font,
			color: C.muted,
		});
	}

	page1.drawText(pdfSafe(whenStr), {
		x: sigRightX,
		y: sigLineY + 7,
		size: 9.5,
		font: bold,
		color: C.ink,
	});
	page1.drawLine({
		start: { x: sigRightX, y: sigLineY },
		end: { x: MARGIN_X + CONTENT_W, y: sigLineY },
		thickness: 0.75,
		color: C.rule,
	});
	page1.drawText("Date & Time Signed", {
		x: sigRightX,
		y: sigLineY - 12,
		size: 8,
		font,
		color: C.muted,
	});

	// Open Acknowledgment block
	page1.drawLine({
		start: { x: MARGIN_X, y: ackTopRuleY },
		end: { x: MARGIN_X + CONTENT_W, y: ackTopRuleY },
		thickness: 0.75,
		color: C.border,
	});
	page1.drawText("WORKER ACKNOWLEDGMENT", {
		x: MARGIN_X,
		y: ackTopRuleY - 15,
		size: 7.5,
		font: bold,
		color: C.navy,
	});
	let ackY = ackTopRuleY - 29;
	for (const line of ackLines) {
		page1.drawText(line, {
			x: MARGIN_X,
			y: ackY,
			size: 8.5,
			font,
			color: C.secondary,
		});
		ackY -= 12;
	}

	// Borderless Checkpoint Summary list
	const listHeaderY = heroBottomY;
	page1.drawText(`CHECKPOINT SUMMARY (${totalCheckpoints})`, {
		x: MARGIN_X,
		y: listHeaderY,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	const scoreHdr = "SCORE";
	const scoreHdrW = bold.widthOfTextAtSize(scoreHdr, 7.5);
	page1.drawText(scoreHdr, {
		x: MARGIN_X + CONTENT_W - 76 - scoreHdrW,
		y: listHeaderY,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	const resHdr = "RESULT";
	const resHdrW = bold.widthOfTextAtSize(resHdr, 7.5);
	page1.drawText(resHdr, {
		x: MARGIN_X + CONTENT_W - resHdrW,
		y: listHeaderY,
		size: 7.5,
		font: bold,
		color: C.muted,
	});
	const listHeaderRuleY = listHeaderY - 6;
	page1.drawLine({
		start: { x: MARGIN_X, y: listHeaderRuleY },
		end: { x: MARGIN_X + CONTENT_W, y: listHeaderRuleY },
		thickness: 0.75,
		color: C.border,
	});

	const availableListH = listHeaderRuleY - (ackTopRuleY + 26);
	const titleMaxW = CONTENT_W - 132;
	const measureRows = (preset: ListPreset) => {
		const items = review.segments.map((segment) => {
			const lines = wrap(segment.title, font, preset.textSize, titleMaxW);
			const h = lines.length * preset.lineLead + preset.padY;
			return { segment, lines, h };
		});
		const totalH = items.reduce((sum, item) => sum + item.h, 0);
		return { items, totalH };
	};

	let listPreset = LIST_PRESETS[LIST_PRESETS.length - 1];
	let measuredList = measureRows(listPreset);
	for (const candidate of LIST_PRESETS) {
		const check = measureRows(candidate);
		if (check.totalH <= availableListH) {
			listPreset = candidate;
			measuredList = check;
			break;
		}
	}

	let rowTop = listHeaderRuleY;
	if (totalCheckpoints === 0) {
		page1.drawText("No quiz checkpoints in this module.", {
			x: MARGIN_X,
			y: rowTop - 16,
			size: 9.5,
			font: oblique,
			color: C.muted,
		});
		rowTop -= 22;
	} else {
		const extraSlack =
			measuredList.totalH < availableListH
				? Math.min(
						6,
						Math.floor(
							(availableListH - measuredList.totalH) / totalCheckpoints,
						),
					)
				: 0;
		for (const item of measuredList.items) {
			const rowH = item.h + extraSlack;
			const rBottom = rowTop - rowH;
			const textBlockH = item.lines.length * listPreset.lineLead;
			const topBaseline =
				rowTop - (rowH - textBlockH) / 2 - listPreset.textSize * 0.85;

			item.lines.forEach((line, idx) => {
				page1.drawText(line, {
					x: MARGIN_X,
					y: topBaseline - idx * listPreset.lineLead,
					size: listPreset.textSize,
					font,
					color: C.ink,
				});
			});

			const segTotal = item.segment.questions.length;
			const segCorrect = item.segment.questions.filter((q) =>
				isQuestionCorrect(q),
			).length;
			const scoreStr = `${segCorrect}/${segTotal}`;
			const scoreSize = listPreset.textSize < 9 ? 8.5 : 9;
			const scoreW = font.widthOfTextAtSize(scoreStr, scoreSize);
			page1.drawText(scoreStr, {
				x: MARGIN_X + CONTENT_W - 76 - scoreW,
				y: topBaseline,
				size: scoreSize,
				font,
				color: C.muted,
			});

			const isPassed = item.segment.result === "tick";
			const resStr = isPassed ? "Pass" : "Not Passed";
			const resW = bold.widthOfTextAtSize(resStr, scoreSize);
			page1.drawText(resStr, {
				x: MARGIN_X + CONTENT_W - resW,
				y: topBaseline,
				size: scoreSize,
				font: bold,
				color: isPassed ? C.compliant : C.critical,
			});

			page1.drawLine({
				start: { x: MARGIN_X, y: rBottom },
				end: { x: MARGIN_X + CONTENT_W, y: rBottom },
				thickness: 0.5,
				color: C.borderSubtle,
			});
			rowTop = rBottom;
		}
	}

	page1.drawText(
		"Full question-and-answer transcript attached on following page(s).",
		{
			x: MARGIN_X,
			y: rowTop - 13,
			size: 8,
			font: oblique,
			color: C.muted,
		},
	);

	// ============================================================
	// PAGE 2+ — ASSESSMENT Q&A EVIDENCE ANNEX (FULL IDENTITY + 2-PAGE FIT)
	// ============================================================
	const signNameX = MARGIN_X;
	const signNameW = 220;
	const signSigX = signNameX + signNameW + 16;
	const signSigW = 124;
	const signDateX = signSigX + signSigW + 16;
	const signDateW = MARGIN_X + CONTENT_W - signDateX;

	const annexNameLines = wrap(review.staff_name, bold, 8, signNameW);
	const annexDateLines = wrap(whenStr, bold, 8, signDateW);
	const signExtraH =
		Math.max(0, Math.max(annexNameLines.length, annexDateLines.length) - 2) *
		9.5;
	const signCaptionY = 56.5;
	const signRuleY = 65;
	const signStripTopY = 91 + signExtraH;
	const annexFloorY = signStripTopY + 7;

	const annexSigScale = Math.min(114 / signature.width, 21 / signature.height);
	const annexSigW = signature.width * annexSigScale;
	const annexSigH = signature.height * annexSigScale;

	function renderAnnexSignOff(p: PDFPage) {
		p.drawLine({
			start: { x: MARGIN_X, y: signStripTopY },
			end: { x: MARGIN_X + CONTENT_W, y: signStripTopY },
			thickness: 0.5,
			color: C.border,
		});

		const drawBottomAlignedLines = (lines: string[], x: number) => {
			if (lines.length === 1) {
				p.drawText(lines[0], {
					x,
					y: 69,
					size: 8,
					font: bold,
					color: C.ink,
				});
				return;
			}
			for (let i = 0; i < lines.length; i += 1) {
				p.drawText(lines[i], {
					x,
					y: 68.5 + (lines.length - 1 - i) * 9.5,
					size: 8,
					font: bold,
					color: C.ink,
				});
			}
		};

		const drawColFooter = (x: number, w: number, caption: string) => {
			p.drawLine({
				start: { x, y: signRuleY },
				end: { x: x + w, y: signRuleY },
				thickness: 0.5,
				color: C.rule,
			});
			p.drawText(caption, {
				x,
				y: signCaptionY,
				size: 6.5,
				font,
				color: C.muted,
			});
		};

		drawBottomAlignedLines(annexNameLines, signNameX);
		drawColFooter(signNameX, signNameW, "Worker Name");

		p.drawImage(signature, {
			x: signSigX,
			y: signRuleY + 2,
			width: annexSigW,
			height: annexSigH,
		});
		drawColFooter(signSigX, signSigW, "Worker Signature");

		drawBottomAlignedLines(annexDateLines, signDateX);
		drawColFooter(signDateX, signDateW, "Date & Time Signed");
	}

	function renderAnnexHeader(p: PDFPage | null): number {
		let y = 788;
		const eyebrow = "ASSESSMENT Q&A ANNEX";
		const rightMeta = pdfSafe(`${review.doc_id} \u00B7 ${whenStr}`);
		const rightMetaLines = wrap(rightMeta, font, 8.5, CONTENT_W * 0.55);

		if (p) {
			p.drawText(eyebrow, {
				x: MARGIN_X,
				y,
				size: 8,
				font: bold,
				color: C.muted,
			});
		}
		let metaY = y;
		for (const line of rightMetaLines) {
			if (p) {
				const w = font.widthOfTextAtSize(line, 8.5);
				p.drawText(line, {
					x: MARGIN_X + CONTENT_W - w,
					y: metaY,
					size: 8.5,
					font,
					color: C.muted,
				});
			}
			metaY -= 11;
		}
		y = Math.min(y - 16, metaY - 5);

		const annexTitleLines = wrap(displayTitle, bold, 11, CONTENT_W);
		for (const line of annexTitleLines) {
			if (p) {
				p.drawText(line, {
					x: MARGIN_X,
					y,
					size: 11,
					font: bold,
					color: C.navy,
				});
			}
			y -= 13.5;
		}

		const workerLineText = pdfSafe(
			`${review.staff_name} \u00B7 StaffID ${review.staff_id} \u00B7 ${review.work_area || "All areas"}`,
		);
		const annexWorkerLines = wrap(workerLineText, font, 8.5, CONTENT_W);
		for (const line of annexWorkerLines) {
			if (p) {
				p.drawText(line, {
					x: MARGIN_X,
					y,
					size: 8.5,
					font,
					color: C.secondary,
				});
			}
			y -= 11;
		}

		const ruleY = y + 4;
		if (p) {
			p.drawLine({
				start: { x: MARGIN_X, y: ruleY },
				end: { x: MARGIN_X + CONTENT_W, y: ruleY },
				thickness: 1,
				color: C.navy,
			});
		}
		return ruleY - 12;
	}

	function runAnnex(preset: AnnexPreset, dryRun: boolean): number {
		let pageCount = 1;
		const startPage = (): { page: PDFPage | null; y: number } => {
			if (dryRun) {
				return { page: null, y: renderAnnexHeader(null) };
			}
			const p = doc.addPage([PAGE_W, PAGE_H]);
			drawFrame(p);
			renderAnnexSignOff(p);
			return { page: p, y: renderAnnexHeader(p) };
		};

		let annex = startPage();
		let qCounter = 0;

		for (const segment of review.segments) {
			const isPassed = segment.result === "tick";
			const subLines = wrap(
				segment.title.toUpperCase(),
				bold,
				preset.subSize,
				CONTENT_W - 76,
			);
			const segHeaderH =
				preset.hdrBaselineOffset +
				(subLines.length - 1) * preset.subLead +
				preset.hdrRuleOffset +
				preset.hdrGap;

			const firstQ = segment.questions[0];
			const firstQH = firstQ
				? measureQuestion(qCounter + 1, firstQ, font, bold, preset)
				: 0;
			if (annex.y - (segHeaderH + firstQH + 2) < annexFloorY) {
				annex = startPage();
				pageCount += 1;
			}

			const firstHdrBaselineY = annex.y - preset.hdrBaselineOffset;
			subLines.forEach((line, idx) => {
				if (annex.page) {
					annex.page.drawText(line, {
						x: MARGIN_X,
						y: firstHdrBaselineY - idx * preset.subLead,
						size: preset.subSize,
						font: bold,
						color: C.navy,
					});
				}
			});
			if (annex.page) {
				const statusLabel = isPassed ? "Pass" : "Not Passed";
				const statusW = bold.widthOfTextAtSize(
					statusLabel,
					preset.subSize - 0.5,
				);
				annex.page.drawText(statusLabel, {
					x: MARGIN_X + CONTENT_W - statusW,
					y: firstHdrBaselineY,
					size: preset.subSize - 0.5,
					font: bold,
					color: isPassed ? C.compliant : C.critical,
				});
			}
			const hdrRuleY =
				firstHdrBaselineY -
				(subLines.length - 1) * preset.subLead -
				preset.hdrRuleOffset;
			if (annex.page) {
				annex.page.drawLine({
					start: { x: MARGIN_X, y: hdrRuleY },
					end: { x: MARGIN_X + CONTENT_W, y: hdrRuleY },
					thickness: 0.75,
					color: C.navy,
				});
			}
			annex.y = hdrRuleY - preset.hdrGap;

			for (const question of segment.questions) {
				qCounter += 1;
				const blockH = measureQuestion(qCounter, question, font, bold, preset);
				if (annex.y - blockH < annexFloorY) {
					annex = startPage();
					pageCount += 1;
					const contLines = wrap(
						`${segment.title} (continued)`,
						bold,
						preset.subSize - 0.5,
						CONTENT_W,
					);
					for (const line of contLines) {
						if (annex.page) {
							annex.page.drawText(line, {
								x: MARGIN_X,
								y: annex.y - 10,
								size: preset.subSize - 0.5,
								font: bold,
								color: C.muted,
							});
						}
						annex.y -= preset.subLead;
					}
					annex.y -= 6;
				}

				const promptLines = wrap(
					`${qCounter}. ${question.prompt}`,
					bold,
					preset.promptSize,
					CONTENT_W - 16,
				);
				const chosen = formatChoices(question.choices, question.chosen_indices);
				const correct = formatChoices(
					question.choices,
					question.correct_indices,
					"",
				);
				const right = isQuestionCorrect(question);
				const answerLines = wrap(
					`Answer: ${chosen}${right ? "" : " (not the keyed answer)"}`,
					font,
					preset.answerSize,
					CONTENT_W - 16,
				);
				const keyedLines = right
					? []
					: wrap(
							`Keyed answer: ${correct}`,
							bold,
							preset.answerSize,
							CONTENT_W - 16,
						);

				for (const line of promptLines) {
					if (annex.page) {
						annex.page.drawText(line, {
							x: MARGIN_X + 8,
							y: annex.y - preset.promptSize,
							size: preset.promptSize,
							font: bold,
							color: C.ink,
						});
					}
					annex.y -= preset.promptLead;
				}
				for (const line of answerLines) {
					if (annex.page) {
						annex.page.drawText(line, {
							x: MARGIN_X + 16,
							y: annex.y - preset.answerSize,
							size: preset.answerSize,
							font,
							color: right ? C.secondary : C.critical,
						});
					}
					annex.y -= preset.answerLead;
				}
				for (const line of keyedLines) {
					if (annex.page) {
						annex.page.drawText(line, {
							x: MARGIN_X + 16,
							y: annex.y - preset.answerSize,
							size: preset.answerSize,
							font: bold,
							color: C.compliant,
						});
					}
					annex.y -= preset.answerLead;
				}
				annex.y -= preset.qGap;
			}
			annex.y -= preset.segGap;
		}
		return pageCount;
	}

	if (totalCheckpoints > 0) {
		let chosenPreset = ANNEX_PRESETS[ANNEX_PRESETS.length - 1];
		for (const candidate of ANNEX_PRESETS) {
			if (runAnnex(candidate, true) === 1) {
				chosenPreset = candidate;
				break;
			}
		}
		runAnnex(chosenPreset, false);
	}

	// ============================================================
	// FOOTERS ACROSS ALL PAGES (ZERO TRUNCATION)
	// ============================================================
	const pages = doc.getPages();
	const footerLeftText = pdfSafe(
		`Triple M Learning \u00B7 ${review.doc_id} \u00B7 ${review.staff_name} (${review.staff_id})`,
	);
	pages.forEach((p, idx) => {
		p.drawLine({
			start: { x: MARGIN_X, y: 52 },
			end: { x: MARGIN_X + CONTENT_W, y: 52 },
			thickness: 0.5,
			color: C.borderSubtle,
		});
		const pageNumStr = `Page ${idx + 1} of ${pages.length}`;
		const pageNumW8 = font.widthOfTextAtSize(pageNumStr, 8);
		const leftW8 = font.widthOfTextAtSize(footerLeftText, 8);

		let fSize = 8;
		if (leftW8 + pageNumW8 + 14 > CONTENT_W) {
			fSize = 7;
		}
		const pageNumW = font.widthOfTextAtSize(pageNumStr, fSize);
		const maxLeftW = CONTENT_W - pageNumW - 12;
		const footerLines = wrap(footerLeftText, font, fSize, maxLeftW);

		if (footerLines.length === 1) {
			p.drawText(footerLines[0], {
				x: MARGIN_X,
				y: 40,
				size: fSize,
				font,
				color: C.muted,
			});
		} else {
			footerLines.slice(0, 2).forEach((line, lineIdx) => {
				p.drawText(line, {
					x: MARGIN_X,
					y: 43 - lineIdx * 8.5,
					size: fSize,
					font,
					color: C.muted,
				});
			});
		}
		p.drawText(pageNumStr, {
			x: MARGIN_X + CONTENT_W - pageNumW,
			y: 40,
			size: fSize,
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
	preset: AnnexPreset,
): number {
	const promptLines = wrap(
		`${qNum}. ${question.prompt}`,
		bold,
		preset.promptSize,
		CONTENT_W - 16,
	);
	const chosen = formatChoices(question.choices, question.chosen_indices);
	const correct = formatChoices(question.choices, question.correct_indices, "");
	const right = isQuestionCorrect(question);
	const answerLines = wrap(
		`Answer: ${chosen}${right ? "" : " (not the keyed answer)"}`,
		font,
		preset.answerSize,
		CONTENT_W - 16,
	);
	const keyedLines = right
		? []
		: wrap(`Keyed answer: ${correct}`, bold, preset.answerSize, CONTENT_W - 16);
	return (
		promptLines.length * preset.promptLead +
		answerLines.length * preset.answerLead +
		keyedLines.length * preset.answerLead +
		preset.qGap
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
