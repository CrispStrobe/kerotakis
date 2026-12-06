import { t } from "./i18n.svelte";

type SavePicker = (options: { suggestedName: string }) => Promise<FileSystemFileHandle>;

export function savePicker(): SavePicker | undefined {
  const picker = (window as Window & { showSaveFilePicker?: SavePicker }).showSaveFilePicker;
  return picker?.bind(window);
}

function iosShell() {
  const tauri = (window as Window & {
    __TAURI__?: { core: { invoke: (action: string, args: Record<string, unknown>) => Promise<unknown> } };
  }).__TAURI__;
  const ios = /iPhone|iPad|iPod/.test(navigator.userAgent)
    || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
  return ios ? tauri : undefined;
}

export function exportName(name: string, extension: string): string {
  const stem = name.trim().replace(/[\x00-\x1f/\\:]/g, "-").replace(/^\.+/, "").trim();
  const suffix = `.${extension}`;
  if (!stem || stem === extension) return `document${suffix}`;
  return stem.toLowerCase().endsWith(suffix) ? stem : `${stem}${suffix}`;
}

export async function writeDocument(handle: FileSystemFileHandle, file: File): Promise<void> {
  const writable = await handle.createWritable();
  try {
    await writable.write(file);
    await writable.close();
  } catch (error) {
    await writable.abort().catch(() => undefined);
    throw error;
  }
}

export async function shareDocument(file: File): Promise<void> {
  const shell = iosShell();
  if (shell) {
    const data = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(",", 2)[1] ?? "");
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
    await shell.core.invoke("share_document", { filename: file.name, data });
    return;
  }
  if (navigator.share && navigator.canShare?.({ files: [file] })) {
    await navigator.share({ files: [file] });
    return;
  }
  throw new Error(t("File sharing is unavailable here. Save a copy to share it from another app."));
}

export async function saveDocument(file: File): Promise<void> {
  if (iosShell()) {
    await shareDocument(file);
    return;
  }
  const url = URL.createObjectURL(file);
  const link = document.createElement("a");
  link.href = url;
  link.download = file.name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function printDocument(): Promise<void> {
  const shell = iosShell();
  if (shell) await shell.core.invoke("print_document", {});
  else window.print();
}

export async function svgToPng(svg: File, width: number, height: number): Promise<File> {
  const url = URL.createObjectURL(svg);
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    canvas.getContext("2d")?.drawImage(image, 0, 0, width, height);
    const png = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
    if (!png) throw new Error(t("Could not export the image."));
    return new File([png], svg.name.replace(/\.svg$/i, ".png"), { type: "image/png" });
  } finally {
    URL.revokeObjectURL(url);
  }
}
