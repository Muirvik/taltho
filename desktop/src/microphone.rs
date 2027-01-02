// Native media permission filtering across desktop platforms.
// Never grant camera access anywhere, and never allow microphone or screen
// capture on login domains (such as Authelia), the local wizard, or any
// origin other than the configured Smidvi workspace.
use tauri::webview::{PermissionKind, PermissionResponse};

/// Decides a native WebView2 (Windows) or WKWebView (macOS) permission request.
///
/// Returning `PermissionResponse::Default` hands microphone and display-capture
/// requests on the configured workspace origin to the native platform prompt
/// (WebView2 permission dialog on Windows; WebKit prompt + macOS TCC on macOS).
/// Camera requests and non-workspace origins are always denied explicitly.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn decision(
    kind: PermissionKind,
    page_origin: Option<&str>,
    allowed_origin: Option<&str>,
) -> PermissionResponse {
    let on_workspace = matches!(
        (page_origin, allowed_origin),
        (Some(page), Some(allowed)) if !allowed.is_empty() && page == allowed
    );
    match kind {
        PermissionKind::Camera => PermissionResponse::Deny,
        PermissionKind::Microphone | PermissionKind::DisplayCapture => {
            if on_workspace {
                PermissionResponse::Default
            } else {
                PermissionResponse::Deny
            }
        }
        PermissionKind::Geolocation
        | PermissionKind::Midi
        | PermissionKind::Sensors
        | PermissionKind::MediaKeySystemAccess
        | PermissionKind::WindowManagement
        | PermissionKind::PointerLock
        | PermissionKind::FileSystemAccess => PermissionResponse::Deny,
        _ => PermissionResponse::Default,
    }
}

#[cfg(target_os = "linux")]
mod linux {
    // WebKitGTK needs MediaStream enabled and an explicit permission response.
    // Consent is local to this document. Never grant camera or login-page access.
    use crate::{AppState, config::t, origin_of};
    use gtk::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use tauri::{AppHandle, Manager};
    use webkit2gtk::{
        LoadEvent, PermissionRequestExt, SettingsExt, UserMediaPermissionRequest,
        UserMediaPermissionRequestExt, WebView, WebViewExt,
    };

    fn workspace(view: &WebView, app: &AppHandle) -> Option<String> {
        let origin = origin_of(&view.uri()?)?;
        let state = app.try_state::<AppState>()?;
        let inner = state.inner.lock().ok()?;
        (inner.allowed_origin.as_ref() == Some(&origin)).then_some(origin)
    }

    pub fn install(view: WebView, app: AppHandle) {
        configure(view, move |v| workspace(v, &app));
    }

    fn configure(view: WebView, permitted_origin: impl Fn(&WebView) -> Option<String> + 'static) {
        if let Some(settings) = WebViewExt::settings(&view) {
            settings.set_enable_media_stream(true);
            settings.set_enable_webaudio(true);
        }
        let approved = Rc::new(Cell::new(false));
        let epoch = Rc::new(Cell::new(0u64));
        let consent = approved.clone();
        let page = epoch.clone();
        view.connect_load_changed(move |_, event| {
            if event == LoadEvent::Started {
                consent.set(false);
                page.set(page.get().wrapping_add(1));
            }
        });
        view.connect_permission_request(move |view, request| {
            let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() else {
                return false;
            };
            if !media.is_for_audio_device() || media.is_for_video_device() {
                request.deny();
                return true;
            }
            let Some(origin) = permitted_origin(view) else {
                request.deny();
                return true;
            };
            if approved.get() {
                request.allow();
                return true;
            }
            let Some(parent) = view
                .toplevel()
                .and_then(|w| w.downcast::<gtk::Window>().ok())
            else {
                request.deny();
                return true;
            };
            let current = epoch.get();
            let dialog = gtk::MessageDialog::builder()
                .transient_for(&parent)
                .modal(true)
                .message_type(gtk::MessageType::Question)
                .buttons(gtk::ButtonsType::YesNo)
                .text(t(
                    "Microfoontoegang toestaan tot je deze pagina verlaat of herlaadt?",
                    "Allow microphone access until you leave or reload this page?",
                ))
                .secondary_text(&origin)
                .build();
            dialog.set_default_response(gtk::ResponseType::No);
            let yes = dialog.run() == gtk::ResponseType::Yes;
            dialog.close();
            if yes && epoch.get() == current && permitted_origin(view).as_ref() == Some(&origin) {
                approved.set(true);
                request.allow();
            } else {
                request.deny();
            }
            true
        });
    }
}

#[cfg(target_os = "linux")]
pub use linux::install;

#[cfg(test)]
mod tests {
    use super::decision;
    use tauri::webview::{PermissionKind, PermissionResponse};

    #[test]
    fn camera_is_always_denied() {
        assert_eq!(
            decision(
                PermissionKind::Camera,
                Some("https://smidvi.example.com"),
                Some("https://smidvi.example.com")
            ),
            PermissionResponse::Deny
        );
        assert_eq!(
            decision(
                PermissionKind::Camera,
                Some("https://auth.example.com"),
                Some("https://smidvi.example.com")
            ),
            PermissionResponse::Deny
        );
    }

    #[test]
    fn microphone_and_display_capture_require_matching_workspace_origin() {
        let workspace = Some("https://smidvi.example.com");
        for kind in [PermissionKind::Microphone, PermissionKind::DisplayCapture] {
            assert_eq!(
                decision(kind, workspace, workspace),
                PermissionResponse::Default
            );
            assert_eq!(
                decision(kind, Some("https://auth.example.com"), workspace),
                PermissionResponse::Deny
            );
            assert_eq!(
                decision(kind, Some("http://smidvi.example.com"), workspace),
                PermissionResponse::Deny
            );
            assert_eq!(
                decision(kind, Some("https://smidvi.example.com:8443"), workspace),
                PermissionResponse::Deny
            );
            assert_eq!(decision(kind, None, workspace), PermissionResponse::Deny);
            assert_eq!(decision(kind, workspace, None), PermissionResponse::Deny);
            assert_eq!(decision(kind, Some(""), Some("")), PermissionResponse::Deny);
        }
    }

    #[test]
    fn unused_hardware_and_fs_permissions_are_denied_while_clipboard_keeps_default() {
        let workspace = Some("https://smidvi.example.com");
        for kind in [
            PermissionKind::Geolocation,
            PermissionKind::Sensors,
            PermissionKind::Midi,
            PermissionKind::FileSystemAccess,
            PermissionKind::WindowManagement,
        ] {
            assert_eq!(
                decision(kind, workspace, workspace),
                PermissionResponse::Deny
            );
        }
        assert_eq!(
            decision(PermissionKind::ClipboardRead, workspace, workspace),
            PermissionResponse::Default
        );
        assert_eq!(
            decision(PermissionKind::Autoplay, workspace, workspace),
            PermissionResponse::Default
        );
    }
}
