//! Minimal LookML parser: `view:` blocks with `dimension:`/`measure:`
//! fields, covering the common SigmaOS-relevant subset.
//!
//! Supported syntax:
//!   view: name {
//!     sql_table_name: schema.table ;;
//!     dimension: field_name { sql: ${TABLE}.column ;; }
//!     measure: field_name { type: sum sql: ${TABLE}.amount ;; }
//!   }
//!
//! `#` comments, `;;` terminators, and `${TABLE}` substitution are handled.
//! Fields without `sql:` fall back to their own name as the column.

use crate::{AggregationType, LookMlField, LookMlView};

/// Parse all `view:` blocks in LookML text.
pub fn parse_views(text: &str) -> Result<Vec<LookMlView>, String> {
    let cleaned = strip_comments(text);
    let mut views = Vec::new();
    let mut rest = cleaned.as_str();
    while let Some(start) = rest.find("view:") {
        let after = &rest[start + 5..];
        let Some(open) = after.find('{') else { break };
        let name = after[..open].trim().trim_end_matches(':').trim();
        if name.is_empty() {
            return Err("view with empty name".to_string());
        }
        let body_start = start + 5 + open + 1;
        let Some(body_end) = find_matching(&cleaned, body_start) else {
            return Err(format!("view {name}: unclosed block"));
        };
        let body = &cleaned[body_start..body_end];
        views.push(parse_view(name, body)?);
        rest = &cleaned[body_end + 1..];
    }
    Ok(views)
}

fn strip_comments(text: &str) -> String {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Find the `}` matching the `{` just before `pos` (pos is index after `{`).
fn find_matching(text: &str, pos: usize) -> Option<usize> {
    let mut depth = 1i32;
    for (i, c) in text[pos..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(pos + i);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_view(name: &str, body: &str) -> Result<LookMlView, String> {
    let table = extract_param(body, "sql_table_name")
        .map(|s| s.trim_matches('"').trim_matches('\'').to_string())
        .unwrap_or_else(|| name.to_string());
    let mut fields = Vec::new();
    // find dimension:/measure: blocks at any depth inside the view body
    for kind in ["dimension", "measure"] {
        let mut rest = body;
        while let Some(idx) = rest.find(&format!("{kind}:")) {
            let after = &rest[idx + kind.len() + 1..];
            let Some(open) = after.find('{') else { break };
            let fname = after[..open].trim();
            let bstart = idx + kind.len() + 1 + open + 1;
            let Some(bend) = find_matching(rest, bstart) else {
                return Err(format!("view {name}: unclosed {kind} {fname}"));
            };
            let fbody = &rest[bstart..bend];
            let sql = extract_param(fbody, "sql")
                .map(|s| resolve_table(&s, &table))
                .unwrap_or_else(|| fname.to_string());
            if kind == "dimension" {
                fields.push(LookMlField::Dimension {
                    name: fname.to_string(),
                    column: sql,
                });
            } else {
                let agg = match extract_param(fbody, "type").as_deref() {
                    Some("sum") => AggregationType::Sum,
                    Some("average") | Some("avg") => AggregationType::Average,
                    Some("count") | Some("count_distinct") => AggregationType::Count,
                    other => {
                        return Err(format!(
                            "view {name}: measure {fname}: unsupported type {other:?}"
                        ))
                    }
                };
                fields.push(LookMlField::Measure {
                    name: fname.to_string(),
                    agg,
                    column: sql,
                });
            }
            rest = &rest[bend + 1..];
        }
    }
    Ok(LookMlView::new(name, &table, fields))
}

/// Extract the value of `key:` inside a block body (up to `;;` or newline).
fn extract_param(body: &str, key: &str) -> Option<String> {
    let pat = format!("{key}:");
    let idx = body.find(&pat)?;
    let rest = &body[idx + pat.len()..];
    // value runs to ';;' or end of line, whichever comes first
    let end = match (rest.find(";;"), rest.find('\n')) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => rest.len(),
    };
    let val = rest[..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn resolve_table(sql: &str, table: &str) -> String {
    sql.replace("${TABLE}", table)
}
