<p align="center">
  <img src="assets/logo.svg" width="128" height="128" alt="pdfocr logo">
</p>

<h1 align="center">pdfocr</h1>

<p align="center">Fast Rust rebuild of PDFOCRExtractor: PDF text layer + Tesseract OCR, structured fields, Excel / CSV / JSON.</p>

A fast command-line rebuild of PDFOCRExtractor in Rust. It scans a folder of PDFs, reads the PDF text layer with pdfium, falls back to OCR with Tesseract for scanned pages, pulls out the document reference and subject block, and writes Excel, CSV and JSON.

Single native binary, no .NET runtime, OCR pages processed in parallel.

## What it does

- Scans a folder (or one file) for PDFs matching a file-name prefix and a wildcard filter, optionally recursive.
- Reads each page's text layer with pdfium; pages with too little text are rendered and OCR'd with Tesseract.
- Extracts a document reference (default pattern `ur Ref.:`) and the subject block from page 1, ending at a signature line.
- Writes an Excel workbook (Processing Summary + Extracted Data + Structured Data sheets), two CSV files (pages and structured) and a JSON file.
- Searches the extracted text for a phrase or regex across a folder (`search`).
- Re-exports xlsx/csv/json from an earlier JSON result without re-running OCR (`export`).
- Resumes a long run from an earlier JSON result, skipping files already done (`--resume`).
- Optional run log file (`--log`).
- Settings live in a JSON file that also holds the regex patterns, so the reference, subject and signature rules can be changed without rebuilding.

## Requirements

- Rust (to build) or the released exe
- `pdfium.dll` (Windows) / `libpdfium.so` (Linux) / `libpdfium.dylib` (macOS): placed next to the executable, or passed with `--pdfium`, or installed on the system. The Windows release zip already includes it.
- Tesseract (only needed for pages that go through OCR), plus the `.traineddata` files for your languages (`eng`, `ara`, ...). The Windows release zip includes a `tesseract` folder with Tesseract and its training data; it is found automatically next to the exe. Otherwise Tesseract is looked up on PATH, or pass `--tesseract` and `--tessdata`.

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

# Search all matching PDFs for a phrase (or --regex pattern), case-insensitive
pdfocr search --input ./pdfs --query "valve" --ignore-case

# Re-write the outputs from a previous JSON result
pdfocr export --input SYS_PDF_Extraction_20261230_120000.json --formats xlsx,csv

# Resume an interrupted run: files already in the JSON are skipped and merged
pdfocr extract --input ./pdfs --resume previous.json --log run.log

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
| `--log` | Write a run log to this file |
| `--resume` | Skip files already extracted in this earlier JSON result, merge it into the output |
| `--list-only`, `--quiet` | List files only / quieter console output |

### Search options

`pdfocr search --input <folder|pdf> --query <text>` with `--regex`, `--ignore-case`, `--prefix`, `--filter`, `--recursive`/`--no-recursive`, `--lang`, `--force-ocr`, `--max-pages`, `--max-hits` (per file). Prints `relative-path:page:line: text` for each match.

### Export options

`pdfocr export --input results.json [--output out.xlsx|folder] [--formats xlsx,csv,json]` re-renders the outputs from a JSON file produced by `extract`.

### Settings file

Default location: `%APPDATA%\pdfocr\config.json` on Windows, `~/.config/pdfocr/config.json` elsewhere. `pdfocr config init` writes it with defaults.

Fields include `prefix`, `file_filter`, `recursive`, `ocr_language`, `ocr_dpi`, `render_width`, `min_text_chars`, `max_pages`, `use_text_layer`, `force_ocr`, `ur_ref_pattern`, `subject_pattern`, `signature_patterns`, `tesseract_path`, `tessdata_dir`, `pdfium_path`.

## Layout

- `src/main.rs` - command line and orchestration
- `src/config.rs` - settings load/save and defaults
- `src/scan.rs` - file discovery and wildcard matching
- `src/extract.rs` - pdfium text layer, page rendering, Tesseract OCR via TSV, per-document result
- `src/parse.rs` - reference and subject extraction
- `src/export.rs` - Excel (summary, pages, structured sheets), CSV and JSON writers
- `assets/logo.svg`, `assets/logo-256.png` - project logo
- `.github/workflows/build.yml` - tests and build on push and pull request
- `.github/workflows/release.yml` - Windows x64 build, bundles pdfium and Tesseract, publishes a GitHub release

## License

MIT
