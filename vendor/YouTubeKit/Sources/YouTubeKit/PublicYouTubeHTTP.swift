import Foundation

/// Stateless transport. Login cookies, credentials, disk caches and foreign
/// redirects are never shared with the application or a browser session.
/// One serves the few requests of one trailer, over one connection, and
/// nothing of it stays once it is closed.
final class PublicYouTubeHTTP: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    static let limit = 12 * 1024 * 1024

    /// An answer on its way, by blocks: a page of a megabyte and a half read
    /// byte after byte kept a core of an old television busy for a second.
    private final class Load {
        var data = Data()
        var failure: PublicYouTubeError?
        let end: CheckedContinuation<Data, Error>
        init(end: CheckedContinuation<Data, Error>) { self.end = end }
    }
    /// What stops the request of a caller who no longer waits for it.
    private final class Stop: @unchecked Sendable {
        private let lock = NSLock()
        private var task: URLSessionTask?, stopped = false
        func hold(_ task: URLSessionTask) { if lock.withLock({ self.task = task; return stopped }) { task.cancel() } }
        func callAsFunction() { lock.withLock { stopped = true; return task }?.cancel() }
    }

    private let lock = NSLock()
    private var loads: [Int: Load] = [:]
    private var session: URLSession!

    /// - Parameter protocols: what answers in the place of the network, in the tests.
    init(protocols: [AnyClass]? = nil) {
        super.init()
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.httpShouldSetCookies = false
        configuration.timeoutIntervalForRequest = 8
        configuration.timeoutIntervalForResource = 12
        if let protocols { configuration.protocolClasses = protocols }
        session = URLSession(configuration: configuration, delegate: self, delegateQueue: nil)
    }
    /// A session keeps its delegate until then.
    func close() { session.invalidateAndCancel() }

    func data(for original: URLRequest) async throws -> Data {
        try Task.checkCancellation()
        guard let url = original.url, PublicYouTubePolicy.isRequestURL(url) else { throw PublicYouTubeError.invalidURL }
        var request = original
        request.timeoutInterval = 8
        request.cachePolicy = .reloadIgnoringLocalCacheData
        request.httpShouldHandleCookies = false
        request.setValue(nil, forHTTPHeaderField: "Authorization")
        request.setValue(nil, forHTTPHeaderField: "Cookie")
        let asked = request, stop = Stop()
        let data = try await withTaskCancellationHandler(operation: {
            try await withCheckedThrowingContinuation { end in
                let task = session.dataTask(with: asked)
                lock.withLock { loads[task.taskIdentifier] = Load(end: end) }
                stop.hold(task)
                task.resume()
            }
        }, onCancel: { stop() })
        try Task.checkCancellation()
        return data
    }

    // MARK: What comes

    private func refuse(_ task: URLSessionTask, _ failure: PublicYouTubeError) {
        lock.withLock { loads[task.taskIdentifier]?.failure = failure }
    }
    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let response = response as? HTTPURLResponse, let finalURL = response.url,
              PublicYouTubePolicy.isRequestURL(finalURL), (200..<300).contains(response.statusCode) else {
            refuse(dataTask, .network); completionHandler(.cancel); return
        }
        guard response.expectedContentLength <= Int64(Self.limit) else {
            refuse(dataTask, .invalidResponse); completionHandler(.cancel); return
        }
        completionHandler(.allow)
    }
    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        let fits = lock.withLock { () -> Bool in
            guard let load = loads[dataTask.taskIdentifier] else { return true }
            guard load.data.count + data.count <= Self.limit else { return false }
            load.data.append(data)
            return true
        }
        if !fits { refuse(dataTask, .invalidResponse); dataTask.cancel() }
    }
    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let load = lock.withLock({ loads.removeValue(forKey: task.taskIdentifier) }) else { return }
        if let failure = load.failure { load.end.resume(throwing: failure) }
        else if let error { load.end.resume(throwing: error) }
        else { load.end.resume(returning: load.data) }
    }

    // MARK: What is refused

    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        guard let url = request.url, PublicYouTubePolicy.isRequestURL(url),
              !["/signin", "/login", "/consent"].contains(url.path) else { completionHandler(nil); return }
        var clean = request
        clean.httpShouldHandleCookies = false
        clean.setValue(nil, forHTTPHeaderField: "Authorization")
        clean.setValue(nil, forHTTPHeaderField: "Cookie")
        completionHandler(clean)
    }
    func urlSession(_ session: URLSession, task: URLSessionTask, didReceive challenge: URLAuthenticationChallenge,
                    completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        // Permit normal TLS trust evaluation; never supply an account credential.
        completionHandler(challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust
                          ? .performDefaultHandling : .cancelAuthenticationChallenge, nil)
    }
}
