import Foundation
import SwiftUI

enum TrailerWebEvent: Equatable {
    case ready, playing, paused, buffering, ended, blocked
    case failed(String)
}

struct TrailerWebCommand: Equatable {
    enum Action: Equatable { case play, pause }
    let action: Action
    let token = UUID()
}

/// The official YouTube player, created only once the full-screen trailer
/// is visible. Its own controls, branding and links remain unobscured.
/// Apple TV has no WebKit player; its trailers use native video URLs.
struct YouTubeTrailerView: View {
    let trailer: YouTubeTrailer
    let command: TrailerWebCommand?
    let event: (TrailerWebEvent) -> Void

    var body: some View {
        #if !os(tvOS) && canImport(WebKit)
        YouTubeTrailerSurface(trailer: trailer, command: command, event: event)
            .accessibilityIdentifier("youtube-trailer-player")
        #else
        Color.black.onAppear { event(.failed("Cette bande-annonce YouTube ne peut pas être lue sur cet appareil.")) }
        #endif
    }
}

#if !os(tvOS) && canImport(WebKit)
@preconcurrency import WebKit

#if os(macOS)
private struct YouTubeTrailerSurface: NSViewRepresentable {
    let trailer: YouTubeTrailer
    let command: TrailerWebCommand?
    let event: (TrailerWebEvent) -> Void

    func makeCoordinator() -> YouTubeTrailerCoordinator { YouTubeTrailerCoordinator() }
    func makeNSView(context: Context) -> WKWebView {
        context.coordinator.makeWebView(trailer: trailer, command: command, event: event)
    }
    func updateNSView(_ view: WKWebView, context: Context) {
        context.coordinator.update(trailer: trailer, command: command, event: event)
    }
    static func dismantleNSView(_ view: WKWebView, coordinator: YouTubeTrailerCoordinator) { coordinator.stop() }
}
#else
private struct YouTubeTrailerSurface: UIViewRepresentable {
    let trailer: YouTubeTrailer
    let command: TrailerWebCommand?
    let event: (TrailerWebEvent) -> Void

    func makeCoordinator() -> YouTubeTrailerCoordinator { YouTubeTrailerCoordinator() }
    func makeUIView(context: Context) -> WKWebView {
        context.coordinator.makeWebView(trailer: trailer, command: command, event: event)
    }
    func updateUIView(_ view: WKWebView, context: Context) {
        context.coordinator.update(trailer: trailer, command: command, event: event)
    }
    static func dismantleUIView(_ view: WKWebView, coordinator: YouTubeTrailerCoordinator) { coordinator.stop() }
}
#endif

/// The page survives ordinary SwiftUI updates. A generation belongs to one
/// video, so a late event or JavaScript completion cannot change its successor.
@MainActor final class YouTubeTrailerCoordinator: NSObject, WKNavigationDelegate, WKUIDelegate {
    private static let handlerName = "fluxTrailer"
    private weak var webView: WKWebView?
    private var currentVideoID: String?
    private var sessionID = UUID().uuidString
    private var currentNavigation: WKNavigation?
    private var active = false
    private var ready = false
    private var lastCommandToken: UUID?
    private var requestedAction: TrailerWebCommand.Action = .play
    private var event: (TrailerWebEvent) -> Void = { _ in }

    #if FLUX_YOUTUBE_TRAILER_TESTING
    /// The native smoke test supplies the IFrame API locally. Production
    /// builds always use the official script.
    var testingScriptURL: URL?
    private(set) var pageLoads = 0
    var testingSessionID: String { sessionID }
    #endif

    static var appOrigin: URL {
        let bundle = (Bundle.main.bundleIdentifier ?? "com.m4d135.FluxIPTV").lowercased()
        let safe = !bundle.isEmpty && bundle.utf8.allSatisfy {
            (97...122).contains($0) || (48...57).contains($0) || $0 == 45 || $0 == 46
        }
        return URL(string: "https://" + (safe ? bundle : "com.m4d135.fluxiptv"))!
    }

    func makeWebView(trailer: YouTubeTrailer, command: TrailerWebCommand?,
                     event: @escaping (TrailerWebEvent) -> Void) -> WKWebView {
        stop()
        let configuration = WKWebViewConfiguration()
        // Autoplay can still be refused by the service/browser. That is
        // reported through onAutoplayBlocked instead of pretending to play.
        configuration.mediaTypesRequiringUserActionForPlayback = []
        #if os(iOS)
        configuration.allowsInlineMediaPlayback = true
        #endif
        configuration.userContentController.add(WeakTrailerScriptHandler(owner: self), name: Self.handlerName)
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = self
        view.uiDelegate = self
        view.allowsBackForwardNavigationGestures = false
        view.underPageBackgroundColor = .black
        #if os(iOS)
        view.isOpaque = true
        view.scrollView.isScrollEnabled = false
        #endif
        webView = view
        active = true
        update(trailer: trailer, command: command, event: event)
        return view
    }

    func update(trailer: YouTubeTrailer, command: TrailerWebCommand?,
                event: @escaping (TrailerWebEvent) -> Void) {
        guard active, let view = webView else { return }
        self.event = event
        if currentVideoID != trailer.videoID {
            view.pauseAllMediaPlayback(completionHandler: nil)
            view.stopLoading()
            sessionID = UUID().uuidString
            currentVideoID = trailer.videoID
            currentNavigation = nil
            ready = false
            lastCommandToken = nil
            requestedAction = command?.action ?? .play
            var scriptURL = URL(string: "https://www.youtube.com/iframe_api")!
            #if FLUX_YOUTUBE_TRAILER_TESTING
            if let testingScriptURL { scriptURL = testingScriptURL }
            pageLoads += 1
            #endif
            // A local HTML wrapper must identify its app as HTTP Referer.
            // https://developers.google.com/youtube/terms/required-minimum-functionality
            currentNavigation = view.loadHTMLString(Self.html(trailer: trailer, sessionID: sessionID,
                                                             origin: Self.appOrigin, scriptURL: scriptURL),
                                                    baseURL: Self.appOrigin)
        }
        if let command, command.token != lastCommandToken {
            lastCommandToken = command.token
            requestedAction = command.action
            if ready { send(command.action) }
        }
    }

    func stop() {
        active = false
        ready = false
        currentVideoID = nil
        sessionID = UUID().uuidString
        currentNavigation = nil
        lastCommandToken = nil
        requestedAction = .play
        event = { _ in }
        guard let view = webView else { return }
        webView = nil
        view.pauseAllMediaPlayback(completionHandler: nil)
        view.evaluateJavaScript("window.fluxTrailerDestroy && window.fluxTrailerDestroy();", completionHandler: nil)
        view.stopLoading()
        view.navigationDelegate = nil
        view.uiDelegate = nil
        view.configuration.userContentController.removeScriptMessageHandler(forName: Self.handlerName)
        // Replacing the document also releases the IFrame, its audio and
        // its network requests when dismantling happens during loading.
        view.loadHTMLString("<!doctype html><html><body></body></html>", baseURL: nil)
    }

    fileprivate func receive(_ message: WKScriptMessage) {
        guard active, message.frameInfo.isMainFrame, message.webView === webView,
              let payload = message.body as? [String: Any],
              payload["session"] as? String == sessionID,
              let name = payload["event"] as? String else { return }
        switch name {
        case "ready":
            guard !ready else { return }
            ready = true
            let session = sessionID
            event(.ready)
            if active, sessionID == session { send(requestedAction) }
        case "state":
            switch (payload["code"] as? NSNumber)?.intValue {
            case 0: event(.ended)
            case 1: event(.playing)
            case 2: event(.paused)
            case 3: event(.buffering)
            default: break // unstarted/cued are not evidence of playback
            }
        case "blocked": event(.blocked)
        case "error": event(.failed(Self.failureMessage((payload["code"] as? NSNumber)?.intValue)))
        case "script-error": event(.failed("Le lecteur YouTube n’a pas pu être chargé. Vérifiez la connexion puis réessayez."))
        default: break
        }
    }

    private func send(_ action: TrailerWebCommand.Action) {
        guard active, ready, let view = webView else { return }
        let session = sessionID
        let verb = action == .play ? "play" : "pause"
        view.evaluateJavaScript("window.fluxTrailerCommand('\(verb)', '\(session)');") { [weak self, weak view] _, error in
            guard let self, let view, self.active, self.sessionID == session, self.webView === view,
                  error != nil else { return }
            self.event(.failed("La commande du lecteur YouTube n’a pas abouti. Réessayez la bande-annonce."))
        }
    }

    private static func failureMessage(_ code: Int?) -> String {
        switch code {
        case 2: "Le lien de cette bande-annonce YouTube est invalide."
        case 5: "YouTube ne peut pas lire cette bande-annonce dans le lecteur intégré."
        case 100: "Cette bande-annonce YouTube est privée ou n’est plus disponible."
        case 101, 150: "L’auteur de cette bande-annonce n’autorise pas sa lecture dans une application."
        case 153: "YouTube n’a pas reconnu cette application. Réessayez la bande-annonce."
        default: "YouTube n’a pas pu lire cette bande-annonce. Réessayez dans un instant."
        }
    }

    func webView(_ view: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        reportNavigationFailure(view, navigation: navigation, error: error)
    }
    func webView(_ view: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        reportNavigationFailure(view, navigation: navigation, error: error)
    }
    private func reportNavigationFailure(_ view: WKWebView, navigation: WKNavigation?, error: Error) {
        guard active, view === webView, navigation === currentNavigation,
              (error as NSError).code != NSURLErrorCancelled else { return }
        event(.failed("Le lecteur YouTube n’a pas pu se connecter. Vérifiez la connexion puis réessayez."))
    }
    func webViewWebContentProcessDidTerminate(_ view: WKWebView) {
        guard active, view === webView else { return }
        ready = false
        event(.failed("Le lecteur YouTube s’est arrêté. Relancez la bande-annonce."))
    }

    /// Official player links that ask for another window keep working in
    /// the system browser; this does not replace the embedded player.
    func webView(_ view: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        guard active, view === webView, navigationAction.targetFrame == nil,
              let url = navigationAction.request.url,
              ["https", "http"].contains(url.scheme?.lowercased() ?? "") else { return nil }
        #if os(macOS)
        NSWorkspace.shared.open(url)
        #else
        UIApplication.shared.open(url)
        #endif
        return nil
    }

    static func html(trailer: YouTubeTrailer, sessionID: String, origin: URL, scriptURL: URL) -> String {
        let parameters = ["video": trailer.videoID, "session": sessionID,
                          "origin": origin.absoluteString, "script": scriptURL.absoluteString]
        // These four strings are JSON values; neither a URL nor a title
        // is concatenated into executable JavaScript.
        guard let data = try? JSONSerialization.data(withJSONObject: parameters),
              let json = String(data: data, encoding: .utf8) else { return "" }
        let safeJSON = json.replacingOccurrences(of: "<", with: "\\u003c")
        return """
        <!doctype html>
        <html lang="fr"><head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <meta name="referrer" content="strict-origin-when-cross-origin">
        <style>html,body,#player{width:100%;height:100%;margin:0;padding:0;background:#000;overflow:hidden}iframe{display:block;border:0}</style>
        </head><body><div id="player"></div><script>
        (function () {
          'use strict';
          const config = \(safeJSON);
          let player = null, disposed = false, playerReady = false;
          function report(event, code) {
            if (disposed) return;
            window.webkit.messageHandlers.fluxTrailer.postMessage({session:config.session,event:event,code:code == null ? null : code});
          }
          window.fluxTrailerCommand = function (action, session) {
            if (disposed || session !== config.session || !playerReady || !player) return false;
            if (action === 'play') player.playVideo();
            else if (action === 'pause') player.pauseVideo();
            else return false;
            return true;
          };
          window.fluxTrailerDestroy = function () {
            disposed = true;
            playerReady = false;
            if (player) {
              try { player.stopVideo(); } catch (_) {}
              try { player.destroy(); } catch (_) {}
              player = null;
            }
          };
          window.onYouTubeIframeAPIReady = function () {
            if (disposed) return;
            try {
              player = new YT.Player('player', {
                width:'100%', height:'100%', videoId:config.video,
                playerVars:{autoplay:0, controls:1, playsinline:1, enablejsapi:1, origin:config.origin},
                events:{
                  onReady:function () { playerReady = true; report('ready'); },
                  onStateChange:function (event) { report('state', event.data); },
                  onAutoplayBlocked:function () { report('blocked'); },
                  onError:function (event) { report('error', event.data); }
                }
              });
            } catch (_) { report('script-error'); }
          };
          const script = document.createElement('script');
          script.src = config.script;
          script.onerror = function () { report('script-error'); };
          document.head.appendChild(script);
        })();
        </script></body></html>
        """
    }
}

/// WebKit retains its message handler; the handler must not retain the
/// coordinator or the surrounding SwiftUI screen in return.
@MainActor private final class WeakTrailerScriptHandler: NSObject, WKScriptMessageHandler {
    weak var owner: YouTubeTrailerCoordinator?
    init(owner: YouTubeTrailerCoordinator) { self.owner = owner }
    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        owner?.receive(message)
    }
}
#endif
