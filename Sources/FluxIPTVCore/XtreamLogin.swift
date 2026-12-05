import Foundation

/// Normalization shared by macOS and tvOS; no credentials are logged or persisted here.
public struct XtreamLogin: Equatable, Sendable {
    public let server: URL
    public let username: String
    public let password: String

    /// Accept a base URL or a provider URL with embedded query credentials.
    /// Explicit credentials take precedence; the password is never silently trimmed.
    public init(server raw: String, username: String = "", password: String = "") throws {
        var address = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !address.isEmpty else { throw IPTVError.invalidURL }
        // The protocol and its delimiter are read the way the page reads them: « http//hôte »
        // and « HTTP :/hôte » name the http address they mean (David, 5/12). Whitespace outside
        // of the protocol stays the slip of a keyboard that no address can hold.
        if let slip = address.range(of: #"^(?i)https?[\s;:/]+"#, options: .regularExpression) {
            let scheme = address.lowercased().hasPrefix("https") ? "https" : "http"
            var rest = address[slip.upperBound...]
            while let first = rest.first, first.isWhitespace { rest.removeFirst() }
            address = scheme + "://" + String(rest)
        } else if !address.contains("://") {
            address = "https://" + address
        }
        guard !address.contains(where: { $0.isWhitespace }) else { throw IPTVError.invalidURL }
        let validated = try IPTVURL.validated(address)
        guard var parts = URLComponents(url: validated, resolvingAgainstBaseURL: false) else { throw IPTVError.invalidURL }
        guard let host = parts.host?.lowercased(), host != "http", host != "https" else { throw IPTVError.invalidURL }
        let embedded = parts.queryItems ?? []
        func value(_ key: String) -> String? { embedded.first { $0.name.lowercased() == key }?.value }
        let user = username.trimmingCharacters(in: .whitespacesAndNewlines)
        self.username = user.isEmpty ? (value("username") ?? "") : user
        self.password = password.isEmpty ? (value("password") ?? "") : password
        guard !self.username.isEmpty, !self.password.isEmpty else { throw IPTVError.authenticationFailed }
        // Only recognized Xtream endpoint names are removed; retain proxy subpaths and ports.
        var path = parts.percentEncodedPath
        while path.hasSuffix("/") && !path.isEmpty { path.removeLast() }
        if ["get.php", "player_api.php", "xmltv.php"].contains(path.split(separator: "/").last?.lowercased() ?? "") {
            path = String(path[..<(path.lastIndex(of: "/") ?? path.startIndex)])
        }
        parts.percentEncodedPath = path
        parts.query = nil
        parts.fragment = nil
        guard let url = parts.url else { throw IPTVError.invalidURL }
        self.server = url
    }
}
