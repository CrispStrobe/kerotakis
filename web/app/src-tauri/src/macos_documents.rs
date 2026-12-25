use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{mpsc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSModalResponseOK, NSOpenPanel, NSPrintInfo, NSSavePanel, NSSharingServicePicker,
};
use objc2_foundation::{NSArray, NSData, NSRectEdge, NSString, NSURL};
use objc2_web_kit::WKWebView;
use tauri::{Manager, WebviewWindow};

use super::OpenedDocument;

#[derive(Default)]
pub struct SharedDocuments(Mutex<Vec<PathBuf>>);

#[derive(Default)]
pub struct SavedLab(Mutex<Option<PathBuf>>);

impl Drop for SharedDocuments {
    fn drop(&mut self) {
        if let Ok(directories) = self.0.get_mut() {
            for path in directories {
                let _ = std::fs::remove_dir_all(path);
            }
        }
    }
}

async fn on_main<T: Send + 'static>(
    window: WebviewWindow,
    action: impl FnOnce(MainThreadMarker) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (sender, receiver) = mpsc::channel();
        window
            .run_on_main_thread(move || {
                let result = MainThreadMarker::new()
                    .ok_or_else(|| "The document panel requires the main thread.".to_owned())
                    .and_then(action);
                let _ = sender.send(result);
            })
            .map_err(|error| error.to_string())?;
        receiver.recv().map_err(|error| error.to_string())?
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn pick_bench_document(window: WebviewWindow) -> Result<Option<OpenedDocument>, String> {
    on_main(window, |mtm| {
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        if panel.runModal() != NSModalResponseOK {
            return Ok(None);
        }
        let path = panel
            .URL()
            .and_then(|url| url.path())
            .ok_or("No document was selected.")?;
        super::read_opened_document(Path::new(&path.to_string()))
            .ok_or_else(|| "Choose a .lab or .kerolab document.".to_owned())?
            .map(Some)
    })
    .await
}

fn file_bytes(filename: &str, data: &str) -> Result<Vec<u8>, String> {
    let mut parts = Path::new(filename).components();
    if !matches!(parts.next(), Some(Component::Normal(_)))
        || parts.next().is_some()
        || filename.len() > 200
        || data.len() > 32 * 1024 * 1024
    {
        return Err("Invalid document name or size.".into());
    }
    super::base64_decode(data)
}

#[tauri::command]
pub async fn save_document(
    window: WebviewWindow,
    filename: String,
    data: String,
    remember_lab: Option<bool>,
) -> Result<Option<String>, String> {
    let bytes = file_bytes(&filename, &data)?;
    let app = window.app_handle().clone();
    on_main(window, move |mtm| {
        let panel = NSSavePanel::savePanel(mtm);
        panel.setNameFieldStringValue(&NSString::from_str(&filename));
        if panel.runModal() != NSModalResponseOK {
            return Ok(None);
        }
        let url = panel.URL().ok_or("No save destination was selected.")?;
        let path = PathBuf::from(url.path().ok_or("No save path was selected.")?.to_string());
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&filename)
            .to_owned();
        if !NSData::with_bytes(&bytes).writeToURL_atomically(&url, true) {
            return Err("The document could not be saved to that destination.".into());
        }
        if remember_lab == Some(true) {
            *app.state::<SavedLab>()
                .0
                .lock()
                .map_err(|error| error.to_string())? = Some(path);
        }
        Ok(Some(name))
    })
    .await
}

#[tauri::command]
pub fn overwrite_lab_document(
    saved_lab: tauri::State<'_, SavedLab>,
    filename: String,
    data: String,
) -> Result<(), String> {
    let bytes = file_bytes(&filename, &data)?;
    let destination = saved_lab.0.lock().map_err(|error| error.to_string())?;
    let path = destination
        .as_ref()
        .ok_or("Choose Save As to set a destination.")?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    if !NSData::with_bytes(&bytes).writeToURL_atomically(&url, true) {
        return Err("The document could not be saved to that destination.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn share_document(window: WebviewWindow, filename: String, data: String) -> Result<(), String> {
    let bytes = file_bytes(&filename, &data)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("kerotakis-share-{}-{nonce}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .map_err(|error| error.to_string())?;
    window
        .state::<SharedDocuments>()
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .push(directory.clone());
    let path = directory.join(filename);
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    window
        .with_webview(move |webview| {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            // Tauri supplies a WKWebView on the owning AppKit thread.
            let Some(view) = (unsafe { webview.inner().cast::<WKWebView>().as_ref() }) else {
                return;
            };
            let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
            let item: &AnyObject = &url;
            let items = NSArray::from_slice(&[item]);
            let picker = unsafe { NSSharingServicePicker::initWithItems(mtm.alloc(), &items) };
            let mut anchor = view.bounds();
            anchor.origin.x += anchor.size.width / 2.0;
            anchor.origin.y += anchor.size.height / 2.0;
            anchor.size.width = 1.0;
            anchor.size.height = 1.0;
            picker.showRelativeToRect_ofView_preferredEdge(anchor, view, NSRectEdge::MinY);
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn print_document(window: WebviewWindow) -> Result<(), String> {
    window
        .with_webview(|webview| {
            // Tauri supplies a WKWebView on the owning AppKit thread.
            if let Some(view) = unsafe { webview.inner().cast::<WKWebView>().as_ref() } {
                let operation =
                    unsafe { view.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo()) };
                operation.runOperation();
            }
        })
        .map_err(|error| error.to_string())
}
