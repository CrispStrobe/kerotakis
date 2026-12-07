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

function macShell() {
  const tauri = (window as Window & { __TAURI__?: { core: {
    invoke: <T>(action: string, args: Record<string, unknown>) => Promise<T>;
  } } }).__TAURI__;
  return !iosShell() && /Mac/.test(navigator.platform) && "__TAURI_INTERNALS__" in window ? tauri : undefined;
}

export function pickNativeBenchDocument() {
  return macShell()?.core.invoke<{ name: string; text: string } | null>("pick_bench_document", {});
}

export function saveNativeLabAs(file: File) {
  const mac = macShell();
  if (!mac) return undefined;
  return saveOnMac(mac, file, true).then((name) => ({
    name,
    async write(updated: File) {
      await mac.core.invoke("overwrite_lab_document", { filename: updated.name, data: await fileData(updated) });
    },
  }));
}

function fileData(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] ?? "");
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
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
  const shell = iosShell() ?? macShell();
  if (shell) {
    await shell.core.invoke("share_document", { filename: file.name, data: await fileData(file) });
    return;
  }
  if (navigator.share && navigator.canShare?.({ files: [file] })) {
    await navigator.share({ files: [file] });
    return;
  }
  throw new Error(t("File sharing is unavailable here. Save a copy to share it from another app."));
}

async function saveOnMac(mac: NonNullable<ReturnType<typeof macShell>>, file: File, rememberLab: boolean) {
  const name = await mac.core.invoke<string | null>("save_document", {
    filename: file.name, data: await fileData(file), rememberLab,
  });
  if (name === null) throw new DOMException("", "AbortError");
  return name;
}

export async function saveDocument(file: File): Promise<void> {
  if (iosShell()) {
    await shareDocument(file);
    return;
  }
  const mac = macShell();
  if (mac) {
    await saveOnMac(mac, file, false);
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
  const shell = iosShell() ?? macShell();
  if (shell) await shell.core.invoke("print_document", {});
  else window.print();
}

export async function copyDocumentText(text: string): Promise<void> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
  } catch {
    // Embedded web views may allow a user-initiated copy through the editor.
  }
  const focused = document.activeElement;
  const field = document.createElement("textarea");
  field.value = text;
  field.readOnly = true;
  field.style.cssText = "position:fixed;inset:0 auto auto 0;opacity:0;pointer-events:none";
  document.body.append(field);
  try {
    field.select();
    if (!document.execCommand("copy")) throw new Error(t("Could not copy the journal."));
  } finally {
    field.remove();
    if (focused instanceof HTMLElement) focused.focus({ preventScroll: true });
  }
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
