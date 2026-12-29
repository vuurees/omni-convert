//! Structured text conversion: JSON, YAML, TOML, CSV and TSV.
//!
//! Everything here is local and deterministic. A document converter is not involved.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataFormat {
    Json,
    Yaml,
    Toml,
    Csv,
    Tsv,
}

impl DataFormat {
    pub fn from_ext(ext: &str) -> Option<Self> {
        match ext {
            "json" => Some(Self::Json),
            "yaml" | "yml" => Some(Self::Yaml),
            "toml" => Some(Self::Toml),
            "csv" => Some(Self::Csv),
            "tsv" => Some(Self::Tsv),
            _ => None,
        }
    }
}

/// Convert structured text from one format to another.
pub fn convert(text: &str, from: DataFormat, to: DataFormat) -> Result<String, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let value = parse(text, from)?;
    render(&value, to)
}

/// Read `input`, convert it, and write `output`. Extensions decide the formats.
pub fn convert_file(
    input: &Path,
    output: &Path,
    input_ext: &str,
    output_ext: &str,
) -> Result<(), String> {
    let from = DataFormat::from_ext(input_ext)
        .ok_or_else(|| format!("unsupported structured-data input '.{input_ext}'"))?;
    let to = DataFormat::from_ext(output_ext)
        .ok_or_else(|| format!("unsupported structured-data output '.{output_ext}'"))?;
    let text =
        fs::read_to_string(input).map_err(|e| format!("cannot read {}: {e}", input.display()))?;
    let converted = convert(&text, from, to)?;
    fs::write(output, converted).map_err(|e| format!("cannot write {}: {e}", output.display()))
}

fn parse(text: &str, format: DataFormat) -> Result<Value, String> {
    match format {
        DataFormat::Json => serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}")),
        DataFormat::Yaml => {
            let value: yaml_serde::Value =
                yaml_serde::from_str(text).map_err(|e| format!("invalid YAML: {e}"))?;
            serde_json::to_value(&value)
                .map_err(|e| format!("YAML could not be represented as JSON: {e}"))
        }
        DataFormat::Toml => {
            let value: toml::Value =
                toml::from_str(text).map_err(|e| format!("invalid TOML: {e}"))?;
            serde_json::to_value(&value)
                .map_err(|e| format!("TOML could not be represented as JSON: {e}"))
        }
        DataFormat::Csv => parse_delimited(text, b','),
        DataFormat::Tsv => parse_delimited(text, b'\t'),
    }
}

fn parse_delimited(text: &str, delimiter: u8) -> Result<Value, String> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let headers = reader
        .headers()
        .map_err(|e| format!("invalid table header: {e}"))?
        .clone();

    let mut seen = HashSet::new();
    for header in headers.iter() {
        if !seen.insert(header.to_string()) {
            return Err(format!("duplicate table column '{header}'"));
        }
    }

    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| format!("invalid table row: {e}"))?;
        let mut row = Map::new();
        for (index, header) in headers.iter().enumerate() {
            row.insert(
                header.to_string(),
                Value::String(record.get(index).unwrap_or("").to_string()),
            );
        }
        rows.push(Value::Object(row));
    }
    Ok(Value::Array(rows))
}

fn render(value: &Value, format: DataFormat) -> Result<String, String> {
    let rendered = match format {
        DataFormat::Json => {
            serde_json::to_string_pretty(value).map_err(|e| format!("cannot write JSON: {e}"))?
        }
        DataFormat::Yaml => {
            yaml_serde::to_string(value).map_err(|e| format!("cannot write YAML: {e}"))?
        }
        DataFormat::Toml => toml::to_string_pretty(value)
            .map_err(|e| format!("this data cannot be represented as TOML: {e}"))?,
        DataFormat::Csv => render_delimited(value, b',')?,
        DataFormat::Tsv => render_delimited(value, b'\t')?,
    };
    if rendered.ends_with('\n') {
        Ok(rendered)
    } else {
        Ok(format!("{rendered}\n"))
    }
}

fn render_delimited(value: &Value, delimiter: u8) -> Result<String, String> {
    let rows = table_rows(value)?;
    let mut headers: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for row in &rows {
        for key in row.keys() {
            if seen.insert(key.clone()) {
                headers.push(key.clone());
            }
        }
    }

    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(Vec::new());
    writer
        .write_record(&headers)
        .map_err(|e| format!("cannot write table header: {e}"))?;
    for row in rows {
        let record: Vec<String> = headers
            .iter()
            .map(|header| row.get(header).map(scalar_text).unwrap_or_default())
            .collect();
        writer
            .write_record(&record)
            .map_err(|e| format!("cannot write table row: {e}"))?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|e| format!("cannot finish table: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("table is not UTF-8: {e}"))
}

fn table_rows(value: &Value) -> Result<Vec<&Map<String, Value>>, String> {
    match value {
        Value::Object(row) => Ok(vec![row]),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                item.as_object().ok_or_else(|| {
                    format!("row {index} is not an object; CSV/TSV needs rows of named fields")
                })
            })
            .collect(),
        _ => Err("CSV/TSV output needs an object or an array of objects".to_string()),
    }
}

fn scalar_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_yaml_toml_round_trip() {
        let source = r#"{"name":"Ada","age":36,"tags":["math","code"]}"#;
        let yaml = convert(source, DataFormat::Json, DataFormat::Yaml).unwrap();
        let toml = convert(source, DataFormat::Json, DataFormat::Toml).unwrap();
        let from_yaml = convert(&yaml, DataFormat::Yaml, DataFormat::Json).unwrap();
        let from_toml = convert(&toml, DataFormat::Toml, DataFormat::Json).unwrap();
        let expected: Value = serde_json::from_str(source).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&from_yaml).unwrap(), expected);
        assert_eq!(serde_json::from_str::<Value>(&from_toml).unwrap(), expected);
    }

    #[test]
    fn csv_to_json_uses_named_fields() {
        let json = convert(
            "name,age\nAda,36\nGrace,85\n",
            DataFormat::Csv,
            DataFormat::Json,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value[0]["name"], "Ada");
        assert_eq!(value[1]["age"], "85");
        let back = convert(&json, DataFormat::Json, DataFormat::Csv).unwrap();
        assert!(back.starts_with("name,age\n"));
        assert!(back.contains("Ada,36"));
    }

    #[test]
    fn tsv_uses_tabs() {
        let json = convert("name\tage\nAda\t36\n", DataFormat::Tsv, DataFormat::Json).unwrap();
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value[0]["age"], "36");
    }

    #[test]
    fn unrepresentable_shapes_are_errors_not_silent_rewrites() {
        let array = r#"[{"a":1},{"a":2}]"#;
        assert!(convert(array, DataFormat::Json, DataFormat::Toml).is_err());
        assert!(convert("just text", DataFormat::Csv, DataFormat::Json).is_ok());
        let value = convert("a,b\n1,2\n", DataFormat::Csv, DataFormat::Toml);
        assert!(value.is_err());
    }
}
