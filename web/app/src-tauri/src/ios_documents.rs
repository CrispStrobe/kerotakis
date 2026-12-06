use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::MainThreadMarker;
use objc2_foundation::{NSArray, NSError, NSSet, NSString, NSURL};
use objc2_ui_kit::{
    UIActivityType, UIActivityViewController, UIApplication, UIOpenURLContext,
    UIPopoverArrowDirection, UIPrintInteractionController, UIScene, UISceneConnectionOptions,
    UIView, UIViewController, UIWindowScene,
};
use tauri::{webview::PlatformWebview, AppHandle, Manager, WebviewWindow};

pub fn show_bench_in_document_scene(
    app: &AppHandle,
    requested_scene: &UIScene,
    options: &UISceneConnectionOptions,
) {
    // UIKit can supply nil even though the generated binding declares a set.
    let contexts: Option<Retained<NSSet<UIOpenURLContext>>> =
        unsafe { objc2::msg_send![options, URLContexts] };
    let is_lab_document = contexts.is_some_and(|contexts| {
        contexts.iter().any(|context| {
            let url = context.URL();
            url.isFileURL()
                && url.pathExtension().is_some_and(|extension| {
                    super::is_lab_document_extension(&extension.to_string())
                })
        })
    });
    if !is_lab_document {
        return;
    }
    let requested_session = requested_scene.session().persistentIdentifier().to_string();
    let Some(bench) = app.get_webview_window("main") else {
        return;
    };
    let _ = bench.with_webview(move |webview| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        // Tauri supplies this borrowed view on its UIKit thread.
        let Some(view) = (unsafe { webview.inner().cast::<UIView>().as_ref() }) else {
            return;
        };
        let Some(window) = view.window() else {
            return;
        };
        let application = UIApplication::sharedApplication(mtm);
        let active_scenes = application.connectedScenes();
        let Some(scene) = active_scenes
            .iter()
            .find(|scene| scene.session().persistentIdentifier().to_string() == requested_session)
        else {
            return;
        };
        let Some(scene) = scene.downcast_ref::<UIWindowScene>() else {
            return;
        };
        let previous_scene = window.windowScene();
        window.setWindowScene(Some(scene));
        window.makeKeyAndVisible();
        if let Some(previous_scene) = previous_scene.filter(|previous| &**previous != scene) {
            application.requestSceneSessionDestruction_options_errorHandler(
                &previous_scene.session(),
                None,
                None,
            );
        }
    });
}

struct SharedFile(PathBuf);

impl Drop for SharedFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn on_webview(
    window: WebviewWindow,
    operation: impl FnOnce(PlatformWebview) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (sender, receiver) = std::sync::mpsc::channel();
        window
            .with_webview(move |webview| {
                let _ = sender.send(operation(webview));
            })
            .map_err(|error| error.to_string())?;
        receiver.recv().map_err(|error| error.to_string())?
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn share_document(
    window: WebviewWindow,
    filename: String,
    data: String,
) -> Result<(), String> {
    let path = Path::new(&filename);
    if !matches!(
        (path.components().next(), path.components().nth(1)),
        (Some(Component::Normal(_)), None)
    ) || filename.len() > 200
        || data.len() > 24 * 1024 * 1024
    {
        return Err("Invalid shared file name or size.".into());
    }
    let bytes = super::base64_decode(&data)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "kerotakis-share-{}-{timestamp}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).map_err(|error| error.to_string())?;
    let temporary = SharedFile(dir);
    let path = temporary.0.join(filename);
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    on_webview(window, move |webview| {
        let mtm = MainThreadMarker::new().ok_or("Share requires the UIKit main thread.")?;
        // Tauri supplies this borrowed controller on its owning UIKit thread.
        let controller = unsafe {
            webview
                .view_controller()
                .cast::<UIViewController>()
                .as_ref()
        }
        .ok_or("No window to present the share sheet.")?;
        let view = controller
            .view()
            .ok_or("No view to anchor the share sheet.")?;
        if controller.presentedViewController().is_some() {
            return Err("Close the current system dialog before sharing.".into());
        }

        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let item: &AnyObject = &url;
        let items = NSArray::from_slice(&[item]);
        // The array holds a file URL, a supported activity item.
        let share = unsafe {
            UIActivityViewController::initWithActivityItems_applicationActivities(
                mtm.alloc(),
                &items,
                None,
            )
        };
        if let Some(popover) = share.popoverPresentationController() {
            let mut anchor = view.bounds();
            anchor.origin.x += anchor.size.width / 2.0;
            anchor.origin.y += anchor.size.height / 2.0;
            anchor.size.width = 1.0;
            anchor.size.height = 1.0;
            popover.setSourceView(Some(&view));
            popover.setSourceRect(anchor);
            popover.setPermittedArrowDirections(UIPopoverArrowDirection::empty());
        }
        let cleanup = RcBlock::new(
            move |_: *mut UIActivityType, _: Bool, _: *mut NSArray, _: *mut NSError| {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_dir(&temporary.0);
            },
        );
        // UIKit copies the block, keeping the temporary file alive until dismissal.
        unsafe { share.setCompletionWithItemsHandler(RcBlock::as_ptr(&cleanup)) };
        controller.presentViewController_animated_completion(&share, true, None);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn print_document(window: WebviewWindow) -> Result<(), String> {
    on_webview(window, |webview| {
        let mtm = MainThreadMarker::new().ok_or("Print requires the UIKit main thread.")?;
        // WKWebView is a UIView. Tauri owns it for the duration of this callback.
        let view =
            unsafe { webview.inner().cast::<UIView>().as_ref() }.ok_or("No view to print.")?;
        let printer = UIPrintInteractionController::sharedPrintController(mtm);
        let formatter = view.viewPrintFormatter();
        printer.setPrintFormatter(Some(&formatter));
        let mut anchor = view.bounds();
        anchor.origin.x += anchor.size.width / 2.0;
        anchor.origin.y += anchor.size.height / 2.0;
        anchor.size.width = 1.0;
        anchor.size.height = 1.0;
        // A null completion is permitted. UIKit owns the presentation.
        let shown = unsafe {
            printer.presentFromRect_inView_animated_completionHandler(
                anchor,
                view,
                true,
                std::ptr::null_mut(),
            )
        };
        // UIKit uses a full-screen sheet on devices without popover printing.
        if shown || unsafe { printer.presentAnimated_completionHandler(true, std::ptr::null_mut()) }
        {
            Ok(())
        } else {
            Err("The print sheet could not open.".into())
        }
    })
    .await
}
