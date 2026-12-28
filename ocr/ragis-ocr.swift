// ragis-ocr: texto de un PDF escaneado con el OCR de macOS (Vision), sin dependencias externas.
// Uso: ragis-ocr archivo.pdf [max_paginas]  → texto por la salida estándar, páginas separadas por \f.
import Foundation
import PDFKit
import Vision

let args = CommandLine.arguments
guard args.count >= 2, let doc = PDFDocument(url: URL(fileURLWithPath: args[1])) else {
    FileHandle.standardError.write("No se pudo abrir el PDF.\n".data(using: .utf8)!)
    exit(2)
}
let maximo = args.count >= 3 ? (Int(args[2]) ?? 300) : 300
var salida = ""
for i in 0..<min(doc.pageCount, maximo) {
    guard let pagina = doc.page(at: i) else { continue }
    let caja = pagina.bounds(for: .mediaBox)
    let escala: CGFloat = 2.0 // ~144 ppp: buen equilibrio entre precisión y tiempo
    let ancho = Int(caja.width * escala), alto = Int(caja.height * escala)
    guard ancho > 0, alto > 0,
          let ctx = CGContext(data: nil, width: ancho, height: alto, bitsPerComponent: 8, bytesPerRow: 0,
                              space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { continue }
    ctx.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: ancho, height: alto))
    ctx.scaleBy(x: escala, y: escala)
    ctx.translateBy(x: -caja.origin.x, y: -caja.origin.y)
    pagina.draw(with: .mediaBox, to: ctx)
    guard let imagen = ctx.makeImage() else { continue }
    let peticion = VNRecognizeTextRequest()
    peticion.recognitionLevel = .accurate
    peticion.usesLanguageCorrection = true
    peticion.recognitionLanguages = ["es-ES", "en-US", "pt-BR", "fr-FR", "de-DE", "it-IT"]
    try? VNImageRequestHandler(cgImage: imagen, options: [:]).perform([peticion])
    let lineas = (peticion.results ?? []).compactMap { $0.topCandidates(1).first?.string }
    if i > 0 { salida += "\u{0C}" }
    salida += lineas.joined(separator: "\n") + "\n"
}
FileHandle.standardOutput.write(salida.data(using: .utf8)!)
