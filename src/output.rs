use clap::ValueEnum;
use serde_json::Value;
use unicode_width::UnicodeWidthStr;

use crate::error::{Result, other};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Json,
    Text,
    Table,
}

pub fn json(value: &Value) -> Result<String> {
    let mut out = serde_json::to_string_pretty(value).map_err(|error| other(error.to_string()))?;
    out.push('\n');
    Ok(out)
}

fn scalar(value: &Value) -> String {
    match value {
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::String(string) => string.clone(),
        other => other.to_string(),
    }
}

fn cell_lines(value: &Value) -> Vec<String> {
    let rendered = match value {
        Value::Array(items) => items.iter().map(scalar).collect::<Vec<_>>().join("\n"),
        value => scalar(value),
    };
    let rendered = rendered.replace('\t', "    ");
    let lines: Vec<String> = rendered.lines().map(str::to_string).collect();
    if lines.is_empty() {
        vec![String::new()]
    } else {
        lines
    }
}

/// Renders a flat object whose fields are scalars or arrays of scalars.
pub fn table(title: &str, value: &Value) -> String {
    let rows: Vec<(&str, Vec<String>)> = value
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, value)| (key.as_str(), cell_lines(value)))
        .collect();
    let key_width = rows.iter().map(|(key, _)| key.width()).max().unwrap_or(0);
    let value_width = rows
        .iter()
        .flat_map(|(_, lines)| lines.iter().map(|line| line.width()))
        .max()
        .unwrap_or(0);
    let inner = (key_width + value_width + 5).max(title.width() + 2);
    let value_width = inner - key_width - 5;
    let left = (inner - title.width()) / 2;
    let border = format!(
        "+{}+{}+\n",
        "-".repeat(key_width + 2),
        "-".repeat(value_width + 2)
    );
    let mut out = format!(
        "{}\n|{}{}{}|\n{border}",
        "-".repeat(inner + 2),
        " ".repeat(left),
        title,
        " ".repeat(inner - title.width() - left)
    );
    // A README can have many lines, so rows share one padding string.
    let spaces = " ".repeat(key_width.max(value_width));
    for (key, lines) in &rows {
        for (index, line) in lines.iter().enumerate() {
            let key = if index == 0 { *key } else { "" };
            out.push_str("| ");
            out.push_str(key);
            out.push_str(&spaces[..key_width - key.width()]);
            out.push_str(" | ");
            out.push_str(line);
            out.push_str(&spaces[..value_width - line.width()]);
            out.push_str(" |\n");
        }
    }
    out.push_str(&border);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn table_aligns_wide_characters() {
        let out = table("Review", &json!({"Body": "本文\nab"}));
        let widths: Vec<usize> = out.lines().map(UnicodeWidthStr::width).collect();
        assert!(widths.windows(2).all(|pair| pair[0] == pair[1]), "{out}");
    }
}
