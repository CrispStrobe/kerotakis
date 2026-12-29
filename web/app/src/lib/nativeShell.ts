/**
 * Native Tauri shell listeners (document open queue and desktop menu bridge)
 * extracted from App.svelte.
 */
import { i18n } from "./i18n.svelte";

export interface NativeDocumentCallbacks {
  openFileMenu: () => void;
  documentAction: (action: () => Promise<void>) => Promise<void>;
  openDocument: (name: string, text: string) => Promise<void>;
  setDocumentError: (message: string) => void;
}

export function listenForNativeDocuments(
  connected: Promise<void>,
  callbacks: NativeDocumentCallbacks,
): (() => void) | undefined {
  const shell = (window as Window & { __TAURI__?: {
    core: { invoke<T>(command: string): Promise<T> };
    event: { listen(event: string, handler: () => void): Promise<() => void> };
  } }).__TAURI__;
  if (!shell || !/Mac|iPad|iPhone|iPod/.test(navigator.platform)) return;
  let active = true;
  let queue = connected;
  const consume = () => {
    queue = queue.then(async () => {
      if (!active) return;
      const recent = await shell.core.invoke<({ Ok: { name: string; text: string } } | { Err: string })[]>(
        "take_opened_documents",
      );
      for (const result of recent) {
        callbacks.openFileMenu();
        await callbacks.documentAction(async () => {
          if ("Err" in result) throw new Error(result.Err);
          await callbacks.openDocument(result.Ok.name, result.Ok.text);
        });
      }
    }).catch((error: unknown) => {
      callbacks.setDocumentError(error instanceof Error ? error.message : String(error));
      callbacks.openFileMenu();
    });
  };
  const listening = shell.event.listen("lab-documents-opened", consume);
  void listening.then(consume, consume);
  return () => {
    active = false;
    void listening.then((stop) => stop(), () => undefined);
  };
}

export interface DesktopMenuCallbacks {
  canRunCommand: () => boolean;
  runBenchMenu: (command: string) => void;
}

export function listenForDesktopMenu(
  callbacks: DesktopMenuCallbacks,
): (() => void) | undefined {
  const shell = (window as Window & { __TAURI__?: {
    event: { listen(name: string, handler: (event: { payload: string }) => void): Promise<() => void> };
    core: { invoke(name: string, arguments_: { locale: string }): Promise<unknown> };
  } }).__TAURI__;
  if (!shell) return undefined;
  const listening = shell.event.listen("bench-menu-command", ({ payload }) => {
    if (callbacks.canRunCommand()) callbacks.runBenchMenu(payload);
  });
  void listening.catch(() => {});
  const mobile = /iPhone|iPad|iPod|Android/.test(navigator.userAgent)
    || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
  const syncLocale = (locale: string) => {
    if (!mobile) void shell.core.invoke("set_desktop_menu_locale", { locale }).catch(() => {});
  };
  syncLocale(i18n.locale);
  const stopLocale = i18n.onChange(syncLocale);
  return () => { stopLocale(); void listening.then((stop) => stop(), () => undefined); };
}
