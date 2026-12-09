# Mtk — Local-First Document Reader, X-Ray Sanitizer & Redaction Suite

![Rust](https://shields.io) ![Zero Telemetry](https://shields.io) ![Size](https://shields.io) ![License](https://shields.io)

**Mtk** is an ultra-lightweight (~3.7 MB on Windows, ~7.5 MB on Linux), single-binary desktop tool written in pure Rust (egui / eframe). It opens documents in a safe read-only layer scanner, reveals hidden text and metadata, applies stamps/signatures, permanently burns sensitive data, and formats documents to GOST / ISO / APA standards — with zero internet access and zero telemetry.
<img width="1318" height="871" alt="hub" src="https://github.com/user-attachments/assets/18f6e338-abe7-4351-8f57-6a742b143a95" />
---
### What's New in v0.1.4

* **Safe Reader & Layer Scanner Mode:** Opening any file (`PDF`, `DOCX`, `ODT`, `RTF`, `DOC`, `MD`, `TXT`, `FB2`, `EPUB`, etc.) opens it in a read-only Safe Reader mode so layout cannot be accidentally shifted, while **X-Ray Alert** immediately flags hidden layers or metadata.
* **One-Click Hidden Layer Reveal:** Hidden text, stamps, and text layers stay clean on initial view and manifest visually on the canvas when clicking **Highlight & Inspect**.
* **Full CID-PDF (`/ToUnicode`) & Transparent Image (`/SMask`) Import:** Accurately decodes multi-byte Cyrillic/Unicode CMap tables and uncompressed/compressed image streams with alpha masks.
* **Extended GOST Standards:** Added **GOST 7.32-2017 / 7.0.11 (Academic / Thesis)** and **GOST 2.105-2019 (ESKD Engineering)** presets alongside **GOST R 7.0.97-2016**, **ISO 216 / DIN 5008**, **APA 7th**, and **MLA 9th**.
* **14 pt High-Legibility UI & Redesigned Hub:** Uniform 32 px toolbar controls, bilingual `ENG / РУ` flag pill, wide side panels, and custom `./fonts/` folder guide.

## Key Features

* **Safe Reader & Layer Scanner:** Opens PDF, DOCX, ODT, RTF, DOC, MTK, CSV, TSV, TXT, MD, FB2, EPUB, HTML, XML, and JSON safely without executing macros or scripts.
* **X-Ray Document Security Audit:** Detects hidden white/zero-size/off-page text layers, author/company metadata, tracked changes (<w:del>), reviewer comments, external links, and neutralized VBA/ActiveX macros or PDF scripts.
* **True Redaction Burn & Scan Export:** Draw redaction zones over text, tables, or images and permanently burn them from the underlying document structure (or flatten pages into a 150 DPI raster scan PDF with realistic tilt and noise).
* **Stamps & Signatures:** Insert stamps/signatures with automatic background removal, blue ink tinting, rotation, and magnetic snap guides.
* **Standards & Imposition:** Built-in presets for **GOST R 7.0.97-2016**, **GOST 7.32-2017 (Academic/Thesis)**, **GOST 2.105-2019 (ESKD)**, **ISO 216 / DIN 5008**, **APA 7th**, **MLA 9th**, plus multi-file PDF merge and **2xA5 -> A4** booklet imposition.
* **Self-Contained Fonts:** Bundles open-source **PT Astra Serif**, **PT Astra Sans**, and **PT Mono** inside the executable, plus auto-loads custom .ttf/.otf fonts from the ./fonts/ folder.
<img width="1897" height="1028" alt="scanner" src="https://github.com/user-attachments/assets/da763d02-4434-46d4-ac5a-adb536e5817e" />
---

## Build from Source

```bash
git clone https://github.com/voramokroman-cell/mtk.git
cd mtk
cargo build --release
```


## License

MIT License. See [LICENSE](LICENSE) for details.
