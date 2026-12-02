# 🔨 Молоток (Molotok)

# Mtk
<img width="1181" height="852" alt="hubeng" src="https://github.com/user-attachments/assets/a3a32952-8d79-4628-a90b-018ad731adb2" />
<img width="1918" height="1023" alt="redacteng" src="https://github.com/user-attachments/assets/352cf1d9-bc8e-4b6d-a3c1-3a52064ae589" />
**A lightweight, 100% offline desktop document suite and permanent redaction toolkit written in pure Rust.**

One single executable (~**6.1 MB**) — no installation, no cloud uploads, no telemetry, and zero external DLLs/dependencies.

📥 **[Download v0.1.1 for Windows & Linux (Releases)](https://github.com/voramokroman-cell/mtk/releases)**

## Why Mtk?

Traditional office suites take up gigabytes of disk space, require heavy installations, and silently leave hidden metadata, revision history, and invisible text inside your files. **Mtk** is built around a **Zero-Trust / Local-First** philosophy: everything runs entirely in RAM on your machine using real physical millimeters.

| Feature | Traditional Office / Web Tools | **Mtk** |
| :--- | :--- | :--- |
| **Distribution Size** | 500 MB – 2 GB | **~6.1 MB** (single binary, embedded fonts) |
| **Privacy (GDPR / NDA)** | Files uploaded to cloud or temp caches | **100% offline**, zero network requests |
| **Source File Safety** | Easy to accidentally overwrite originals | Auto-protection: originals are never overwritten (`_clean`) |
| **PII Redaction** | Black box drawn over text (still copyable) | **Physical burning** of characters & pixels + undo wipe |
| **Hidden Traces** | Author info, macros, hidden text remain | Built-in **"X-Ray" Audit** & sanitization before export |

## Key Features (Community Edition)

1. **Millimeter-Accurate Editor & Layout Engine:**
   - Read and edit `DOCX`, `PDF`, `ODT`, `RTF`, `DOC`, `CSV`, `TSV`, `FB2`, `EPUB`, `HTML`, `XML`, `JSON`, `TXT`, `MD`, and native `.mtk` files.
   - Export to vector `PDF` (with custom font subsetting and `ToUnicode` tables), `DOCX`, `TXT`, and `.mtk`.
   - One-click document layout presets: **ISO/DIN 5008**, **US Letter / APA 7 / MLA 9**, **GOST R 7.0.97-2016**, **GOST 2.105-2019 (ESKD)**, and **GOST R 7.0.11-2011**.
   - Automatic loading of custom `.ttf` and `.otf` fonts from a local `./fonts/` directory next to the executable.

2. **"X-Ray" Audit & Safe Parsing:**
   - Automatically strips VBA macros (`vbaProject.bin`, ActiveX) upon opening.
   - Detects hidden text (`w:vanish`, PDF `render_mode 3`, micro-fonts < 2 pt), tracked changes (`<w:delText>`), comments, external links, `/JavaScript`, and `/EmbeddedFiles` in PDFs.

3. **Stamps, Irreversible Redaction ("Burn"), and "Save as Scan":**
   - Overlay stamps and signatures with 1-click white/gray background removal, blue-ink tinting, text wrapping, and alpha-channel (`/SMask`) vector PDF export.
   - **"🔥 Burn"** — physically deletes text underneath redaction boxes (choose between `█` replacement to preserve layout or full deletion with text reflow), wipes image pixels, and clears the undo stack (`Ctrl+Z`).
   - **"Save as Scan (PDF)"** — rasterizes pages (150 DPI) with subtle micro-rotation and realistic paper texture.
   - **DPI Downsampling** for embedded images (`150 / 96 / 72 DPI`) without altering physical dimensions on the page.

4. **Document Assembly & Imposition:**
   - Merge multiple documents and scans into a single `PDF`.
   - **2×A5 → A4** page imposition for compact booklet/duplex printing.

## Installation & Building from Source

### Prebuilt Binaries (Windows & Linux)
Download the latest binary for **Windows x64** or **Linux x64** from the [Releases](https://github.com) page and run it from any folder or USB drive. No runtime or external libraries required.

On Linux, grant execution permissions before running:
```bash
chmod +x mtk-linux-x86_64
./mtk-linux-x86_64
```

### Build from Source (Rust)
```bash
git clone https://github.com
cd mtk
cargo build --release
```
The compiled executable will be available at `target/release/mtk.exe` (or `target/release/mtk` on Linux).

## Development Model (Open Core)

- **Community Edition (this repository):** Free, open, and fully offline version with the complete layout editor, "X-Ray" audit, stamp tools, scan export, and irreversible data redaction.
- **Mtk Shield (Pro / B2B Extension):** Closed-source commercial module for enterprise workflows — automated PII & sensitive ID detection, selective batch redaction across folders, and offline licensing.

## Licenses

Third-party libraries and embedded fonts (`PT Astra Serif`, `PT Astra Sans`, `PT Mono`) are used in accordance with their respective open-source licenses (`MIT`, `Apache-2.0`, `SIL OFL 1.1`). See `THIRD_PARTY_LICENSES.txt` for full details.
