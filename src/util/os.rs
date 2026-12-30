use std::{collections::HashSet, path::PathBuf};

use accessibility::{AXUIElement, AXUIElementAttributes};
use accessibility_sys::{
    AXIsProcessTrustedWithOptions, AXUIElementCopyElementAtPosition, AXUIElementRef,
    kAXPopoverRole, kAXTrustedCheckOptionPrompt,
};
use core_foundation::{
    base::TCFType, boolean::CFBoolean, dictionary::CFDictionary, string::CFString,
};
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSString, NSURL};

use super::Frame;
use crate::ax_element::GetAttribute;

const ELECTRON_FRAMEWORKS: [&str; 7] = [
    "Electron Framework.framework", // Standard Electron (VS Code, Slack, Discord)
    "Google Chrome Framework.framework", // Google Chrome
    "Chromium Framework.framework", // Unbranded Chromium
    "Microsoft Edge Framework.framework", // Microsoft Edge
    "Brave Browser Framework.framework", // Brave Browser
    "libAvaloniaNative.dylib",      // HACK: Avalonia
    "QtGui.framework",              // HACK: Qt
];

fn check_is_electron_app(app: &Retained<NSRunningApplication>) -> Option<bool> {
    let boundle_path = PathBuf::from(app.bundleURL()?.path()?.to_string());
    let framwork_path = boundle_path.join("Contents").join("Frameworks");
    Some(
        ELECTRON_FRAMEWORKS
            .iter()
            .any(|framework| framwork_path.join(framework).exists()),
    )
}

/// System alert panels. They can be on screen without their app being frontmost,
/// so they are checked before the frontmost application.
const APPLE_ALARM_BUNDLE_IDS: [&str; 3] = [
    "com.apple.coreservices.uiagent",
    "com.apple.accessibility.universalAccessAuthWarn",
    "com.apple.CoreLocationAgent",
];

const APPLE_NOTIFICATION_CENTER_BUNDLE_ID: &str = "com.apple.notificationcenterui";

/// Electron process launches whose AX tree has been bootstrapped, remembered
/// across app switches so switching back does not wait again while a recycled
/// pid for a new process still does.
#[derive(Default)]
struct ElectronBootstrap(HashSet<(i32, i64)>);

impl ElectronBootstrap {
    /// Whether `(pid, launch_date)` still needs its one-time bootstrap,
    /// marking it as done.
    fn claim(&mut self, pid: i32, launch_date: i64) -> bool {
        self.0.insert((pid, launch_date))
    }
}

pub struct AppWindowInfo {
    pub window: AXUIElement,
    pub bundle_id: String,
    pid: i32,
    /// Milliseconds since epoch from `NSRunningApplication::launchDate`.
    launch_date: i64,
    pub is_electron: bool,
    pub frame: Frame,
    bootstrap: ElectronBootstrap,
}

impl AppWindowInfo {
    /// A sentinel covering every screen: the window is the *system-wide* element,
    /// not a real window. Callers must not act on it before [`Self::refresh`]
    /// has succeeded.
    pub fn default(screen_frame: Frame) -> Self {
        Self {
            window: AXUIElement::system_wide(),
            bundle_id: String::new(),
            pid: -1,
            launch_date: 0,
            is_electron: false,
            frame: screen_frame,
            bootstrap: ElectronBootstrap::default(),
        }
    }

    fn new_alarm_window(window: AXUIElement, frame: Frame, bundle_id: String) -> Self {
        Self {
            window,
            frame,
            is_electron: false,
            pid: -1,
            launch_date: 0,
            bundle_id,
            bootstrap: ElectronBootstrap::default(),
        }
    }

    /// Replace the snapshot while keeping the Electron bootstrap memory.
    fn apply_snapshot(&mut self, info: AppWindowInfo) {
        let bootstrap = std::mem::take(&mut self.bootstrap);
        *self = AppWindowInfo { bootstrap, ..info };
    }

    /// Refresh from the focused window. Returns `false` when no window could be
    /// determined, leaving `self` untouched.
    pub(crate) fn refresh(&mut self, screen_frame: Frame) -> bool {
        let Some(info) = get_focused_window(screen_frame) else {
            return false;
        };
        self.apply_snapshot(info);
        true
    }

    fn needs_bootstrap(&self) -> bool {
        self.is_electron && !self.bootstrap.0.contains(&(self.pid, self.launch_date))
    }

    /// Wait for an Electron app's accessibility tree to appear the first time
    /// its process is traversed.
    pub(crate) fn bootstrap(&mut self, wait_ms: u64) {
        if self.needs_bootstrap() {
            self.bootstrap.claim(self.pid, self.launch_date);
            // HACK: need this to bootstrap UI tree generation for some electron apps, e.g. Discord
            let _ = AXUIElement::application(self.pid).role();
            std::thread::sleep(std::time::Duration::from_millis(wait_ms));
        }
    }
}

fn get_system_alarm_window(screen_frame: Frame) -> Option<AppWindowInfo> {
    APPLE_ALARM_BUNDLE_IDS
        .iter()
        .find_map(|bundle_id| {
            AXUIElement::application_with_bundle(bundle_id)
                .and_then(|app| {
                    let element = app.focused_window()?;
                    let frame = element.get_frame(screen_frame);
                    Ok(AppWindowInfo::new_alarm_window(
                        element,
                        frame,
                        bundle_id.to_string(),
                    ))
                })
                .ok()
        })
        .or_else(|| {
            let app =
                AXUIElement::application_with_bundle(APPLE_NOTIFICATION_CENTER_BUNDLE_ID).ok()?;
            // Notification banners are not focused, so we need to get the first window
            let windows = app.windows().ok()?;
            let first_win = windows.iter().next().as_deref().cloned()?;
            let frame = first_win.get_frame(screen_frame);
            Some(AppWindowInfo::new_alarm_window(
                first_win,
                frame,
                APPLE_NOTIFICATION_CENTER_BUNDLE_ID.to_string(),
            ))
        })
}

/// The focused window and the app it belongs to.
///
/// Precedence is deliberate: system alert panel, then popover (e.g. the Apple
/// Music search field), then focused window.
fn get_focused_window(screen_frame: Frame) -> Option<AppWindowInfo> {
    // NOTE: prioritize system alarms
    if let Some(res) = get_system_alarm_window(screen_frame) {
        return Some(res);
    }

    let workspace = NSWorkspace::sharedWorkspace();
    let app = workspace.frontmostApplication()?;
    let bundle_id = app
        .bundleIdentifier()
        .map(|s| s.to_string())
        .unwrap_or_default();
    log::trace!("Focused app bundle id: {:?}", bundle_id);

    let pid = app.processIdentifier();
    let launch_date = app
        .launchDate()
        .map_or(0, |d| (d.timeIntervalSince1970() * 1000.0) as i64);
    let is_electron = check_is_electron_app(&app).unwrap_or_default();
    let app_element = AXUIElement::application(pid);

    // NOTE: prioritize popover windows, e.g. Apple Music search
    let popover = app_element.windows().ok().and_then(|wins| {
        wins.iter()
            .find(|w| w.role().is_ok_and(|r| r == kAXPopoverRole))
            .map(|w| w.clone())
    });
    let window = popover
        .or_else(|| app_element.focused_window().ok())
        .unwrap_or(app_element);
    let frame = window.get_frame(screen_frame);

    Some(AppWindowInfo {
        window,
        pid,
        launch_date,
        is_electron,
        bundle_id,
        frame,
        bootstrap: ElectronBootstrap::default(),
    })
}

/// Open the app with `bundle_id`, or bring it to the front when it is already
/// running.
///
/// Only the request is synchronous: the workspace launches and activates the
/// app on its own schedule, so the frontmost app may still be the previous one
/// when this returns.
pub fn open_app(bundle_id: &str) -> Result<(), String> {
    let workspace = NSWorkspace::sharedWorkspace();
    let app_url = workspace
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))
        .ok_or_else(|| format!("No app with bundle id `{bundle_id}`"))?;

    let configuration = NSWorkspaceOpenConfiguration::new();
    configuration.setActivates(true);
    workspace.openApplicationAtURL_configuration_completionHandler(&app_url, &configuration, None);
    Ok(())
}

/// Normalise text into a URL, or `None` when it does not look like one. Bare
/// hosts (`example.com`, `localhost:3000`) get `https://`; a scheme (`//` after
/// it, or `mailto`/`tel`/`sms`) is kept as written.
fn normalize_url(text: &str) -> Option<String> {
    let text = text.trim();
    if text.split_whitespace().count() != 1 {
        return None;
    }
    let (head, rest) = text.split_once(':').unwrap_or((text, ""));
    if rest.starts_with("//") || matches!(head, "mailto" | "tel" | "sms") {
        return Some(text.into());
    }
    let host = head.split(['/', '?', '#']).next()?;
    (!host.contains('@')
        && (host == "localhost" || host.contains('.') && host.trim_matches('.') == host))
        .then(|| format!("https://{text}"))
}

/// Open `text` as a URL with the system's default handler. Bare hosts get
/// `https://`; anything that does not look like a URL is rejected.
pub fn open_url(text: &str) -> Result<(), String> {
    let url = normalize_url(text).ok_or_else(|| format!("Not a URL `{text}`"))?;
    let ns_url = NSURL::URLWithString(&NSString::from_str(&url))
        .ok_or_else(|| format!("Invalid URL `{url}`"))?;
    NSWorkspace::sharedWorkspace()
        .openURL(&ns_url)
        .then_some(())
        .ok_or_else(|| format!("No app can open `{url}`"))
}

/// Where the pointer is, in AX coordinates.
///
/// Global display coordinates are already that system: top-left origin, with the
/// other displays placed relative to the main one, negative coordinates and all.
pub fn pointer_position() -> Option<(f64, f64)> {
    let event = objc2_core_graphics::CGEvent::new(None)?;
    let loc = objc2_core_graphics::CGEvent::location(Some(&event));
    Some((loc.x, loc.y))
}

/// Move the pointer to `(x, y)` in AX coordinates, returning whether it moved.
pub fn move_pointer(x: f64, y: f64) -> bool {
    monio::mouse_move(x, y)
        .inspect_err(|e| log::error!("Failed to move pointer to ({x}, {y}): {e}"))
        .is_ok()
}

/// Prompts the user for permission when it has not been granted yet.
pub fn check_accessibility_permissions() -> bool {
    unsafe {
        // Borrowed, not owned: the constant belongs to the framework.
        let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef())
    }
}

/// # Safety
/// `base` must be a valid, non-null [`AXUIElementRef`].
pub unsafe fn element_at_point(base: AXUIElementRef, x: f64, y: f64) -> Option<AXUIElement> {
    let mut target: AXUIElementRef = std::ptr::null_mut();
    unsafe {
        AXUIElementCopyElementAtPosition(base, x as f32, y as f32, &mut target);
        if target.is_null() {
            return None;
        }

        Some(AXUIElement::wrap_under_create_rule(target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn window_info(pid: i32, launch_date: i64, is_electron: bool) -> AppWindowInfo {
        AppWindowInfo {
            window: AXUIElement::system_wide(),
            bundle_id: format!("app.{pid}"),
            pid,
            launch_date,
            is_electron,
            frame: Frame::default(),
            bootstrap: ElectronBootstrap::default(),
        }
    }

    #[test]
    fn claim_only_accepts_a_launch_once() {
        let mut done = ElectronBootstrap::default();
        assert!(done.claim(7, 1000));
        assert!(!done.claim(7, 1000));
        assert!(done.claim(8, 1000));
        assert!(!done.claim(7, 1000));
        assert!(!done.claim(8, 1000));
        // A recycled pid for a newer process gets its own bootstrap.
        assert!(done.claim(7, 2000));
    }

    #[test]
    fn electron_wait_runs_once_per_process() {
        let mut info = window_info(4242, 1000, true);
        assert!(info.needs_bootstrap());
        // A zero wait keeps the test deterministic while still exercising the
        // real bootstrap path (the AX role query on a nonexistent pid is a no-op).
        info.bootstrap(0);
        assert!(!info.needs_bootstrap());
        info.bootstrap(0);
        assert_eq!(info.bootstrap.0.len(), 1);
    }

    #[test]
    fn refreshing_does_not_bootstrap_and_remembers_initialized_apps() {
        let mut info = window_info(4242, 1000, true);
        info.bootstrap(0);

        // Menu drawing only refreshes the snapshot; it must not trigger the
        // wait, so a freshly switched-to Electron app still needs one.
        info.apply_snapshot(window_info(4343, 2000, true));
        assert!(info.needs_bootstrap());
        info.bootstrap(0);
        assert!(!info.needs_bootstrap());

        // Switching back to the first app does not wait a second time.
        info.apply_snapshot(window_info(4242, 1000, true));
        assert!(!info.needs_bootstrap());
        assert_eq!(info.bootstrap.0.len(), 2);
    }

    #[test]
    fn recycled_pid_for_a_new_process_waits_again() {
        let mut info = window_info(4242, 1000, true);
        info.bootstrap(0);

        info.apply_snapshot(window_info(4242, 2000, true));
        assert!(info.needs_bootstrap());
        info.bootstrap(0);
        assert!(!info.needs_bootstrap());
        assert_eq!(info.bootstrap.0.len(), 2);

        // The earlier process is still remembered if it reappears.
        info.apply_snapshot(window_info(4242, 1000, true));
        assert!(!info.needs_bootstrap());
    }

    #[rstest]
    #[case::same_process(4242, 1000, false)]
    #[case::one_millisecond_apart(4242, 1001, true)]
    #[case::different_pid_same_instant(4343, 1000, true)]
    fn bootstrap_identity_distinguishes_launches(
        #[case] pid: i32,
        #[case] launch_date: i64,
        #[case] expected_wait: bool,
    ) {
        let mut info = window_info(4242, 1000, true);
        info.bootstrap(0);

        info.apply_snapshot(window_info(pid, launch_date, true));
        assert_eq!(info.needs_bootstrap(), expected_wait);
        info.bootstrap(0);
        assert_eq!(info.bootstrap.0.len(), usize::from(expected_wait) + 1);
    }

    #[test]
    fn intervening_non_electron_app_does_not_claim_the_recycled_pid() {
        let mut info = window_info(4242, 1000, true);
        info.bootstrap(0);

        info.apply_snapshot(window_info(4242, 1500, false));
        assert!(!info.needs_bootstrap());
        info.bootstrap(0);
        assert_eq!(info.bootstrap.0.len(), 1);

        // An Electron app launched later on that same pid still gets its wait.
        info.apply_snapshot(window_info(4242, 1500, true));
        assert!(info.needs_bootstrap());
    }

    #[test]
    fn non_electron_apps_never_wait() {
        let mut info = window_info(4242, 1000, false);
        assert!(!info.needs_bootstrap());
        info.bootstrap(0);
        assert!(info.bootstrap.0.is_empty());
    }

    #[rstest]
    #[case::https("https://example.com", Some("https://example.com"))]
    #[case::http("http://example.com/a?b=c", Some("http://example.com/a?b=c"))]
    #[case::padded("  https://example.com  ", Some("https://example.com"))]
    #[case::mailto("mailto:someone@example.com", Some("mailto:someone@example.com"))]
    #[case::custom_scheme(
        "shortcuts://run-shortcut?name=Foo",
        Some("shortcuts://run-shortcut?name=Foo")
    )]
    #[case::bare_domain("example.com", Some("https://example.com"))]
    #[case::bare_domain_path("www.example.com/path?x=1", Some("https://www.example.com/path?x=1"))]
    #[case::bare_domain_port("example.com:8080/x", Some("https://example.com:8080/x"))]
    #[case::localhost("localhost:3000", Some("https://localhost:3000"))]
    #[case::sentence("hello world", None)]
    #[case::single_word("hello", None)]
    #[case::empty("", None)]
    #[case::blank("   ", None)]
    #[case::leading_dot(".com", None)]
    #[case::trailing_dot("example.com.", None)]
    #[case::email("someone@example.com", None)]
    fn normalizes_text_into_a_url(#[case] text: &str, #[case] expected: Option<&str>) {
        assert_eq!(normalize_url(text).as_deref(), expected, "text {text:?}");
    }
}
