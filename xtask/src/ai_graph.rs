//! Generate the navigation graph using the same package selection and layer rules as `layers`.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

const GRAPH: &str = "docs/ai-graph.json";
const MAP: &str = "docs/ai-map.md";

pub(super) fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let check = match args {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err("usage: cargo xtask ai-graph [--check]".into()),
    };
    let expected = graph(&super::metadata()?)?;
    let path = root.join(GRAPH);
    if check {
        let contents = fs::read_to_string(&path).map_err(|e| format!("{GRAPH}: {e}"))?;
        check_snapshot(&contents, &expected)?;
        let map = fs::read_to_string(root.join(MAP)).map_err(|e| format!("{MAP}: {e}"))?;
        check_links(&root.join("docs"), &map)?;
        println!("{GRAPH} is current and local links in {MAP} resolve");
    } else {
        let contents = serde_json::to_string_pretty(&expected).map_err(|e| e.to_string())?;
        fs::write(path, format!("{contents}\n")).map_err(|e| format!("{GRAPH}: {e}"))?;
        println!("Updated {GRAPH}. Review {MAP} for changes to screens, commands and tests.");
    }
    Ok(())
}

fn check_snapshot(contents: &str, expected: &Value) -> Result<(), String> {
    let saved: Value = serde_json::from_str(contents).map_err(|e| format!("{GRAPH}: {e}"))?;
    if &saved != expected {
        return Err(format!("{GRAPH} is out of date. Run cargo xtask ai-graph and review the diff."));
    }
    Ok(())
}

/// The hand-maintained map uses inline Markdown links to repository files and directories.
fn check_links(docs: &Path, map: &str) -> Result<(), String> {
    for (i, line) in map.lines().enumerate() {
        for tail in line.split("](").skip(1) {
            let Some((target, _)) = tail.split_once(')') else { return Err(format!("{MAP}:{}: unclosed link", i + 1)) };
            let path = target.split_once('#').map_or(target, |(path, _)| path);
            if !path.is_empty() && !path.contains("://") && !docs.join(path).exists() {
                return Err(format!("{MAP}:{}: missing {path}", i + 1));
            }
        }
    }
    Ok(())
}

fn relative(root: &Path, path: &Value) -> Result<String, String> {
    let source = path.as_str().ok_or("missing Cargo path")?;
    let relative = Path::new(source).strip_prefix(root).map_err(|_| "Cargo path outside the workspace")?;
    Ok(relative.to_string_lossy().replace('\\', "/"))
}

fn entry(package: &Value) -> Result<&Value, String> {
    let targets = package["targets"].as_array().ok_or("missing Cargo targets")?;
    let library = targets.iter().find(|t| matches!(t["kind"][0].as_str(), Some("lib" | "rlib" | "cdylib" | "proc-macro")));
    library
        .or_else(|| targets.iter().find(|t| t["kind"][0] == "bin" && t["name"] == package["name"]))
        .ok_or_else(|| format!("no primary library or binary for {}", package["name"]))
}

fn graph(metadata: &Value) -> Result<Value, String> {
    let root = Path::new(metadata["workspace_root"].as_str().ok_or("missing Cargo workspace_root")?);
    let packages = metadata["packages"].as_array().ok_or("missing Cargo packages")?;
    let crates = super::workspace_crates(metadata);
    let mut incoming: BTreeMap<_, BTreeSet<String>> = crates.iter().map(|(name, _)| (name.clone(), BTreeSet::new())).collect();
    let mut outgoing = BTreeMap::new();
    let mut edges = 0usize;
    for (name, deps) in crates {
        let mut internal = BTreeSet::new();
        for dep in deps {
            if let Some(users) = incoming.get_mut(&dep) {
                users.insert(name.clone());
                internal.insert(dep);
            }
        }
        edges += internal.len();
        outgoing.insert(name, internal);
    }
    let mut nodes = BTreeMap::new();
    for package in packages {
        let name = package["name"].as_str().ok_or("missing Cargo package name")?;
        let Some(deps) = outgoing.get(name) else { continue };
        let layer = super::layer_of(name).ok_or_else(|| format!("add {name} to xtask LAYERS and docs/architecture.md"))?;
        let users = incoming.get(name).ok_or_else(|| format!("missing node for {name}"))?;
        let node = json!({
            "depends_on": deps,
            "entry": relative(root, &entry(package)?["src_path"])?,
            "layer": layer,
            "manifest": relative(root, &package["manifest_path"])?,
            "used_by": users,
        });
        nodes.insert(name, node);
    }
    Ok(json!({
        "edge_count": edges,
        "map": MAP,
        "package_count": nodes.len(),
        "packages": nodes,
        "schema_version": 1,
        "scope": "Direct internal normal and build dependencies across all targets and optional features. Excludes dev dependencies and xtask.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_both_directions_and_excludes_test_only_and_external_edges() {
        let md = json!({
            "workspace_root": "repo",
            "packages": [
                {"name": "xtask", "dependencies": []},
                {"name": "filmcraft", "manifest_path": "repo/apps/filmcraft/Cargo.toml",
                 "targets": [
                     {"kind": ["custom-build"], "src_path": "repo/apps/filmcraft/build.rs"},
                     {"kind": ["bin"], "name": "filmcraft", "src_path": "repo/apps/filmcraft/src/main.rs"}
                 ],
                 "dependencies": [
                     {"name": "filmcraft-engine", "kind": "build"},
                     {"name": "filmcraft-engine", "kind": null, "target": "cfg(windows)"},
                     {"name": "filmcraft-time", "kind": "dev"},
                     {"name": "serde_json", "kind": null}
                 ]},
                {"name": "filmcraft-engine", "manifest_path": "repo/crates/engine/Cargo.toml",
                 "targets": [{"kind": ["lib"], "src_path": "repo/crates/engine/src/lib.rs"}],
                 "dependencies": [{"name": "filmcraft-time", "kind": "build"}]},
                {"name": "filmcraft-time", "manifest_path": "repo/crates/time/Cargo.toml",
                 "targets": [{"kind": ["lib"], "src_path": "repo/crates/time/src/lib.rs"}], "dependencies": []}
            ]
        });
        let expected = graph(&md).unwrap();
        let packages = &expected["packages"];
        assert!(packages.get("xtask").is_none());
        assert_eq!(packages["filmcraft"]["entry"], "apps/filmcraft/src/main.rs");
        assert_eq!(packages["filmcraft"]["depends_on"], json!(["filmcraft-engine"]));
        assert_eq!(packages["filmcraft-engine"]["used_by"], json!(["filmcraft"]));
        assert_eq!(packages["filmcraft-time"]["used_by"], json!(["filmcraft-engine"]));
        assert_eq!(expected["edge_count"], 2);
        let saved = expected.to_string();
        check_snapshot(&saved, &expected).unwrap();
        let mut changed = md;
        changed["packages"][1]["dependencies"][2]["kind"] = Value::Null;
        assert!(check_snapshot(&saved, &graph(&changed).unwrap()).is_err());
    }

    #[test]
    fn checks_all_local_links_on_a_line() {
        let docs = tempfile::tempdir().unwrap();
        fs::write(docs.path().join("ok.md"), "").unwrap();
        check_links(docs.path(), "[valid](ok.md#section) [anchor](#more)").unwrap();
        let error = check_links(docs.path(), "[valid](ok.md) [missing](moved.md)").unwrap_err();
        assert!(error.contains("moved.md"));
    }
}
