import Foundation

/// The pages of a synopsis, as the full description of a fiche shows them:
/// cut between words, none longer than `length` characters and a space,
/// unless a single word is.
public enum SynopsisPages {
    public static func split(_ text: String, length: Int) -> [String] {
        var pages: [String] = [], current = ""
        for word in text.split(whereSeparator: { $0.isWhitespace }) {
            if current.count + word.count > length && !current.isEmpty { pages.append(current); current = "" }
            current += (current.isEmpty ? "" : " ") + String(word)
        }
        if !current.isEmpty { pages.append(current) }
        return pages.isEmpty ? [text] : pages
    }

    /// Pages measured by the renderer instead of an average character
    /// count. A narrow banner and a wide fiche do not hold the same words.
    /// Prefer a word boundary; split a single oversized word between
    /// characters so that a URL or a word without spaces cannot hide the
    /// rest of the synopsis. Every non-whitespace character is preserved.
    public static func fitting(_ text: String, fits: (String) -> Bool) -> [String] {
        let normalized = text.split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
        guard !normalized.isEmpty else { return [text] }
        let characters = Array(normalized)
        var pages: [String] = []
        var start = 0
        while start < characters.count {
            while start < characters.count, characters[start].isWhitespace { start += 1 }
            guard start < characters.count else { break }
            var low = start + 1, high = characters.count, lastFitting = start
            while low <= high {
                let end = low + (high - low) / 2
                if fits(String(characters[start..<end])) { lastFitting = end; low = end + 1 }
                else { high = end - 1 }
            }
            // Even if the caller supplies no room for a single character,
            // make progress and keep the text instead of looping forever.
            var end = max(start + 1, lastFitting)
            if end < characters.count, !characters[end].isWhitespace,
               let boundary = characters[start..<end].lastIndex(where: { $0.isWhitespace }), boundary > start {
                end = boundary
            }
            let page = String(characters[start..<end]).trimmingCharacters(in: .whitespacesAndNewlines)
            if !page.isEmpty { pages.append(page) }
            start = end
        }
        return pages.isEmpty ? [text] : pages
    }

    /// The pages, cut once for each text kept. The full description read
    /// them five times each time it was drawn, and once more for each press:
    /// cutting a synopsis of 1,500 characters took 140 µs on a Mac, six times
    /// for each page turned (bench of the 0.9.10).
    @MainActor public static func reading(_ text: String, length: Int) -> [String] {
        if let last = lastRead, last.length == length,
           last.text.utf8.count == text.utf8.count, last.text.utf8.elementsEqual(text.utf8) {
            return last.pages
        }
        let pages = split(text, length: length)
        lastRead = (text, length, pages)
        return pages
    }
    @MainActor private static var lastRead: (text: String, length: Int, pages: [String])?
}
