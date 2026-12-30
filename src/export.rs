use crate::extract::DocResult;
use rust_xlsxwriter::{Format, Workbook};
use std::path::Path;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

const MAX_EXCEL_ROWS: u32 = 1_048_575;

pub fn write_xlsx(path: &Path, docs: &[DocResult]) -> Result<(), String> {
    let mut workbook = Workbook::new();
    let header = Format::new().set_bold();

    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Processing Summary").map_err(err)?;

        let headers = [
            "File Name",
            "Relative Path",
            "Status",
            "Pages",
            "Duration (ms)",
            "Error",
        ];
        for (i, title) in headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, i as u16, *title, &header)
                .map_err(err)?;
        }

        for (i, doc) in docs.iter().enumerate() {
            let row = i as u32 + 1;
            sheet.write_string(row, 0, doc.file.as_str()).map_err(err)?;
            sheet
                .write_string(row, 1, doc.relative.as_str())
                .map_err(err)?;
            sheet
                .write_string(row, 2, if doc.ok { "OK" } else { "Error" })
                .map_err(err)?;
            sheet
                .write_number(row, 3, doc.pages.len() as f64)
                .map_err(err)?;
            sheet
                .write_number(row, 4, doc.duration_ms as f64)
                .map_err(err)?;
            if let Some(message) = &doc.error {
                sheet.write_string(row, 5, message.as_str()).map_err(err)?;
            }
        }

        sheet.set_column_width(0, 28).map_err(err)?;
        sheet.set_column_width(1, 32).map_err(err)?;
        sheet.set_column_width(2, 10).map_err(err)?;
        sheet.set_column_width(3, 8).map_err(err)?;
        sheet.set_column_width(4, 14).map_err(err)?;
        sheet.set_column_width(5, 60).map_err(err)?;
    }

    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Extracted Data").map_err(err)?;

        let headers = [
            "Source File",
            "Relative Path",
            "Page Number",
            "Extracted Text",
            "Confidence",
            "Source",
        ];
        for (i, title) in headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, i as u16, *title, &header)
                .map_err(err)?;
        }

        let mut row: u32 = 1;
        'outer: for doc in docs {
            for page in &doc.pages {
                if row > MAX_EXCEL_ROWS {
                    break 'outer;
                }
                sheet.write_string(row, 0, doc.file.as_str()).map_err(err)?;
                sheet
                    .write_string(row, 1, doc.relative.as_str())
                    .map_err(err)?;
                sheet.write_number(row, 2, page.page as f64).map_err(err)?;
                sheet.write_string(row, 3, page.text.as_str()).map_err(err)?;
                sheet
                    .write_number(row, 4, page.confidence as f64)
                    .map_err(err)?;
                sheet
                    .write_string(row, 5, page.source.as_str())
                    .map_err(err)?;
                row += 1;
            }
        }

        sheet.set_column_width(0, 28).map_err(err)?;
        sheet.set_column_width(1, 28).map_err(err)?;
        sheet.set_column_width(2, 12).map_err(err)?;
        sheet.set_column_width(3, 80).map_err(err)?;
        sheet.set_column_width(4, 12).map_err(err)?;
        sheet.set_column_width(5, 16).map_err(err)?;
    }

    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Structured Data").map_err(err)?;

        let headers = [
            "Source File",
            "Relative Path",
            "Document Name",
            "Subject",
            "Signature Reached",
            "Lines Extracted",
            "Source Page",
            "Confidence",
        ];
        for (i, title) in headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, i as u16, *title, &header)
                .map_err(err)?;
        }

        let mut row: u32 = 1;
        for doc in docs {
            if row > MAX_EXCEL_ROWS {
                break;
            }
            sheet.write_string(row, 0, doc.file.as_str()).map_err(err)?;
            sheet
                .write_string(row, 1, doc.relative.as_str())
                .map_err(err)?;
            sheet
                .write_string(row, 2, doc.document_name.as_str())
                .map_err(err)?;
            sheet.write_string(row, 3, doc.subject.as_str()).map_err(err)?;
            sheet
                .write_string(row, 4, if doc.reached_signature { "Yes" } else { "No" })
                .map_err(err)?;
            sheet
                .write_number(row, 5, doc.subject_lines as f64)
                .map_err(err)?;
            sheet.write_number(row, 6, doc.source_page as f64).map_err(err)?;
            sheet
                .write_number(row, 7, doc.confidence as f64)
                .map_err(err)?;
            row += 1;
        }

        sheet.set_column_width(0, 28).map_err(err)?;
        sheet.set_column_width(1, 28).map_err(err)?;
        sheet.set_column_width(2, 24).map_err(err)?;
        sheet.set_column_width(3, 80).map_err(err)?;
        sheet.set_column_width(4, 18).map_err(err)?;
        sheet.set_column_width(5, 16).map_err(err)?;
        sheet.set_column_width(6, 12).map_err(err)?;
        sheet.set_column_width(7, 12).map_err(err)?;
    }

    workbook.save(path).map_err(err)
}

pub fn write_csv_pages(path: &Path, docs: &[DocResult]) -> Result<(), String> {
    let mut writer = csv::Writer::from_path(path).map_err(err)?;
    writer
        .write_record([
            "Source File",
            "Relative Path",
            "Page Number",
            "Extracted Text",
            "Confidence",
            "Source",
        ])
        .map_err(err)?;

    for doc in docs {
        for page in &doc.pages {
            let page_no = page.page.to_string();
            let confidence = format!("{:.3}", page.confidence);
            writer
                .write_record([
                    doc.file.as_str(),
                    doc.relative.as_str(),
                    page_no.as_str(),
                    page.text.as_str(),
                    confidence.as_str(),
                    page.source.as_str(),
                ])
                .map_err(err)?;
        }
    }

    writer.flush().map_err(err)?;
    Ok(())
}

pub fn write_csv_structured(path: &Path, docs: &[DocResult]) -> Result<(), String> {
    let mut writer = csv::Writer::from_path(path).map_err(err)?;
    writer
        .write_record([
            "Source File",
            "Relative Path",
            "Document Name",
            "Subject",
            "Signature Reached",
            "Lines Extracted",
            "Source Page",
            "Confidence",
        ])
        .map_err(err)?;

    for doc in docs {
        let lines = doc.subject_lines.to_string();
        let page = doc.source_page.to_string();
        let confidence = format!("{:.3}", doc.confidence);
        writer
            .write_record([
                doc.file.as_str(),
                doc.relative.as_str(),
                doc.document_name.as_str(),
                doc.subject.as_str(),
                if doc.reached_signature { "Yes" } else { "No" },
                lines.as_str(),
                page.as_str(),
                confidence.as_str(),
            ])
            .map_err(err)?;
    }

    writer.flush().map_err(err)?;
    Ok(())
}

pub fn write_json(path: &Path, docs: &[DocResult]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(docs).map_err(err)?;
    std::fs::write(path, text).map_err(err)
}
