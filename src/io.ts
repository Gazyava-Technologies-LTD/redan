import { invoke } from "@tauri-apps/api/core";
import { native, type Shot, type Hit } from "./model";
import { canvas } from "./canvas/render";

export async function frame() {
  const data = await invoke<ArrayBuffer>("frame");
  const view = new DataView(data);
  const image = canvas(view.getUint32(0, true), view.getUint32(4, true));
  image
    .getContext("2d")!
    .putImageData(
      new ImageData(new Uint8ClampedArray(data, 8), image.width, image.height),
      0,
      0,
    );
  return image;
}
export async function scan(
  image: HTMLCanvasElement,
  captureId?: number,
): Promise<Shot> {
  if (!native)
    return {
      image,
      hits: [],
      error: "Automatic detection requires Redan desktop. Review manually.",
    };
  if (captureId !== undefined) {
    try {
      return { image, hits: await invoke<Hit[]>("detections", { captureId }) };
    } catch (e) {
      return { image, hits: [], error: String(e) };
    }
  }
  const { width: w, height: h } = image;
  const bytes = new Uint8Array(w * h * 4 + 8);
  const header = new DataView(bytes.buffer);
  header.setUint32(0, w, true);
  header.setUint32(4, h, true);
  bytes.set(image.getContext("2d")!.getImageData(0, 0, w, h).data, 8);
  try {
    return { image, hits: await invoke<Hit[]>("scan", bytes) };
  } catch (e) {
    return { image, hits: [], error: String(e) };
  }
}
export async function loadImage(blob: Blob) {
  if (!["image/png", "image/jpeg", "image/webp"].includes(blob.type))
    throw Error("Choose a PNG, JPEG or WebP image.");
  const url = URL.createObjectURL(blob);
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    if (img.width * img.height > 50000000)
      throw Error("Choose an image under 50 megapixels.");
    const result = canvas(img.width, img.height);
    result.getContext("2d")!.drawImage(img, 0, 0);
    return result;
  } finally {
    URL.revokeObjectURL(url);
  }
}
export async function output(el: HTMLCanvasElement, copy: boolean) {
  const blob = await new Promise<Blob>((resolve, reject) =>
    el.toBlob(
      (b) => (b ? resolve(b) : reject(Error("Could not render PNG"))),
      "image/png",
    ),
  );
  if (native) {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    if (copy) await invoke("copy_png", bytes);
    else return invoke<boolean>("save_png", bytes);
  } else if (copy)
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
  else {
    const link = document.createElement("a");
    link.download = "Redan.png";
    link.href = URL.createObjectURL(blob);
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 2000);
  }
  return true;
}
