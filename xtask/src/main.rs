use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde_json::Value;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("verify");
    match cmd {
        "check-arch" => check_arch(),
        "snapshot" => run_snapshots(),
        "verify" => run_verify(),
        other => bail!("unknown xtask subcommand '{other}'. Use: check-arch | snapshot | verify"),
    }
}

fn allowed_workspace_deps() -> BTreeMap<&'static str, &'static [&'static str]> {
    let mut m = BTreeMap::new();
    m.insert("kiban-types", &[][..]);
    m.insert("kiban-chess", &["kiban-types"][..]);
    m.insert("kiban-shogi", &["kiban-types"][..]);
    m.insert("kiban-storage", &["kiban-types"][..]);
    m.insert(
        "kiban-protocol",
        &["kiban-types", "kiban-chess", "kiban-shogi"][..],
    );
    m.insert(
        "kiban-engine",
        &["kiban-types", "kiban-chess", "kiban-shogi"][..],
    );
    m.insert(
        "kiban-render",
        &["kiban-types", "kiban-chess", "kiban-shogi"][..],
    );
    m.insert(
        "kiban-app",
        &[
            "kiban-types",
            "kiban-chess",
            "kiban-shogi",
            "kiban-protocol",
            "kiban-engine",
            "kiban-storage",
            "kiban-render",
        ][..],
    );
    m.insert(
        "xtask",
        &[
            "kiban-types",
            "kiban-chess",
            "kiban-shogi",
            "kiban-protocol",
            "kiban-render",
        ][..],
    );
    m
}

fn check_arch() -> Result<()> {
    println!("=== [xtask check-arch] Verifying ARCHITECTURE.md crate DAG ===");
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .context("failed to run cargo metadata")?;
    if !output.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let meta: Value = serde_json::from_slice(&output.stdout)?;
    let packages = meta
        .get("packages")
        .and_then(Value::as_array)
        .context("missing packages array in cargo metadata")?;
    let rules = allowed_workspace_deps();
    let mut violations = Vec::new();

    for pkg in packages {
        let name = pkg.get("name").and_then(Value::as_str).unwrap_or("");
        let Some(allowed) = rules.get(name) else {
            violations.push(format!(
                "Unregistered workspace crate '{name}'. Add its layer rule in ARCHITECTURE.md and xtask/src/main.rs."
            ));
            continue;
        };
        if let Some(deps) = pkg.get("dependencies").and_then(Value::as_array) {
            for dep in deps {
                let dep_name = dep.get("name").and_then(Value::as_str).unwrap_or("");
                if rules.contains_key(dep_name) && !allowed.contains(&dep_name) {
                    violations.push(format!(
                        "Forbidden dependency: '{name}' -> '{dep_name}'. Remediation: move shared types to 'kiban-types' or update ARCHITECTURE.md via ADR."
                    ));
                }
            }
        }
    }

    if !violations.is_empty() {
        for v in &violations {
            eprintln!("  [VIOLATION] {v}");
        }
        bail!("{} architectural DAG violation(s) found", violations.len());
    }
    println!(
        "  [OK]   All {} workspace crates strictly obey ARCHITECTURE.md DAG.",
        packages.len()
    );
    Ok(())
}

fn run_snapshots() -> Result<()> {
    println!(
        "=== [xtask snapshot] Rendering 5 headless HyDE UI PNG scenes (zero display server) ==="
    );
    let out_dir = Path::new("target/harness-snapshots");
    let paths =
        kiban_render::headless::generate_all_snapshots(out_dir).map_err(|e| anyhow::anyhow!(e))?;
    for path in paths {
        let bytes = std::fs::read(&path)?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            bail!("{} is not a valid PNG", path.display());
        }
        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let reader = decoder.read_info()?;
        let info = reader.info();
        if info.width < 800 || info.height < 600 {
            bail!(
                "{} dimensions too small: {}x{}",
                path.display(),
                info.width,
                info.height
            );
        }
        println!(
            "  [OK]   {} ({}x{}, {} bytes)",
            path.display(),
            info.width,
            info.height,
            bytes.len()
        );
    }
    Ok(())
}

fn run_cmd(label: &str, args: &[&str]) -> Result<()> {
    println!("=== [xtask verify] {label} ===");
    let status = Command::new("cargo")
        .args(args)
        .status()
        .with_context(|| format!("failed to execute cargo {}", args.join(" ")))?;
    if !status.success() {
        bail!("step '{label}' failed with status {status}");
    }
    Ok(())
}

fn run_verify() -> Result<()> {
    run_cmd(
        "cargo fmt --all -- --check",
        &["fmt", "--all", "--", "--check"],
    )?;
    run_cmd(
        "cargo clippy --workspace --all-targets -- -D warnings",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    check_arch()?;
    run_cmd("cargo test --workspace", &["test", "--workspace"])?;
    run_snapshots()?;
    println!("=== [xtask verify] ALL HARNESS GATES PASSED ===");
    Ok(())
}
