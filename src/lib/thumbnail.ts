export const ALLOWED_THUMBNAIL_TYPES = new Set([
	"image/jpeg",
	"image/png",
	"image/webp",
]);

const MAX_UPLOAD_BYTES = 2 * 1024 * 1024;
const MAX_WIDTH = 1280;
const PASSTHROUGH_BYTES = 250 * 1024;

type DecodedImage = {
	width: number;
	height: number;
	source: CanvasImageSource;
	cleanup: () => void;
};

async function decodeImage(file: File): Promise<DecodedImage> {
	if (typeof createImageBitmap === "function") {
		try {
			const bitmap = await createImageBitmap(file);
			return {
				width: bitmap.width,
				height: bitmap.height,
				source: bitmap,
				cleanup: () => bitmap.close(),
			};
		} catch {
			// Fall back to HTMLImageElement below
		}
	}
	const url = URL.createObjectURL(file);
	try {
		const img = await new Promise<HTMLImageElement>((resolve, reject) => {
			const el = new Image();
			el.onload = () => resolve(el);
			el.onerror = () => reject(new Error("Could not read that image file."));
			el.src = url;
		});
		return {
			width: img.naturalWidth,
			height: img.naturalHeight,
			source: img,
			cleanup: () => URL.revokeObjectURL(url),
		};
	} catch (err) {
		URL.revokeObjectURL(url);
		throw err;
	}
}

function encodeCanvas(
	canvas: HTMLCanvasElement,
	type: string,
	quality: number,
): Promise<Blob | null> {
	return new Promise((resolve) => {
		canvas.toBlob((blob) => resolve(blob), type, quality);
	});
}

export async function prepareThumbnailUpload(file: File): Promise<Blob> {
	if (!ALLOWED_THUMBNAIL_TYPES.has(file.type)) {
		throw new Error("Upload a JPG, PNG, or WebP image.");
	}
	const decoded = await decodeImage(file);
	try {
		if (decoded.width <= 0 || decoded.height <= 0) {
			throw new Error("Could not read image dimensions.");
		}
		if (decoded.width <= MAX_WIDTH && file.size <= PASSTHROUGH_BYTES) {
			return file;
		}
		const targetW = Math.min(decoded.width, MAX_WIDTH);
		const targetH = Math.max(
			1,
			Math.round(decoded.height * (targetW / decoded.width)),
		);
		const canvas = document.createElement("canvas");
		canvas.width = targetW;
		canvas.height = targetH;
		const ctx = canvas.getContext("2d");
		if (!ctx) {
			throw new Error("Could not prepare image preview in this browser.");
		}
		ctx.drawImage(decoded.source, 0, 0, targetW, targetH);

		let blob = await encodeCanvas(canvas, "image/webp", 0.85);
		if (!blob || blob.type !== "image/webp") {
			blob = await encodeCanvas(canvas, "image/jpeg", 0.85);
		}
		if (blob && blob.size > MAX_UPLOAD_BYTES) {
			blob = await encodeCanvas(canvas, "image/jpeg", 0.72);
		}
		if (!blob) {
			throw new Error("Could not encode thumbnail image.");
		}
		if (blob.size > MAX_UPLOAD_BYTES) {
			throw new Error("Image is too large (max 2 MB after resize).");
		}
		return blob;
	} finally {
		decoded.cleanup();
	}
}
