# Waraq release print check (design gate rule 14)

One print check for every Waraq program. It proves on a Windows CI runner that a build prints through the real Windows spooler, and that what comes out is right.

## The parts

1. **`setup-file-printer.ps1`** is shared. It adds the printer "Waraq CI File Printer" with the in-box "Microsoft Print To PDF" driver and a file as its port. If the runner lacks the driver, it enables the Windows feature that brings it, or else fails. It never falls back to another driver silently. It sets `WARAQ_CI_PRINTER`, `WARAQ_CI_PRINT_FILE` and `WARAQ_CI_PRINT_DRIVER`.
2. **The program's own test** is app-specific. It is built from the same crates as the shipped exe, with no test switch in the exe. **Build it with the same font bundle as the release** (for Waraq: `WARAQ_FONTS_DIR` and `WARAQ_FONTS_REQUIRED=1` on the test step too). Without the bundle, Arabic comes out as boxes or with unjoined letters. The test itself must stop at once when built without the Arabic faces (SheetsWaraq: `PdfDoc::missing_arabic_font()`). For each case it:
   - lays out the document;
   - sends each print job the way the program's Print button does (`waraq_print::submit` with the same `Job`);
   - waits for the file printer's PDF and keeps a copy;
   - writes the manifest that `WARAQ_PRINT_MANIFEST` names: `{"entries": [{"label", "file", "pages", "page_size": [w, h] in pt, "arabic": bool, "source": the job as sent (printer outputs only)}]}`. Include the program's own export too.
3. **`check-pdf.py`** is shared and needs `pip install pypdf pypdfium2 numpy scipy pillow`. For every entry it checks:
   - the page count equals the laid-out count;
   - each page has the expected paper and orientation, within 3 pt;
   - no page is blank (it has ink when drawn);
   - Arabic text is present where asked, as text, or else every page is drawn like the job sent;
   - with `source` (the job as sent), every printed page's text ink matches the page sent (score ≥ 0.75, below).

   "Microsoft Print To PDF" keeps no text layer for shaped Arabic glyphs. So the Arabic of a printed file is proven by the job as sent (checked as text) plus the page-by-page likeness of what came out. `--pictures DIR` writes every printed page beside the page sent, at 150 dpi, for the gate. The checker prints one line per PDF and exits 1 on any failure.

   **How the likeness is measured.** It compares the text only, not the white paper or the table lines. Each page is drawn at 150 dpi. Rows and columns that are mostly ink are removed, so rules and borders drop out. Both pages are cropped to their ink, never enlarged. The page is cut into a 40 × 40 grid. In each tile with ink, the score is the F1 of ink pixels that find ink within 1 px in the other page. The page's score is the 10th percentile of its tiles, so one bad word among many good ones still pulls it down.

   **Proof that it can tell.** On every run, each printed page is also scored as three damaged copies, and each must score below the threshold: glyphs replaced by their boxes, every third glyph erased, and glyphs mirrored. `--self-test fixtures/` also scores real wrong pages from a CI run: `sent.pdf` against `printed-ok.pdf` must pass, and against `printed-boxes.pdf` (missing font) and `printed-unjoined.pdf` (Arabic not shaped) must fail. Measured on the real spooler output in December 2026:

   | page | score |
   |---|---|
   | right pages, portrait RTL and landscape | 0.88 – 0.99 |
   | Arabic as boxes | 0.00 – 0.18 |
   | Arabic with unjoined letters | 0.00 – 0.36 |
   | synthetic damage (boxes, erased, mirrored) | up to 0.61 |

   Put your own program's right and wrong pages in its fixtures folder.

One job is printed at a time, because the printer writes every job to the same file. Copy it before the next job.

## In the workflow (Windows job, after the release build)

```yaml
- name: Release basics (print to a file printer)
  shell: pwsh
  run: |
    ./ci/print-check/setup-file-printer.ps1
    $env:WARAQ_PRINT_MANIFEST = Join-Path $env:RUNNER_TEMP 'print-manifest.json'
    # with env WARAQ_FONTS_DIR and WARAQ_FONTS_REQUIRED=1, as the release build
    cargo test --release -p <app> --target x86_64-pc-windows-msvc --test <basics test> -- --ignored --nocapture
    python -m pip install --quiet pypdf pypdfium2 numpy scipy pillow
    python ci/print-check/check-pdf.py $env:WARAQ_PRINT_MANIFEST --pictures <folder> --self-test ci/print-check/fixtures
```

Upload the manifest and the PDFs as the `print-check` artifact, so the gate can open them.

## What it proves, and what it does not

**It proves:**
- the program's own print path sends real jobs that the Windows spooler and a v4 driver accept;
- every laid-out page arrives with the right paper and orientation, not blank;
- Arabic arrives joined and in the right glyphs, not as boxes. It is checked as text in the job sent and as drawn ink in what the printer made.

That path is the same document code and the same `waraq_print::submit` call and `Job` as the Print button.

**It does not prove:**
- the exe's own window and Print button clicks. The design-gate shots cover the Print page;
- a physical printer's driver;
- a network queue;
- the user's own printer settings dialog.

SheetsWaraq's app-specific part is `apps/sheetswaraq/tests/basics_print.rs`.
