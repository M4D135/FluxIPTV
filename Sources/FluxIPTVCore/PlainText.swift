import Foundation

/// The folding that the system does of a text, for the letters that nearly all
/// titles are made of. A list of ninety thousand titles is read at each launch
/// to tell which ones are the same work: asked title by title, the tables of
/// the system were most of what that launch cost. What is not in this table is
/// left to the system, for the same answer.
enum PlainText {
    static let posix = Locale(identifier: "en_US_POSIX")
    static func system(_ value: String) -> String {
        value.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: posix)
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    /// What a letter beyond ASCII becomes, and whether it is part of a word.
    struct Letter { let folded: [UInt8], isWord: Bool }
    /// The letters of Latin scripts, from U+00A1 to U+024F, and the signs of
    /// punctuation from U+2010 to U+2027. None of them joins its neighbours:
    /// a title made of them and of ASCII is read scalar by scalar.
    private static let latin: [Letter?] = table(0xA1...0x24F)
    private static let signs: [Letter?] = table(0x2010...0x2027)
    private static func table(_ range: ClosedRange<UInt32>) -> [Letter?] {
        range.map { value in
            guard let scalar = Unicode.Scalar(value), value != 0xAD, !scalar.properties.isWhitespace,
                  !scalar.properties.isGraphemeExtend, !scalar.properties.isDefaultIgnorableCodePoint else { return nil }
            let character = Character(scalar)
            let folded = String(character).folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: posix)
            // What becomes something else again, or opens a word otherwise
            // than it was, is the affair of the system.
            guard !folded.isEmpty, CatalogSearch.systemFold(String(character)) == folded, folded.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: posix) == folded,
                  folded.allSatisfy({ ($0.isLetter || $0.isNumber) == (character.isLetter || character.isNumber) && !$0.isWhitespace }) else { return nil }
            return Letter(folded: Array(folded.utf8), isWord: character.isLetter || character.isNumber)
        }
    }
    /// The letter at `place`, and how many bytes it takes; nil for anything
    /// else than those of the tables.
    @inline(__always)
    static func letter(_ bytes: UnsafeBufferPointer<UInt8>, _ place: Int) -> (letter: Letter, size: Int)? {
        let first = bytes[place]
        if first >= 0xC2, first <= 0xC9, place + 1 < bytes.count {
            let value = Int(first & 0x1F) << 6 | Int(bytes[place + 1] & 0x3F)
            guard value >= 0xA1, value <= 0x24F, let letter = latin[value - 0xA1] else { return nil }
            return (letter, 2)
        }
        if first == 0xE2, place + 2 < bytes.count, bytes[place + 1] == 0x80 {
            let value = 0x2000 | Int(bytes[place + 2] & 0x3F)
            guard value >= 0x2010, value <= 0x2027, let letter = signs[value - 0x2010] else { return nil }
            return (letter, 3)
        }
        return nil
    }
    @inline(__always) static func isSpace(_ byte: UInt8) -> Bool { byte == 0x20 || byte >= 9 && byte <= 12 }
    /// A letter or a figure of ASCII, once folded.
    @inline(__always) static func isWord(_ byte: UInt8) -> Bool { byte >= 97 && byte <= 122 || byte >= 48 && byte <= 57 }

    /// Adds `bytes` folded to `out`, one space between its words and none at
    /// its ends. False where a sign is not in the tables: `out` is then void.
    static func fold(_ bytes: UnsafeBufferPointer<UInt8>, _ range: Range<Int>, to out: inout [UInt8]) -> Bool {
        var place = range.lowerBound, gap = false
        while place < range.upperBound {
            let byte = bytes[place]
            if byte < 0x80 {
                place += 1
                if isSpace(byte) { gap = true; continue }
                // A carriage return may be one character with what follows.
                guard byte >= 0x20, byte != 0x7F else { return false }
                if gap { gap = false; if !out.isEmpty { out.append(0x20) } }
                out.append(byte >= 65 && byte <= 90 ? byte + 32 : byte)
            } else {
                guard let (letter, size) = letter(bytes, place) else { return false }
                if gap { gap = false; if !out.isEmpty { out.append(0x20) } }
                out.append(contentsOf: letter.folded)
                place += size
            }
        }
        return true
    }
    /// The same for the search, which keeps the spaces as they are. Nothing
    /// is added where a sign is not in the tables.
    static func append(searched bytes: UnsafeBufferPointer<UInt8>, to out: inout [UInt8]) -> Bool {
        let before = out.count
        var place = 0
        while place < bytes.count {
            let byte = bytes[place]
            if byte < 0x80 { out.append(byte &- 0x41 < 26 ? byte | 0x20 : byte); place += 1; continue }
            guard let (letter, size) = letter(bytes, place) else { out.removeSubrange(before...); return false }
            out.append(contentsOf: letter.folded)
            place += size
        }
        return true
    }
    static func folded(_ value: String) -> String {
        var value = value, out: [UInt8] = []
        out.reserveCapacity(value.utf8.count)
        let plain = value.withUTF8 { fold($0, 0..<$0.count, to: &out) }
        return plain ? String(decoding: out, as: UTF8.self) : system(value)
    }
}
