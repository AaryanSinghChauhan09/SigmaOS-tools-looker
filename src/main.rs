//! SigmaOS-tools-looker — LookML resolver CLI.
//!
//! Commands:
//!   views <file.lookml>                    list parsed views + fields
//!   sql <file.lookml> <view> <field>...    generate SELECT for fields

use std::io::Write;
use std::process::ExitCode;
use SigmaOS_tools_looker::lookml::parse_views;

fn out(s: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{s}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!(
            "usage: sigmaos-tools-looker views <file.lookml> | sql <file.lookml> <view> <field>..."
        );
        return ExitCode::from(2);
    }
    let file = &args[1];
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error reading {file}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let views = match parse_views(&text) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("parse error: {e}");
            return ExitCode::FAILURE;
        }
    };
    match args[0].as_str() {
        "views" => {
            for v in &views {
                out(&format!("view {} (table {})", v.name, v.sql_table_name));
                for f in &v.fields {
                    match f {
                        SigmaOS_tools_looker::LookMlField::Dimension { name, column } => {
                            out(&format!("  dimension {name} -> {column}"));
                        }
                        SigmaOS_tools_looker::LookMlField::Measure { name, agg, column } => {
                            out(&format!("  measure {name} ({agg:?}) -> {column}"));
                        }
                    }
                }
            }
            ExitCode::SUCCESS
        }
        "sql" => {
            if args.len() < 4 {
                eprintln!("usage: sigmaos-tools-looker sql <file.lookml> <view> <field>...");
                return ExitCode::from(2);
            }
            let view_name = &args[2];
            let fields: Vec<&str> = args[3..].iter().map(String::as_str).collect();
            let Some(view) = views.iter().find(|v| v.name == *view_name) else {
                eprintln!("view {view_name} not found");
                return ExitCode::FAILURE;
            };
            match view.generate_sql(&fields) {
                Ok(sql) => {
                    out(&sql);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("unknown command: {}", args[0]);
            ExitCode::from(2)
        }
    }
}
