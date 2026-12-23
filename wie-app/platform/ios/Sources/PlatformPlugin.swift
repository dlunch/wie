import AppTrackingTransparency
import GoogleMobileAds
import Tauri
import UIKit
import WebKit

class PlatformPlugin: Plugin {
    private var navigation: AdvertisingNavigation?

    @objc override func load(webview: WKWebView) {
        let navigation = AdvertisingNavigation(webview: webview)
        self.navigation = navigation
        webview.navigationDelegate = navigation
        webview.uiDelegate = navigation
        MobileAds.shared.register(webview)
        recommendUpdate(from: webview)
    }

    // The App Store has no in-app update API; its lookup service reports the version that is live in the store.
    private func recommendUpdate(from webview: WKWebView) {
        guard let bundleId = Bundle.main.bundleIdentifier,
              let installed = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String,
              let url = URL(string: "https://itunes.apple.com/lookup?bundleId=\(bundleId)&country=\(Locale.current.regionCode ?? "US")")
        else { return }
        URLSession.shared.dataTask(with: url) { data, _, _ in
            guard let data,
                  let app = (try? JSONDecoder().decode(AppStoreLookup.self, from: data))?.results.first,
                  app.version.compare(installed, options: .numeric) == .orderedDescending
            else { return }
            DispatchQueue.main.async {
                let korean = Locale.preferredLanguages.first?.hasPrefix("ko") == true
                let alert = UIAlertController(
                    title: korean ? "새 버전이 있습니다" : "A new version is available",
                    message: korean
                        ? "현재 버전에서는 일부 기능이 올바르게 작동하지 않을 수 있으니 업데이트를 권장합니다."
                        : "Some features may not work correctly in this version, so updating is recommended.",
                    preferredStyle: .alert
                )
                alert.addAction(UIAlertAction(title: korean ? "나중에" : "Later", style: .cancel))
                alert.addAction(UIAlertAction(title: korean ? "업데이트" : "Update", style: .default) { _ in
                    UIApplication.shared.open(app.trackViewUrl)
                })
                webview.window?.rootViewController?.present(alert, animated: true)
            }
        }.resume()
    }

    @objc func initializeAdvertising(_ invoke: Invoke) {
        // The frontend loads its advertising scripts once this resolves, so the user answers before anything is collected for tracking.
        Task { @MainActor in
            // The system shows the tracking prompt only while the app is active.
            if UIApplication.shared.applicationState != .active {
                for await _ in NotificationCenter.default.notifications(named: UIApplication.didBecomeActiveNotification) { break }
            }
            _ = await ATTrackingManager.requestTrackingAuthorization()
            invoke.resolve()
        }
    }
}

private struct AppStoreLookup: Decodable {
    struct App: Decodable {
        let version: String
        let trackViewUrl: URL
    }

    let results: [App]
}

private class AdvertisingNavigation: NSObject, WKNavigationDelegate, WKUIDelegate {
    private let navigationDelegate: WKNavigationDelegate?
    private let uiDelegate: WKUIDelegate?

    init(webview: WKWebView) {
        navigationDelegate = webview.navigationDelegate
        uiDelegate = webview.uiDelegate
        super.init()
    }

    override func responds(to selector: Selector!) -> Bool {
        super.responds(to: selector)
            || navigationDelegate?.responds(to: selector) == true
            || uiDelegate?.responds(to: selector) == true
    }

    override func forwardingTarget(for selector: Selector!) -> Any? {
        if navigationDelegate?.responds(to: selector) == true { return navigationDelegate }
        if uiDelegate?.responds(to: selector) == true { return uiDelegate }
        return super.forwardingTarget(for: selector)
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor action: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        if action.targetFrame?.isMainFrame == true,
           let currentHost = webView.url?.host,
           let url = action.request.url,
           url.host != currentHost {
            openExternal(url)
            decisionHandler(.cancel)
        } else if navigationDelegate?.webView?(webView, decidePolicyFor: action, decisionHandler: decisionHandler) == nil {
            decisionHandler(.allow)
        }
    }

    func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for action: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if action.targetFrame == nil, let url = action.request.url {
            openExternal(url)
            return nil
        }
        return uiDelegate?.webView?(
            webView, createWebViewWith: configuration, for: action, windowFeatures: windowFeatures
        )
    }

    private func openExternal(_ url: URL) {
        if url.scheme == "https" || url.scheme == "http" || url.scheme == "itms-apps" {
            UIApplication.shared.open(url)
        }
    }
}

@_cdecl("init_plugin_wie_platform")
func initPlugin() -> Plugin {
    PlatformPlugin()
}
