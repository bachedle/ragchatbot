use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use xmltree::{Element, ParserConfig, XMLNode};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub type SharedInsertFields = BTreeMap<String, String>;
pub type AppError = Box<dyn std::error::Error + Send + Sync>;
pub type AppResult<T> = Result<T, AppError>;

pub const VERIFIED_DOCX_FIELDS: &[&str] = &[
    "TENDAYDUCONGTY_KHACH",
    "DIACHI_KHACH",
    "MST_KHACH",
    "TENDAIDIEN_KHACH",
    "CHUCVU_KHACH",
    "DIACHIGIAOHANG_KHACH",
    "NGUOINHAN_KHACH",
    "SDTNGUOINHAN_KHACH",
    "TONGGIA_QUANT",
    "TONGGIA_TEXT",
    "NGAY",
    "THANG",
    "NAM",
    "NGAYTAO",
    "TENCONGTY_KHACH",
    "CUSTOMER_SLUG",
];

pub const BBBG_TINH_TRANG_THIET_BI: &str = "Mới 100% hoạt động tốt";

pub const PRICEQUOTE_FIELDS: &[&str] = &["TENNV_NV", "SDT_NV"];

const PRICEQUOTE_TEMPLATE: &str = "BG.xlsx";
const PRICEQUOTE_SHEET: &str = "xl/worksheets/sheet1.xml";
const PRICEQUOTE_FIRST_ROW: u32 = 16;
const PRICEQUOTE_TEMPLATE_LAST_ROW: u32 = 17;

#[derive(Clone, Debug, serde::Deserialize)]
#[allow(non_camel_case_types, non_snake_case)]
pub struct DONG_BAO_GIA {
    pub THONG_TIN_SP: String,
    pub DON_GIA: String,
    pub SO_LUONG: String,
    pub THANH_TIEN: String,
    pub BAO_HANH: String,
}

pub fn render_docx_template(
    template_path: &Path,
    output_path: &Path,
    replacements: &[(String, String)],
    product_lines: Option<&[DONG_BAO_GIA]>,
    total_value: Option<&str>,
) -> AppResult<()> {
    let mut replacements = replacements.to_vec();
    replacements.sort_by_key(|entry| std::cmp::Reverse(entry.0.len()));

    let mut archive = ZipArchive::new(File::open(template_path)?)?;
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let output = File::create(output_path)?;
    let mut writer = ZipWriter::new(output);
    let options = SimpleFileOptions::default();

    for index in 0..archive.len() {
        let mut member = archive.by_index(index)?;
        let name = member.name()?.to_string();
        if member.is_dir() {
            writer.add_directory(name, options)?;
            continue;
        }

        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes)?;
        if name == "word/document.xml"
            || (name.starts_with("word/header") && name.ends_with(".xml"))
            || (name.starts_with("word/footer") && name.ends_with(".xml"))
        {
            let xml = String::from_utf8(bytes)?;
            let mut root = Element::parse_with_config(
                xml.as_bytes(),
                ParserConfig::new().whitespace_to_characters(true),
            )?;
            replace_paragraphs(&mut root, &replacements);
            if name == "word/document.xml"
                && let Some(lines) = product_lines
            {
                let rendered_hdmb = total_value
                    .map(|total| replace_hdmb_product_table(&mut root, lines, total))
                    .unwrap_or(false);
                if !rendered_hdmb {
                    replace_bbbg_product_table(&mut root, lines);
                }
            }
            let mut rendered = Vec::new();
            root.write(&mut rendered)?;
            let rendered = String::from_utf8(rendered)?
                .replace(
                    "xml:space=\"preserve\" space=\"preserve\"",
                    "xml:space=\"preserve\"",
                )
                .replace(
                    "space=\"preserve\" xml:space=\"preserve\"",
                    "xml:space=\"preserve\"",
                )
                .replace(
                    "xml:space=\"preserve\" xml:space=\"preserve\"",
                    "xml:space=\"preserve\"",
                );
            let rendered = restore_namespaced_attributes(rendered, &xml)?;
            bytes = rendered.into_bytes();
        }
        writer.start_file(name, options)?;
        writer.write_all(&bytes)?;
    }
    writer.finish()?;
    Ok(())
}

pub fn render_document_pack(
    template_dir: &Path,
    output_dir: &Path,
    shared: &SharedInsertFields,
    lines: &[DONG_BAO_GIA],
) -> AppResult<Vec<PathBuf>> {
    let ngaytao = require(shared, "NGAYTAO")?;
    if ngaytao.len() != 4 || !ngaytao.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("NGAYTAO must be four digits (DDMM)".into());
    }
    let customer_slug = shared
        .get("TENCONGTY_KHACH")
        .or_else(|| shared.get("CUSTOMER_SLUG"))
        .ok_or("missing required insert field TENCONGTY_KHACH or CUSTOMER_SLUG")?;
    let nam = require(shared, "NAM")?;
    for (key, value) in [
        ("TENCONGTY_KHACH/CUSTOMER_SLUG", customer_slug),
        ("NAM", nam),
    ] {
        if value.contains(['/', '\\'])
            || value.contains("..")
            || value.chars().any(char::is_control)
        {
            return Err(format!(
                "{key} must not contain path separators, '..' or control characters"
            )
            .into());
        }
    }
    let ngaytao01 = format!("{ngaytao}01");

    // Signature dates default to the quote creation date (NGAYTAO is DDMM).
    let mut resolved = shared.clone();
    resolved
        .entry("NGAY".to_string())
        .or_insert_with(|| ngaytao[0..2].to_string());
    resolved
        .entry("THANG".to_string())
        .or_insert_with(|| ngaytao[2..4].to_string());
    resolved.insert("TENCONGTY_KHACH".to_string(), customer_slug.clone());

    let mut replacements = Vec::new();
    for key in VERIFIED_DOCX_FIELDS.iter().chain(PRICEQUOTE_FIELDS) {
        push_replacement(&mut replacements, &resolved, key);
    }
    push_alias(
        &mut replacements,
        &resolved,
        "TEN_KHACH",
        "TENDAIDIEN_KHACH",
    );
    push_alias(&mut replacements, &resolved, "MST_khach", "MST_KHACH");
    for key in PRICEQUOTE_FIELDS {
        require(&resolved, key)?;
    }

    std::fs::create_dir_all(output_dir)?;
    let suffix = format!("{customer_slug}-20.HACOM.{nam}_LeHuuBach_20_7158");
    let pricequote_path = output_dir.join(format!("{ngaytao01}.BG.{suffix}.xlsx"));
    render_pricequote_template(
        &template_dir.join(PRICEQUOTE_TEMPLATE),
        &pricequote_path,
        &replacements,
        lines,
        shared.get("TONGGIA_QUANT").map(String::as_str),
    )?;
    let mut rendered = vec![pricequote_path];
    let outputs = [
        ("HĐMB", template_hdmb()),
        ("DNTT", template_dntt()),
        ("BBBG", template_bbbg()),
    ];
    for (kind, template_name) in outputs {
        let output_path = output_dir.join(format!("{ngaytao01}.{kind}.{suffix}.docx"));
        render_docx_template(
            &template_dir.join(template_name),
            &output_path,
            &replacements,
            if kind == "DNTT" { None } else { Some(lines) },
            shared.get("TONGGIA_QUANT").map(String::as_str),
        )?;
        rendered.push(output_path);
    }
    Ok(rendered)
}

pub fn render_pricequote_template(
    template_path: &Path,
    output_path: &Path,
    replacements: &[(String, String)],
    lines: &[DONG_BAO_GIA],
    total_value: Option<&str>,
) -> AppResult<()> {
    let mut replacements = replacements.to_vec();
    replacements.sort_by_key(|entry| std::cmp::Reverse(entry.0.len()));

    let mut archive = ZipArchive::new(File::open(template_path)?)?;
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let output = File::create(output_path)?;
    let mut writer = ZipWriter::new(output);
    let options = SimpleFileOptions::default();

    for index in 0..archive.len() {
        let mut member = archive.by_index(index)?;
        let name = member.name()?.to_string();
        if member.is_dir() {
            writer.add_directory(name, options)?;
            continue;
        }

        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes)?;
        if name == PRICEQUOTE_SHEET {
            let xml = String::from_utf8(bytes)?;
            let mut root = Element::parse_with_config(
                xml.as_bytes(),
                ParserConfig::new().whitespace_to_characters(true),
            )?;
            fill_pricequote_sheet(&mut root, &replacements, lines, total_value)?;
            let mut rendered = Vec::new();
            root.write(&mut rendered)?;
            bytes = rendered;
        }
        writer.start_file(name, options)?;
        writer.write_all(&bytes)?;
    }
    writer.finish()?;
    Ok(())
}

fn fill_pricequote_sheet(
    root: &mut Element,
    replacements: &[(String, String)],
    lines: &[DONG_BAO_GIA],
    total_value: Option<&str>,
) -> AppResult<()> {
    replace_sheet_text(root, replacements);

    let sheet_data =
        child_element_mut(root, "sheetData").ok_or("pricequote sheet has no sheetData")?;
    let template_row = sheet_data
        .children
        .iter()
        .find_map(|child| match child {
            XMLNode::Element(row) if row_number(row) == Some(PRICEQUOTE_FIRST_ROW) => {
                Some(row.clone())
            }
            _ => None,
        })
        .ok_or("pricequote template is missing product row 16")?;

    sheet_data.children.retain(|child| {
        !matches!(
            child,
            XMLNode::Element(row) if matches!(
                row_number(row),
                Some(PRICEQUOTE_FIRST_ROW) | Some(PRICEQUOTE_TEMPLATE_LAST_ROW)
            )
        )
    });

    let template_rows = PRICEQUOTE_TEMPLATE_LAST_ROW - PRICEQUOTE_FIRST_ROW + 1;
    let delta = lines.len() as i64 - template_rows as i64;
    for child in &mut sheet_data.children {
        if let XMLNode::Element(row) = child
            && let Some(number) = row_number(row)
            && number > PRICEQUOTE_TEMPLATE_LAST_ROW
        {
            shift_row(row, number, delta);
        }
    }

    let mut data_rows = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let number = PRICEQUOTE_FIRST_ROW + index as u32;
        let mut row = template_row.clone();
        row.attributes.insert("r".to_string(), number.to_string());
        fill_pricequote_line(&mut row, number, index + 1, line);
        data_rows.push(XMLNode::Element(row));
    }
    let insert_at = sheet_data
        .children
        .iter()
        .position(|child| {
            matches!(
                child,
                XMLNode::Element(row)
                    if row_number(row).is_some_and(|number| number > PRICEQUOTE_TEMPLATE_LAST_ROW)
            )
        })
        .unwrap_or(sheet_data.children.len());
    sheet_data.children.splice(insert_at..insert_at, data_rows);

    let total_row = PRICEQUOTE_FIRST_ROW + lines.len() as u32;
    let total = total_value.and_then(parse_price_value).or_else(|| {
        let sum: f64 = lines
            .iter()
            .filter_map(|line| parse_price_value(&line.THANH_TIEN))
            .sum();
        (sum > 0.0).then_some(sum)
    });
    if let Some(row) = sheet_data
        .children
        .iter_mut()
        .find_map(|child| match child {
            XMLNode::Element(row) if row_number(row) == Some(total_row) => Some(row),
            _ => None,
        })
        && let Some(cell) = row_cell_mut(row, "E")
    {
        if let Some(total) = total {
            set_cell_number(Some(cell), total);
        } else {
            clear_cell_value(cell);
        }
    }

    let last_row = sheet_data
        .children
        .iter()
        .filter_map(|child| match child {
            XMLNode::Element(row) => row_number(row),
            _ => None,
        })
        .max()
        .unwrap_or(1);
    if let Some(dimension) = child_element_mut(root, "dimension") {
        dimension
            .attributes
            .insert("ref".to_string(), format!("A1:G{last_row}"));
    }

    if delta != 0
        && let Some(merge_cells) = child_element_mut(root, "mergeCells")
    {
        for child in &mut merge_cells.children {
            if let XMLNode::Element(merge) = child
                && merge.name == "mergeCell"
                && let Some(reference) = merge.attributes.get("ref").cloned()
            {
                merge
                    .attributes
                    .insert("ref".to_string(), shift_merge_reference(&reference, delta));
            }
        }
    }
    Ok(())
}

fn fill_pricequote_line(row: &mut Element, number: u32, stt: usize, line: &DONG_BAO_GIA) {
    for child in &mut row.children {
        if let XMLNode::Element(cell) = child
            && cell.name == "c"
            && let Some(reference) = cell.attributes.get("r").cloned()
            && let Some((column, _)) = split_cell_reference(&reference)
        {
            cell.attributes
                .insert("r".to_string(), format!("{column}{number}"));
        }
    }
    set_cell_number(row_cell_mut(row, "A"), stt as f64);
    set_cell_text(row_cell_mut(row, "B"), &line.THONG_TIN_SP);
    set_cell_number_or_text(row_cell_mut(row, "C"), &line.SO_LUONG);
    set_cell_number_or_text(row_cell_mut(row, "D"), &line.DON_GIA);
    set_cell_number_or_text(row_cell_mut(row, "E"), &line.THANH_TIEN);
    set_cell_text(row_cell_mut(row, "F"), &line.BAO_HANH);
}

fn replace_sheet_text(element: &mut Element, replacements: &[(String, String)]) {
    if element.name == "t" {
        let text = text_content(element);
        let mut replaced = text.clone();
        for (from, to) in replacements {
            if !from.is_empty() && from != to {
                replaced = replaced.replace(from.as_str(), to.as_str());
            }
        }
        if replaced != text {
            set_text_content(element, replaced);
        }
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child {
            replace_sheet_text(child, replacements);
        }
    }
}

fn child_element_mut<'a>(element: &'a mut Element, name: &str) -> Option<&'a mut Element> {
    element.children.iter_mut().find_map(|child| match child {
        XMLNode::Element(child) if child.name == name => Some(child),
        _ => None,
    })
}

fn row_number(row: &Element) -> Option<u32> {
    row.attributes.get("r")?.parse().ok()
}

fn split_cell_reference(reference: &str) -> Option<(&str, u32)> {
    let split = reference.find(|character: char| character.is_ascii_digit())?;
    let (column, rest) = reference.split_at(split);
    Some((column, rest.parse().ok()?))
}

fn row_cell_mut<'a>(row: &'a mut Element, column: &str) -> Option<&'a mut Element> {
    row.children.iter_mut().find_map(|child| match child {
        XMLNode::Element(cell)
            if cell.name == "c"
                && cell.attributes.get("r").is_some_and(|reference| {
                    reference.strip_prefix(column).is_some_and(|rest| {
                        !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())
                    })
                }) =>
        {
            Some(cell)
        }
        _ => None,
    })
}

fn set_cell_number_or_text(cell: Option<&mut Element>, raw: &str) {
    let Some(cell) = cell else {
        return;
    };
    match parse_price_value(raw) {
        Some(value) => write_cell_number(cell, value),
        None => set_cell_inline(cell, raw),
    }
}

fn set_cell_text(cell: Option<&mut Element>, value: &str) {
    if let Some(cell) = cell {
        set_cell_inline(cell, value);
    }
}

fn set_cell_number(cell: Option<&mut Element>, value: f64) {
    if let Some(cell) = cell {
        write_cell_number(cell, value);
    }
}

fn write_cell_number(cell: &mut Element, value: f64) {
    clear_cell_value(cell);
    let mut number = namespaced_element("v", cell);
    number
        .children
        .push(XMLNode::Text(format_price_number(value)));
    cell.children.push(XMLNode::Element(number));
}

fn set_cell_inline(cell: &mut Element, value: &str) {
    clear_cell_value(cell);
    if value.is_empty() {
        return;
    }
    cell.attributes
        .insert("t".to_string(), "inlineStr".to_string());
    let mut inline = namespaced_element("is", cell);
    let mut text = namespaced_element("t", cell);
    if value.starts_with(char::is_whitespace) || value.ends_with(char::is_whitespace) {
        text.attributes
            .insert("xml:space".to_string(), "preserve".to_string());
    }
    text.children.push(XMLNode::Text(value.to_string()));
    inline.children.push(XMLNode::Element(text));
    cell.children.push(XMLNode::Element(inline));
}

fn clear_cell_value(cell: &mut Element) {
    cell.children.retain(|child| {
        !matches!(
            child,
            XMLNode::Element(element) if matches!(element.name.as_str(), "v" | "f" | "is")
        )
    });
    cell.attributes.remove("t");
}

fn namespaced_element(name: &str, like: &Element) -> Element {
    let mut element = Element::new(name);
    element.prefix = like.prefix.clone();
    element.namespace = like.namespace.clone();
    element
}

fn format_price_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn parse_price_value(value: &str) -> Option<f64> {
    // shortcut: VN-formatted integers only; add locale-aware parsing if decimals appear.
    if value.chars().any(|character| {
        !(character.is_ascii_digit() || matches!(character, '.' | ',' | '-' | ' '))
    }) {
        return None;
    }
    let digits = value
        .chars()
        .filter(|character| character.is_ascii_digit() || *character == '-')
        .collect::<String>();
    if digits.is_empty() || digits == "-" {
        return None;
    }
    digits.parse().ok()
}

fn shift_row(row: &mut Element, number: u32, delta: i64) {
    let shifted = shift_row_number(number, delta);
    row.attributes.insert("r".to_string(), shifted.to_string());
    for child in &mut row.children {
        if let XMLNode::Element(cell) = child
            && cell.name == "c"
            && let Some(reference) = cell.attributes.get("r").cloned()
            && let Some((column, _)) = split_cell_reference(&reference)
        {
            cell.attributes
                .insert("r".to_string(), format!("{column}{shifted}"));
        }
    }
}

fn shift_merge_reference(reference: &str, delta: i64) -> String {
    let Some((start, end)) = reference.split_once(':') else {
        return reference.to_string();
    };
    let Some((start_column, start_row)) = split_cell_reference(start) else {
        return reference.to_string();
    };
    let Some((end_column, end_row)) = split_cell_reference(end) else {
        return reference.to_string();
    };
    if start_row <= PRICEQUOTE_TEMPLATE_LAST_ROW {
        return reference.to_string();
    }
    format!(
        "{start_column}{}:{end_column}{}",
        shift_row_number(start_row, delta),
        shift_row_number(end_row, delta)
    )
}

fn shift_row_number(number: u32, delta: i64) -> u32 {
    (number as i64 + delta).max(1) as u32
}

pub fn render_pdfs_with_libreoffice(
    originals: &[PathBuf],
    output_dir: &Path,
) -> AppResult<Vec<PathBuf>> {
    std::fs::create_dir_all(output_dir)?;
    let mut rendered = Vec::new();
    for original in originals {
        rendered.push(render_pdf_with_libreoffice(original, output_dir)?);
    }
    Ok(rendered)
}

pub fn render_previews_and_optional_pdfs(
    originals: &[PathBuf],
    output_dir: &Path,
    include_pdf: bool,
) -> AppResult<Vec<(PathBuf, Option<PathBuf>)>> {
    if !include_pdf {
        return Ok(originals
            .iter()
            .map(|original| (original.clone(), None))
            .collect());
    }

    let pdf_dir = output_dir.join("pdf");
    let pdfs = render_pdfs_with_libreoffice(originals, &pdf_dir)?;
    Ok(originals
        .iter()
        .cloned()
        .zip(pdfs.into_iter().map(Some))
        .collect())
}

pub fn render_pdf_with_libreoffice(input: &Path, output_dir: &Path) -> AppResult<PathBuf> {
    let mut command = libreoffice_pdf_command("libreoffice", input, output_dir);
    let output = command.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("LibreOffice PDF rendering failed: {stdout}{stderr}").into());
    }
    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or("PDF input path has no UTF-8 file stem")?;
    let rendered = output_dir.join(format!("{stem}.pdf"));
    if !rendered.exists() {
        return Err(format!("LibreOffice did not create {}", rendered.display()).into());
    }
    Ok(rendered)
}

fn libreoffice_pdf_command(renderer: &str, input: &Path, output_dir: &Path) -> Command {
    let mut command = Command::new(renderer);
    command
        .arg("--headless")
        .arg("--convert-to")
        .arg("pdf")
        .arg("--outdir")
        .arg(output_dir)
        .arg(input);
    command
}

fn require<'a>(shared: &'a SharedInsertFields, key: &str) -> AppResult<&'a String> {
    shared
        .get(key)
        .ok_or_else(|| format!("missing required verified insert field {key}").into())
}

fn push_replacement(
    replacements: &mut Vec<(String, String)>,
    shared: &SharedInsertFields,
    key: &str,
) {
    if let Some(value) = shared.get(key) {
        replacements.push((format!("<{key}>"), value.clone()));
    }
}

fn push_alias(
    replacements: &mut Vec<(String, String)>,
    shared: &SharedInsertFields,
    alias: &str,
    canonical_key: &str,
) {
    if let Some(value) = shared.get(canonical_key).or_else(|| shared.get(alias)) {
        replacements.push((format!("<{alias}>"), value.clone()));
    }
}

fn restore_namespaced_attributes(mut rendered: String, original_xml: &str) -> AppResult<String> {
    let attribute_pattern = regex::Regex::new(r#"\s([A-Za-z_][\w.-]*):([A-Za-z_][\w.-]*)\s*="#)?;
    let mut namespaced = BTreeMap::new();
    for captures in attribute_pattern.captures_iter(original_xml) {
        let prefix = &captures[1];
        let local = &captures[2];
        if prefix != "xmlns" {
            namespaced.insert(local.to_string(), format!("{prefix}:{local}"));
        }
    }

    for (local, namespaced_name) in namespaced {
        let local_pattern = regex::Regex::new(&format!(r#"\s{}\s*="#, regex::escape(&local)))?;
        rendered = local_pattern
            .replace_all(&rendered, format!(" {namespaced_name}="))
            .into_owned();
    }
    Ok(rendered)
}

fn replace_paragraphs(element: &mut Element, replacements: &[(String, String)]) {
    if element.name == "p" {
        for (from, to) in replacements {
            if !from.is_empty() && from != to {
                while replace_across_text_runs_once(element, from, to) {}
            }
        }
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child {
            replace_paragraphs(child, replacements);
        }
    }
}

fn replace_across_text_runs_once(element: &mut Element, from: &str, to: &str) -> bool {
    let mut nodes = Vec::new();
    collect_text_mut(element, &mut nodes);
    if nodes.is_empty() {
        return false;
    }

    let texts = nodes
        .iter()
        .map(|node| text_content(node))
        .collect::<Vec<_>>();
    let full = texts.concat();
    let Some(match_start) = full.find(from) else {
        return false;
    };
    let match_end = match_start + from.len();
    let mut starts = Vec::with_capacity(texts.len());
    let mut offset = 0;
    for text in &texts {
        starts.push(offset);
        offset += text.len();
    }

    let Some(start_node) = (0..nodes.len()).find(|index| {
        match_start >= starts[*index] && match_start < starts[*index] + texts[*index].len()
    }) else {
        return false;
    };
    let Some(end_node) = (0..nodes.len()).rev().find(|index| {
        match_end > starts[*index] && match_end <= starts[*index] + texts[*index].len()
    }) else {
        return false;
    };

    let start_offset = match_start - starts[start_node];
    let end_offset = match_end - starts[end_node];
    let old_start = texts[start_node].clone();
    let old_end = texts[end_node].clone();
    let prefix = old_start[..start_offset].to_string();
    let suffix = old_end[end_offset..].to_string();

    if start_node == end_node {
        set_text_content(nodes[start_node], format!("{prefix}{to}{suffix}"));
    } else {
        set_text_content(nodes[start_node], format!("{prefix}{to}"));
        for node in nodes.iter_mut().take(end_node).skip(start_node + 1) {
            set_text_content(node, String::new());
        }
        set_text_content(nodes[end_node], suffix);
    }
    true
}

fn collect_text_mut<'a>(element: &'a mut Element, output: &mut Vec<&'a mut Element>) {
    if element.name == "t" {
        output.push(element);
        return;
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child {
            collect_text_mut(child, output);
        }
    }
}

fn text_content(element: &Element) -> String {
    element
        .children
        .iter()
        .filter_map(|child| match child {
            XMLNode::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn set_text_content(element: &mut Element, value: String) {
    if value.is_empty() {
        element.children.clear();
    } else {
        element.children = vec![XMLNode::Text(value.clone())];
        if value.starts_with(char::is_whitespace) || value.ends_with(char::is_whitespace) {
            element
                .attributes
                .insert("xml:space".to_string(), "preserve".to_string());
        }
    }
}

fn paragraph_text(element: &Element) -> String {
    let mut output = String::new();
    collect_text(element, &mut output);
    output
}

fn collect_text(element: &Element, output: &mut String) {
    if element.name == "t" {
        if let Some(XMLNode::Text(text)) = element.children.first() {
            output.push_str(text);
        }
        for child in element.children.iter().skip(1) {
            if let XMLNode::Text(text) = child {
                output.push_str(text);
            }
        }
    }
    for child in &element.children {
        if let XMLNode::Element(child) = child {
            collect_text(child, output);
        }
    }
}

fn replace_all_text(element: &mut Element, rendered: String) {
    clear_text(element);
    if let Some(first) = find_first_named(element, "t") {
        first.children = vec![XMLNode::Text(rendered)];
    } else if let Some(run) = find_first_named(element, "r") {
        // A scrubbed template row keeps run formatting but may have no <w:t>.
        let mut text = Element::new("t");
        text.prefix = run.prefix.clone();
        text.namespace = run.namespace.clone();
        text.children.push(XMLNode::Text(rendered));
        run.children.push(XMLNode::Element(text));
    }
}

fn clear_text(element: &mut Element) {
    if element.name == "t" {
        element.children.clear();
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child {
            clear_text(child);
        }
    }
}

fn find_first_named<'a>(element: &'a mut Element, name: &str) -> Option<&'a mut Element> {
    if element.name == name {
        return Some(element);
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child
            && let Some(found) = find_first_named(child, name)
        {
            return Some(found);
        }
    }
    None
}

fn replace_bbbg_product_table(element: &mut Element, lines: &[DONG_BAO_GIA]) -> bool {
    if element.name == "tbl" && is_bbbg_product_table(element) {
        let original_rows = table_rows(element);
        let Some(header_row) = original_rows.first().cloned() else {
            return true;
        };
        let template_row = original_rows
            .get(1)
            .cloned()
            .unwrap_or_else(|| header_row.clone());
        let mut rows = vec![header_row];
        for (index, line) in lines.iter().enumerate() {
            let mut row = template_row.clone();
            set_cell_text_at(&mut row, 0, &(index + 1).to_string());
            set_cell_text_at(&mut row, 1, &line.THONG_TIN_SP);
            set_cell_text_at(&mut row, 2, &line.SO_LUONG);
            set_cell_text_at(&mut row, 3, BBBG_TINH_TRANG_THIET_BI);
            set_cell_text_at(&mut row, 4, &line.BAO_HANH);
            rows.push(row);
        }
        replace_table_rows(element, rows);
        return true;
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child
            && replace_bbbg_product_table(child, lines)
        {
            return true;
        }
    }
    false
}

fn is_bbbg_product_table(table: &Element) -> bool {
    let Some(first_row) = table_rows(table).into_iter().next() else {
        return false;
    };
    let cells = row_cells(&first_row);
    cells.len() == 5
        && cell_text(cells[0]).trim() == "STT"
        && cell_text(cells[1]).trim().starts_with("Danh mục thiết bị")
        && cell_text(cells[2]).trim() == "Số lượng"
        && cell_text(cells[3]).trim() == "Tình trạng thiết bị"
        && cell_text(cells[4]).trim() == "Bảo hành"
}

fn table_rows(table: &Element) -> Vec<Element> {
    table
        .children
        .iter()
        .filter_map(|child| match child {
            XMLNode::Element(element) if element.name == "tr" => Some(element.clone()),
            _ => None,
        })
        .collect()
}

fn replace_table_rows(table: &mut Element, rows: Vec<Element>) {
    table
        .children
        .retain(|child| !matches!(child, XMLNode::Element(element) if element.name == "tr"));
    table
        .children
        .extend(rows.into_iter().map(XMLNode::Element));
}

fn replace_hdmb_product_table(
    element: &mut Element,
    lines: &[DONG_BAO_GIA],
    total_value: &str,
) -> bool {
    if element.name == "tbl" && is_hdmb_product_table(element) {
        replace_product_table(element, lines, total_value);
        return true;
    }
    for child in &mut element.children {
        if let XMLNode::Element(child) = child
            && replace_hdmb_product_table(child, lines, total_value)
        {
            return true;
        }
    }
    false
}

fn is_hdmb_product_table(table: &Element) -> bool {
    let Some(first_row) = table.children.iter().find_map(|child| match child {
        XMLNode::Element(element) if element.name == "tr" => Some(element),
        _ => None,
    }) else {
        return false;
    };
    let cells = row_cells(first_row);
    cells.len() == 6
        && cell_text(cells[0]).trim() == "STT"
        && cell_text(cells[1]).trim() == "Thông Tin SP"
        && cell_text(cells[2]).trim().starts_with("Đơn giá")
        && cell_text(cells[3]).trim() == "Số lượng"
        && cell_text(cells[4]).trim().starts_with("Thành tiền")
        && cell_text(cells[5]).trim() == "Bảo hành"
}

fn replace_product_table(table: &mut Element, lines: &[DONG_BAO_GIA], total_value: &str) {
    let original_rows = table_rows(table);
    let Some(header_row) = original_rows.first().cloned() else {
        return;
    };
    let template_row = original_rows
        .get(1)
        .cloned()
        .unwrap_or_else(|| header_row.clone());
    let mut total_row = original_rows
        .iter()
        .find(|row| {
            row_cells(row).first().is_some_and(|cell| {
                let text = cell_text(cell);
                text.contains("Tổng cộng đã gồm VAT") || text.contains("Tổng cộng")
            })
        })
        .cloned()
        .unwrap_or_else(|| header_row.clone());
    set_cell_text_at(&mut total_row, 1, total_value);

    let mut rows = vec![header_row];
    for (index, line) in lines.iter().enumerate() {
        let mut row = template_row.clone();
        set_cell_text_at(&mut row, 0, &(index + 1).to_string());
        set_cell_text_at(&mut row, 1, &line.THONG_TIN_SP);
        set_cell_text_at(&mut row, 2, &line.DON_GIA);
        set_cell_text_at(&mut row, 3, &line.SO_LUONG);
        set_cell_text_at(&mut row, 4, &line.THANH_TIEN);
        set_cell_text_at(&mut row, 5, &line.BAO_HANH);
        rows.push(row);
    }
    rows.push(total_row);
    replace_table_rows(table, rows);
}

fn row_cells(row: &Element) -> Vec<&Element> {
    row.children
        .iter()
        .filter_map(|child| match child {
            XMLNode::Element(element) if element.name == "tc" => Some(element),
            _ => None,
        })
        .collect()
}

fn cell_text(cell: &Element) -> String {
    paragraph_text(cell)
}

fn set_cell_text_at(row: &mut Element, target: usize, value: &str) {
    let mut cells = row
        .children
        .iter_mut()
        .filter_map(|child| match child {
            XMLNode::Element(element) if element.name == "tc" => Some(element),
            _ => None,
        })
        .collect::<Vec<_>>();
    if let Some(cell) = cells.get_mut(target) {
        replace_all_text(cell, value.to_string());
    }
}

fn template_hdmb() -> &'static str {
    "HDMB.docx"
}

fn template_dntt() -> &'static str {
    "DNTT.docx"
}

fn template_bbbg() -> &'static str {
    "BBBG.docx"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_output_dir(name: &str) -> AppResult<PathBuf> {
        let output = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(name);
        if output.exists() {
            std::fs::remove_dir_all(&output)?;
        }
        Ok(output)
    }

    fn test_shared() -> SharedInsertFields {
        let mut shared = SharedInsertFields::new();
        shared.insert("TENDAYDUCONGTY_KHACH".into(), "CÔNG TY KIỂM TRA".into());
        shared.insert("DIACHI_KHACH".into(), "123 Đường Kiểm Tra".into());
        shared.insert("MST_KHACH".into(), "0123456789".into());
        shared.insert("TENDAIDIEN_KHACH".into(), "Nguyễn Văn A".into());
        shared.insert("CHUCVU_KHACH".into(), "Giám đốc".into());
        shared.insert("DIACHIGIAOHANG_KHACH".into(), "123 Đường Kiểm Tra".into());
        shared.insert("NGUOINHAN_KHACH".into(), "Nguyễn Văn B".into());
        shared.insert("SDTNGUOINHAN_KHACH".into(), "0900000000".into());
        shared.insert("TONGGIA_QUANT".into(), "10.000.000".into());
        shared.insert("TONGGIA_TEXT".into(), "Mười triệu đồng".into());
        shared.insert("TENNV_NV".into(), "Trần Thị B".into());
        shared.insert("SDT_NV".into(), "0912345678".into());
        shared.insert("NAM".into(), "2026".into());
        shared.insert("NGAYTAO".into(), "1209".into());
        shared.insert("CUSTOMER_SLUG".into(), "congtykhach".into());
        shared
    }

    fn test_lines() -> Vec<DONG_BAO_GIA> {
        vec![DONG_BAO_GIA {
            THONG_TIN_SP: "Microsoft 365 Business Basic".into(),
            DON_GIA: "8.000.000".into(),
            SO_LUONG: "1".into(),
            THANH_TIEN: "8.000.000".into(),
            BAO_HANH: "".into(),
        }]
    }

    fn read_member(path: &Path, member_name: &str) -> AppResult<String> {
        let mut archive = ZipArchive::new(File::open(path)?)?;
        let mut member = archive.by_name(member_name)?;
        let mut output = String::new();
        member.read_to_string(&mut output)?;
        Ok(output)
    }

    fn document_text(path: &Path) -> AppResult<String> {
        let xml = read_member(path, "word/document.xml")?;
        let root = Element::parse(xml.as_bytes())?;
        let mut output = String::new();
        collect_text(&root, &mut output);
        Ok(output)
    }

    fn element_text(element: &Element) -> String {
        let mut output = String::new();
        for child in &element.children {
            match child {
                XMLNode::Text(text) => output.push_str(text),
                XMLNode::Element(element) => output.push_str(&element_text(element)),
                _ => {}
            }
        }
        output
    }

    fn pricequote_cells(path: &Path) -> AppResult<BTreeMap<String, String>> {
        let xml = read_member(path, PRICEQUOTE_SHEET)?;
        let root = Element::parse(xml.as_bytes())?;
        let mut cells = BTreeMap::new();
        collect_sheet_cells(&root, &mut cells);
        Ok(cells)
    }

    fn collect_sheet_cells(element: &Element, cells: &mut BTreeMap<String, String>) {
        if element.name == "c"
            && let Some(reference) = element.attributes.get("r")
        {
            cells.insert(reference.clone(), element_text(element));
        }
        for child in &element.children {
            if let XMLNode::Element(child) = child {
                collect_sheet_cells(child, cells);
            }
        }
    }

    fn pricequote_merges(path: &Path) -> AppResult<Vec<String>> {
        let xml = read_member(path, PRICEQUOTE_SHEET)?;
        let root = Element::parse(xml.as_bytes())?;
        Ok(root
            .children
            .iter()
            .filter_map(|child| match child {
                XMLNode::Element(element) if element.name == "mergeCells" => Some(element),
                _ => None,
            })
            .flat_map(|element| element.children.iter())
            .filter_map(|child| match child {
                XMLNode::Element(element) if element.name == "mergeCell" => {
                    element.attributes.get("ref").cloned()
                }
                _ => None,
            })
            .collect())
    }

    fn assert_no_placeholders(text: &str, name: &str) -> AppResult<()> {
        let pattern = regex::Regex::new(r"<[A-Z_][A-Z0-9_]*>")?;
        if let Some(found) = pattern.find(text) {
            return Err(format!("{name} still contains {}", found.as_str()).into());
        }
        Ok(())
    }

    #[test]
    fn renders_document_pack_from_verified_fields_and_pricequote() -> AppResult<()> {
        let template_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sample")
            .join("templates");
        let output_dir = test_output_dir("document-pack-test")?;
        let rendered =
            render_document_pack(&template_dir, &output_dir, &test_shared(), &test_lines())?;

        if rendered.len() != 4 {
            return Err(format!("expected 4 outputs, got {}", rendered.len()).into());
        }
        if rendered[0].extension().and_then(|ext| ext.to_str()) != Some("xlsx") {
            return Err("pricequote output must be .xlsx".into());
        }
        if !rendered[1..]
            .iter()
            .all(|path| path.extension().and_then(|ext| ext.to_str()) == Some("docx"))
        {
            return Err("contract outputs must be .docx".into());
        }
        for path in &rendered[1..] {
            if read_member(path, "word/document.xml")?.contains("<t>") {
                return Err(format!("{} has an unnamespaced <t> node", path.display()).into());
            }
        }

        let hdmb_xml = document_text(&rendered[1])?;
        for required in [
            "CÔNG TY KIỂM TRA",
            "123 Đường Kiểm Tra",
            "0123456789",
            "Nguyễn Văn A",
            "Giám đốc",
            "Microsoft 365 Business Basic",
            "8.000.000",
            "10.000.000",
            "Mười triệu đồng",
            "Hôm nay ngày 12 tháng 09 năm 2026",
            "120901/HĐMB/congtykhach-20.HACOM/2026",
        ] {
            if !hdmb_xml.contains(required) {
                return Err(format!("HĐMB missing {required}").into());
            }
        }
        for stale in ["201101", "PC Dell Pro Slim Essential", "Màn hình LG"] {
            if hdmb_xml.contains(stale) {
                return Err(format!("HĐMB still contains {stale}").into());
            }
        }
        assert_no_placeholders(&hdmb_xml, "HĐMB")?;

        let dntt_xml = document_text(&rendered[2])?;
        for required in [
            "CÔNG TY KIỂM TRA",
            "10.000.000",
            "Mười triệu đồng",
            "120901.HĐMB.congtykhach-20.HACOM.2026",
        ] {
            if !dntt_xml.contains(required) {
                return Err(format!("DNTT missing {required}").into());
            }
        }
        assert_no_placeholders(&dntt_xml, "DNTT")?;

        let bbbg_xml = document_text(&rendered[3])?;
        for required in [
            "CÔNG TY KIỂM TRA",
            "123 Đường Kiểm Tra",
            "0123456789",
            "Nguyễn Văn A",
            "Giám đốc",
            "Microsoft 365 Business Basic",
            "120901/BBBG/congtykhach-20.HACOM/2026",
            "120901/HĐMB/congtykhach-20.HACOM/2026",
            BBBG_TINH_TRANG_THIET_BI,
        ] {
            if !bbbg_xml.contains(required) {
                return Err(format!("BBBG missing {required}").into());
            }
        }
        for stale in ["201101", "PC Dell Pro Slim Essential", "Màn hình LG"] {
            if bbbg_xml.contains(stale) {
                return Err(format!("BBBG still contains {stale}").into());
            }
        }
        assert_no_placeholders(&bbbg_xml, "BBBG")?;
        Ok(())
    }

    #[test]
    fn renders_pricequote_xlsx_from_shared_fields_and_lines() -> AppResult<()> {
        let template_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sample")
            .join("templates");
        let output_dir = test_output_dir("pricequote-test")?;
        let lines = vec![
            DONG_BAO_GIA {
                THONG_TIN_SP: "Microsoft 365 Business Basic".into(),
                DON_GIA: "8.000.000".into(),
                SO_LUONG: "1".into(),
                THANH_TIEN: "8.000.000".into(),
                BAO_HANH: "12 tháng".into(),
            },
            DONG_BAO_GIA {
                THONG_TIN_SP: "Office LTSC 2024".into(),
                DON_GIA: "5.000.000".into(),
                SO_LUONG: "2".into(),
                THANH_TIEN: "10.000.000".into(),
                BAO_HANH: "24 tháng".into(),
            },
            DONG_BAO_GIA {
                THONG_TIN_SP: "Windows 11 Pro".into(),
                DON_GIA: "2.000.000".into(),
                SO_LUONG: "3".into(),
                THANH_TIEN: "6.000.000".into(),
                BAO_HANH: "".into(),
            },
        ];
        let mut shared = test_shared();
        shared.insert("TONGGIA_QUANT".into(), "24.000.000".into());
        let rendered = render_document_pack(&template_dir, &output_dir, &shared, &lines)?;
        let pricequote = &rendered[0];

        if pricequote.file_name().and_then(|name| name.to_str())
            != Some("120901.BG.congtykhach-20.HACOM.2026_LeHuuBach_20_7158.xlsx")
        {
            return Err(format!("unexpected pricequote name: {}", pricequote.display()).into());
        }

        let cells = pricequote_cells(pricequote)?;
        for (reference, expected) in [
            ("A16", "1"),
            ("B16", "Microsoft 365 Business Basic"),
            ("C16", "1"),
            ("D16", "8000000"),
            ("E16", "8000000"),
            ("F16", "12 tháng"),
            ("A17", "2"),
            ("B17", "Office LTSC 2024"),
            ("C17", "2"),
            ("E17", "10000000"),
            ("A18", "3"),
            ("B18", "Windows 11 Pro"),
            ("C18", "3"),
            ("E18", "6000000"),
            ("A19", "Tổng cộng"),
            ("E19", "24000000"),
            ("B9", "Đơn vị: CÔNG TY KIỂM TRA"),
            ("B10", "Địa chỉ: 123 Đường Kiểm Tra"),
            ("B11", "Mã số thuế: 0123456789"),
            ("E9", "     Ngày báo giá : 12/09/2026"),
            ("E10", "     Có giá trị đến : 12/09/2026"),
            ("E23", "Người lập: Trần Thị B"),
            ("E25", "Mobile: 0912345678 "),
        ] {
            if cells.get(reference).map(String::as_str) != Some(expected) {
                return Err(format!(
                    "BG.xlsx cell {reference} was {:?}, expected {expected}",
                    cells.get(reference)
                )
                .into());
            }
        }

        let merges = pricequote_merges(pricequote)?;
        for expected in ["A19:D19", "E19:F19", "A20:F20", "A21:F21"] {
            if !merges.iter().any(|merge| merge == expected) {
                return Err(format!("BG.xlsx merge {expected} was not shifted").into());
            }
        }

        let xml = read_member(pricequote, PRICEQUOTE_SHEET)?;
        assert_no_placeholders(&xml, "BG.xlsx")?;
        if xml.contains("xmlns=\"\"") {
            return Err("BG.xlsx has an unnamespaced spreadsheet node".into());
        }
        Ok(())
    }

    #[test]
    fn tencongty_khach_overrides_customer_slug_in_contracts() -> AppResult<()> {
        let template_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sample")
            .join("templates");
        let output_dir = test_output_dir("document-pack-slug-test")?;
        let mut shared = test_shared();
        shared.insert("TENCONGTY_KHACH".into(), "khachhang_moi".into());
        let rendered = render_document_pack(&template_dir, &output_dir, &shared, &test_lines())?;
        let hdmb_xml = document_text(&rendered[1])?;
        if !hdmb_xml.contains("120901/HĐMB/khachhang_moi-20.HACOM/2026") {
            return Err("TENCONGTY_KHACH did not override CUSTOMER_SLUG".into());
        }
        Ok(())
    }

    #[test]
    fn rejects_ngaytao_that_is_not_ddmm() {
        let template_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sample")
            .join("templates");
        let mut shared = test_shared();
        shared.insert("NGAYTAO".into(), "12-9".into());
        let error = render_document_pack(&template_dir, Path::new("unused"), &shared, &[])
            .expect_err("invalid NGAYTAO should fail");
        if !error.to_string().contains("DDMM") {
            panic!("unexpected error: {error}");
        }
    }

    #[test]
    fn rejects_customer_slug_with_path_separators() {
        let template_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sample")
            .join("templates");
        for (key, value) in [("TENCONGTY_KHACH", "../escape"), ("NAM", "2026/01")] {
            let mut shared = test_shared();
            shared.insert(key.into(), value.into());
            let error = render_document_pack(&template_dir, Path::new("unused"), &shared, &[])
                .expect_err("unsafe file component should fail");
            assert!(
                error.to_string().contains("must not contain"),
                "unexpected error: {error}"
            );
        }
    }

    #[test]
    fn pdf_command_uses_headless_libreoffice_without_cloud_provider() {
        let command =
            libreoffice_pdf_command("libreoffice", Path::new("input.docx"), Path::new("pdf"));
        let args = command
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect::<Vec<_>>();
        assert_eq!(command.get_program().to_string_lossy(), "libreoffice");
        assert_eq!(
            args,
            vec![
                "--headless",
                "--convert-to",
                "pdf",
                "--outdir",
                "pdf",
                "input.docx"
            ]
        );
    }

    #[test]
    fn previews_can_use_originals_without_requiring_pdf() -> AppResult<()> {
        let originals = vec![PathBuf::from("a.docx")];
        let output = render_previews_and_optional_pdfs(&originals, Path::new("out"), false)?;
        if output != vec![(PathBuf::from("a.docx"), None)] {
            return Err("originals should be previewed without PDF conversion".into());
        }
        Ok(())
    }
}
