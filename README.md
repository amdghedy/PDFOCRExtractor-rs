# PDFOCRExtractor-rs

A fast command-line rebuild of PDFOCRExtractor in Rust. It scans a folder of PDFs, reads the PDF text layer with pdfium, falls back to OCR with Tesseract for scanned pages, pulls out the document reference and subject block, and writes Excel, CSV and JSON.

Single native binary, no .NET runtime, OCR pages processed in parallel.

## What it does

- Scans a folder (or one file) for PDFs matching a file-name prefix and a wildcard filter, optionally recursive.
- Reads each page's text layer with pdfium; pages with too little text are rendered and OCR'd with Tesseract.
- Extracts a document reference (default pattern `ur Ref.:`) and the subject block from page 1, ending at a signature line.
- Writes an Excel workbook (Extracted Data + Structured Data sheets), two CSV files (pages and structured) and a JSON file.
- Settings live in a JSON file that also holds the regex patterns, so the reference, subject and signature rules can be changed without rebuilding.

## Requirements

- Rust (to build) or the released exe
- `pdfium.dll` (Windows) / `libpdfium.so` (Linux) / `libpdfium.dylib` (macOS): placed next to the executable, or passed with `--pdfium`, or installed on the system. The release zip already includes it for Windows.
- Tesseract (only needed for pages that go through OCR), plus the `.traineddata` files for your languages (`eng`, `ara`, ...). Tesseract is looked up on PATH, or pass `--tesseract` and `--tessdata`.

## Build

```bash
cargo build --release
cargo test
```

## Usage

```bash
# Extract a folder with the defaults (prefix SYS, *.pdf, subfolders, all formats)
pdfocr extract --input "C:\Drawings"

# Choose prefix, filter, output file, formats and OCR language
pdfocr extract --input ./pdfs --prefix RFI --filter "*.pdf" --lang eng+ara \
  --formats xlsx,csv,json --output ./out/RFI_extract.xlsx

# Only list what matches
pdfocr scan --input ./pdfs --prefix SYS

# Inspect a single PDF's text and parsed fields
pdfocr preview --input ./pdfs/SYS-001.pdf

# Settings file
pdfocr config path
pdfocr config init
pdfocr config show
```

### Main extract options

| Option | Meaning |
| --- | --- |
| `-i, --input` | Folder to scan, or a single PDF |
| `-o, --output` | Output `.xlsx` file, or a folder to write into |
| `--prefix` | File-name prefix, case-insensitive (`""` = any) |
| `--filter` | Wildcard filter, default `*.pdf` |
| `--recursive` / `--no-recursive` | Search subfolders or not |
| `--lang` | Tesseract languages, e.g. `eng`, `eng+ara` |
| `--formats` | Comma list of `xlsx,csv,json` |
| `--max-pages` | Page limit per PDF (0 = all) |
| `--force-ocr` | Ignore the text layer and OCR every page |
| `--dpi` | DPI hint passed to Tesseract |
| `--pdfium`, `--tesseract`, `--tessdata` | Explicit paths |
| `--config` | Use another settings file |
| `--list-only`, `--quiet` | List files only / quieter console output |

### Settings file

Default location: `%APPDATA%\pdfocr\config.json` on Windows, `~/.config/pdfocr/config.json` elsewhere. `pdfocr config init` writes it with defaults.

Fields include `prefix`, `file_filter`, `recursive`, `ocr_language`, `ocr_dpi`, `render_width`, `min_text_chars`, `max_pages`, `use_text_layer`, `force_ocr`, `ur_ref_pattern`, `subject_pattern`, `signature_patterns`, `tesseract_path`, `tessdata_dir`, `pdfium_path`.

## Layout

- `src/main.rs` - command line and orchestration
- `src/config.rs` - settings load/save and defaults
- `src/scan.rs` - file discovery and wildcard matching
- `src/extract.rs` - pdfium text layer, page rendering, Tesseract OCR via TSV, per-document result
- `src/parse.rs` - reference and subject extraction
- `src/export.rs` - Excel, CSV and JSON writers
- `.github/workflows/build.yml` - tests and build on push and pull request
- `.github/workflows/release.yml` - Windows x64 build, bundles pdfium, publishes a GitHub release

## License

MIT
