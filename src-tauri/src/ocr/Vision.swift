import Vision
import Foundation

@_cdecl("release_result")
public func releaseResult(_ result: UnsafeMutablePointer<CChar>){ free(result) }

@_cdecl("recognize_rgba")
public func recognize(_ bytes: UnsafeRawPointer, _ w: Int32, _ h: Int32) -> UnsafeMutablePointer<CChar>? {
    let width = Int(w), height = Int(h)
    guard let provider = CGDataProvider(data: Data(bytes: bytes, count: width*height*4) as CFData),
          let image = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                              bytesPerRow: width*4, space: CGColorSpaceCreateDeviceRGB(),
                              bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                              provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    else { return nil }
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .fast
    request.usesLanguageCorrection = false
    do {
        try VNImageRequestHandler(cgImage: image).perform([request])
        var lines = [[[String:Any]]]()
        for result in request.results ?? [] {
            guard let best = result.topCandidates(1).first else { continue }
            var words = [[String:Any]]()
            for word in best.string.split(whereSeparator: { $0.isWhitespace }) {
                let range = word.startIndex..<word.endIndex
                guard let box = try best.boundingBox(for: range)?.boundingBox else { return nil }
                words.append(["text":String(word), "x":box.minX*CGFloat(w), "y":(1-box.maxY)*CGFloat(h),
                              "width":box.width*CGFloat(w), "height":box.height*CGFloat(h)])
            }
            lines.append(words)
        }
        let data = try JSONSerialization.data(withJSONObject: lines)
        return strdup(String(decoding:data, as:UTF8.self))
    } catch { return nil }
}
