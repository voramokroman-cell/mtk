# Mtk — Local-First Document Reader, X-Ray Sanitizer & Redaction Suite

![Rust](https://shields.io) ![Zero Telemetry](https://shields.io) ![Size](https://shields.io) ![License](https://shields.io)

**Mtk** is an ultra-lightweight (~3.7 MB on Windows, ~7.5 MB on Linux), single-binary desktop tool written in pure Rust (egui / eframe). It opens documents in a safe read-only layer scanner, reveals hidden text and metadata, applies stamps/signatures, permanently burns sensitive data, and formats documents to GOST / ISO / APA standards — with zero internet access and zero telemetry.

---

## Key Features

* **Safe Reader & Layer Scanner:** Opens PDF, DOCX, ODT, RTF, DOC, MTK, CSV, TSV, TXT, MD, FB2, EPUB, HTML, XML, and JSON safely without executing macros or scripts.
* **X-Ray Document Security Audit:** Detects hidden white/zero-size/off-page text layers, author/company metadata, tracked changes (<w:del>), reviewer comments, external links, and neutralized VBA/ActiveX macros or PDF scripts.
* **True Redaction Burn & Scan Export:** Draw redaction zones over text, tables, or images and permanently burn them from the underlying document structure (or flatten pages into a 150 DPI raster scan PDF with realistic tilt and noise).
* **Stamps & Signatures:** Insert stamps/signatures with automatic background removal, blue ink tinting, rotation, and magnetic snap guides.
* **Standards & Imposition:** Built-in presets for **GOST R 7.0.97-2016**, **GOST 7.32-2017 (Academic/Thesis)**, **GOST 2.105-2019 (ESKD)**, **ISO 216 / DIN 5008**, **APA 7th**, **MLA 9th**, plus multi-file PDF merge and **2xA5 -> A4** booklet imposition.
* **Self-Contained Fonts:** Bundles open-source **PT Astra Serif**, **PT Astra Sans**, and **PT Mono** inside the executable, plus auto-loads custom .ttf/.otf fonts from the ./fonts/ folder.

---

## Build from Source

```bash
git clone https://github.com/voramokroman-cell/mtk.git
cd mtk
cargo build --release
```


## License

MIT License. See [LICENSE](LICENSE) for details.
