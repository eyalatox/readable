use std::fs;
use std::io;
use std::path::PathBuf;

use clap::Parser;
use serde::Serialize;
use serde_json::Value as JsonValue;
use xmltree::{Element, EmitterConfig};

#[derive(Parser, Debug)]
#[command(name = "readable")]
#[command(about = "Pretty-print structured files with tab indentation")]
struct Cli {
    /// Input file to pretty-format
    input: PathBuf,
}

#[derive(Debug)]
enum AppError {
    Io(io::Error),
    UnsupportedFormat,
    Json(serde_json::Error),
    Xml(xmltree::Error),
    XmlParse(xmltree::ParseError),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "failed reading input file: {err}"),
            Self::UnsupportedFormat => {
                write!(f, "unsupported format; expected JSON, YAML, TOML, or XML")
            }
            Self::Json(err) => write!(f, "failed formatting data: {err}"),
            Self::Xml(err) => write!(f, "failed writing XML: {err}"),
            Self::XmlParse(err) => write!(f, "failed parsing XML: {err}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<io::Error> for AppError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl From<xmltree::Error> for AppError {
    fn from(value: xmltree::Error) -> Self {
        Self::Xml(value)
    }
}

impl From<xmltree::ParseError> for AppError {
    fn from(value: xmltree::ParseError) -> Self {
        Self::XmlParse(value)
    }
}

fn pretty_json(value: &JsonValue) -> Result<String, AppError> {
    let mut buf = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut serializer = serde_json::Serializer::with_formatter(&mut buf, formatter);
    value.serialize(&mut serializer)?;
    Ok(String::from_utf8(buf).expect("serde_json only writes UTF-8"))
}

fn pretty_xml(input: &str) -> Result<String, AppError> {
    let root = Element::parse(input.as_bytes())?;
    let mut output = Vec::new();
    let config = EmitterConfig::new()
        .perform_indent(true)
        .indent_string("\t")
        .write_document_declaration(false);
    root.write_with_config(&mut output, config)?;
    Ok(String::from_utf8(output).expect("xmltree only writes UTF-8"))
}

fn is_structured(value: &JsonValue) -> bool {
    matches!(value, JsonValue::Object(_) | JsonValue::Array(_))
}

fn format_structured_text(input: &str) -> Result<String, AppError> {
    if let Ok(value) = serde_json::from_str::<JsonValue>(input) {
        if is_structured(&value) {
            return pretty_json(&value);
        }
    }

    if let Ok(value) = toml::from_str::<toml::Value>(input) {
        let json_value = serde_json::to_value(value)?;
        return pretty_json(&json_value);
    }

    if let Ok(pretty) = pretty_xml(input) {
        return Ok(pretty);
    }

    if let Ok(value) = serde_yml::from_str::<JsonValue>(input) {
        if is_structured(&value) {
            return pretty_json(&value);
        }
    }

    Err(AppError::UnsupportedFormat)
}

fn run() -> Result<(), AppError> {
    let cli = Cli::parse();
    let raw = fs::read_to_string(cli.input)?;
    let formatted = format_structured_text(&raw)?;
    println!("{formatted}");
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::format_structured_text;

    #[test]
    fn formats_json_with_tabs() {
        let output = format_structured_text(r#"{"a":{"b":1}}"#).expect("json should parse");
        assert_eq!(output, "{\n\t\"a\": {\n\t\t\"b\": 1\n\t}\n}");
    }

    #[test]
    fn formats_yaml_as_pretty_json_with_tabs() {
        let output = format_structured_text("a:\n  b: 1\n").expect("yaml should parse");
        assert_eq!(output, "{\n\t\"a\": {\n\t\t\"b\": 1\n\t}\n}");
    }

    #[test]
    fn formats_toml_as_pretty_json_with_tabs() {
        let output = format_structured_text("a = { b = 1 }\n").expect("toml should parse");
        assert_eq!(output, "{\n\t\"a\": {\n\t\t\"b\": 1\n\t}\n}");
    }

    #[test]
    fn formats_xml_with_tabs() {
        let output =
            format_structured_text("<root><child>value</child></root>").expect("xml should parse");
        assert_eq!(output, "<root>\n\t<child>value</child>\n</root>");
    }

    #[test]
    fn rejects_unsupported_input() {
        let err = format_structured_text("not a structured format")
            .err()
            .expect("plain text should fail");
        assert_eq!(
            err.to_string(),
            "unsupported format; expected JSON, YAML, TOML, or XML"
        );
    }
}
