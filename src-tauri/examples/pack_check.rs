// Offline contract check for an Aether style source pack.
//
//     cargo run --manifest-path src-tauri/Cargo.toml --example pack_check -- <pack.json>
//
// It runs the pack through the same parser, sandbox and row validation the app
// uses, without opening the desktop app, and names the exact rule a result
// breaks. Nothing here fetches the network: only the package's own code does,
// and only inside the sandbox, so a source that talks to a live site will
// report whatever that site returns on the day.
//
// Checked per entry:
//   pack        every field parse_pack requires, with the reason for any drop
//   manifest    apiVersion, capability, legal kind and mediaOrigins
//   resolve     pstream.resolve for a film and for an episode
//   embed       pstream.embed for every link resolve returned
//   rows        public https, inside mediaOrigins, declared kind, allowlisted
//               header keys, caption origins
//   coverage    at least one playable file came out of the whole pack

use std::collections::HashMap;
use std::fs;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use marquee_lib::ext::aether;
use marquee_lib::ext::host::{self, ExtLogger, ExtStorage, HostLimits};
use marquee_lib::ext::manifest::ExtensionOp;
use marquee_lib::ext::package::ExtPackage;
use marquee_lib::ext::result;

#[derive(Default)]
struct MemoryStorage {
    map: Mutex<HashMap<String, String>>,
}

impl ExtStorage for MemoryStorage {
    fn get(&self, key: &str) -> marquee_lib::error::AppResult<Option<String>> {
        let map = self
            .map
            .lock()
            .map_err(|_| marquee_lib::error::AppError::extension_invalid("storage lock"))?;
        Ok(map.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> marquee_lib::error::AppResult<()> {
        let mut map = self
            .map
            .lock()
            .map_err(|_| marquee_lib::error::AppError::extension_invalid("storage lock"))?;
        map.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn remove(&self, key: &str) -> marquee_lib::error::AppResult<()> {
        let mut map = self
            .map
            .lock()
            .map_err(|_| marquee_lib::error::AppError::extension_invalid("storage lock"))?;
        map.remove(key);
        Ok(())
    }
}

#[derive(Default)]
struct Capture {
    lines: Mutex<Vec<String>>,
}

impl ExtLogger for Capture {
    fn log(&self, level: &str, message: &str) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.push(format!("{level}: {message}"));
        }
    }
}

struct Report {
    failures: usize,
    playable: usize,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: pack_check <pack.json>");
        return ExitCode::from(2);
    }
    let path = &args[1];

    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("pack_check: cannot read {path}: {error}");
            return ExitCode::from(2);
        }
    };

    println!("Pack: {path}");

    let (entries, dropped, warnings) = match aether::parse_pack(&text) {
        Ok(parsed) => parsed,
        Err(error) => {
            println!();
            println!("pack .......... FAIL: {}", error.message);
            return ExitCode::FAILURE;
        }
    };

    println!(
        "pack .......... {} usable entr{}, {} dropped",
        entries.len(),
        if entries.len() == 1 { "y" } else { "ies" },
        dropped
    );
    for warning in &warnings {
        println!("              - {warning}");
    }
    if entries.is_empty() {
        println!();
        println!("Nothing to check: no entry survived pack validation.");
        return ExitCode::FAILURE;
    }

    let mut report = Report {
        failures: dropped,
        playable: 0,
    };

    for entry in &entries {
        println!();
        println!(
            "== {} {} ({}) ==",
            entry.id,
            entry.version,
            entry.kinds.join(",")
        );

        let (manifest, code) = match aether::entry_to_manifest(entry) {
            Ok(built) => built,
            Err(error) => {
                println!("manifest ...... FAIL: {}", error.message);
                report.failures += 1;
                continue;
            }
        };
        println!(
            "manifest ...... ok  api {}  capability pstream  legal {}  {} host rule(s)",
            manifest.api_version,
            manifest.legal.kind.as_str(),
            manifest.permissions.media_origins.len(),
        );

        let package = ExtPackage {
            manifest,
            code,
            icon_present: false,
        };

        for (label, args) in [
            (
                "resolve film ",
                json!({ "tmdbId": 1726, "type": "movie", "title": "The Great Train Robbery", "year": 1903 }),
            ),
            (
                "resolve episode",
                json!({ "tmdbId": 1396, "type": "series", "season": 1, "episode": 1, "title": "Breaking Bad", "year": 2008 }),
            ),
        ] {
            let Some(stage) = check(
                &package,
                ExtensionOp::PstreamResolve,
                &args,
                label,
                &mut report,
            ) else {
                continue;
            };
            report.playable += stage.value.streams.len();
            for (index, link) in stage.value.embeds.iter().enumerate() {
                let embed_args = json!({
                    "url": link,
                    "tmdbId": if label.contains("episode") { 1396 } else { 1726 },
                    "type": if label.contains("episode") { "series" } else { "movie" },
                    "season": 1,
                    "episode": 1,
                });
                let label = format!("  embed[{index}]    ");
                if let Some(embedded) = check(
                    &package,
                    ExtensionOp::PstreamEmbed,
                    &embed_args,
                    &label,
                    &mut report,
                ) {
                    report.playable += embedded.value.streams.len();
                }
            }
        }
    }

    println!();
    if report.playable == 0 {
        println!(
            "coverage ...... FAIL: the pack resolved no playable file. A source that \
             returns only links needs pstream.embed, and a source that returns \
             nothing never searched."
        );
        report.failures += 1;
    } else {
        println!(
            "coverage ...... ok  {} playable file(s) across the pack",
            report.playable
        );
    }

    println!();
    if report.failures == 0 {
        println!("PASS  every contract rule held.");
        ExitCode::SUCCESS
    } else {
        println!("FAIL  {} problem(s) named above.", report.failures);
        ExitCode::FAILURE
    }
}

/// Run one operation and report every rule the result breaks. Returns the
/// validated rows only when the whole result passed.
fn check(
    package: &ExtPackage,
    op: ExtensionOp,
    args: &Value,
    label: &str,
    report: &mut Report,
) -> Option<result::Validated<result::PstreamResult>> {
    let storage = Arc::new(MemoryStorage::default());
    let logger = Arc::new(Capture::default());
    let limits = HostLimits::for_op(op);

    let output = match host::run(package, op, args, storage, logger, &limits) {
        Ok(output) => output,
        Err(error) => {
            println!("{label} FAIL: {}", error.message);
            report.failures += 1;
            return None;
        }
    };

    match result::validate_pstream(package, &output.value) {
        Ok(validated) => {
            if validated.dropped > 0 {
                println!(
                    "{label} FAIL: {} row(s) dropped by row validation",
                    validated.dropped
                );
                for warning in &validated.warnings {
                    println!("                 - {warning}");
                }
                report.failures += validated.dropped;
            } else {
                println!(
                    "{label} ok  {} stream(s), {} link(s)",
                    validated.value.streams.len(),
                    validated.value.embeds.len()
                );
                for stream in &validated.value.streams {
                    let route = if stream.needs_proxy {
                        "loopback proxy"
                    } else {
                        "direct"
                    };
                    println!(
                        "                 - {} {}  {}  {} caption(s)",
                        match stream.kind {
                            marquee_lib::ext::manifest::StreamKind::Mp4 => "mp4",
                            marquee_lib::ext::manifest::StreamKind::Hls => "hls",
                        },
                        short(&stream.url),
                        route,
                        stream.captions.len(),
                    );
                }
            }
            Some(validated)
        }
        Err(error) => {
            println!("{label} FAIL: {}", error.message);
            report.failures += 1;
            None
        }
    }
}

fn short(url: &str) -> String {
    let trimmed = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    if trimmed.len() <= 62 {
        trimmed.to_string()
    } else {
        format!("{}...", &trimmed[..59])
    }
}
