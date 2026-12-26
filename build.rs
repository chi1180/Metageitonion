use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

fn main() -> Result<()> {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    let ui_src = manifest_dir.join("data").join("ui");
    let ui_out = out_dir.join("ui");
    std::fs::create_dir_all(&ui_out)?;

    println!("cargo:rerun-if-changed={}", ui_src.display());

    let mut ui_files: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(&ui_src).context("Could not read data/ui")? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("blp") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", path.display());
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("Invalid Blueprint file name")?
            .to_string();
        let dest = ui_out.join(format!("{stem}.ui"));
        compile_blueprint(&path, &dest)?;
        ui_files.push((format!("{stem}.ui"), dest));
    }
    ui_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gresources>\n  <gresource prefix=\"/io/github/chihiro/Metageitonion\">\n",
    );
    for (alias, _) in &ui_files {
        xml.push_str(&format!(
            "    <file preprocess=\"xml-stripblanks\" alias=\"ui/{alias}\">{alias}</file>\n"
        ));
    }
    let icon = manifest_dir
        .join("data")
        .join("icons")
        .join("hicolor")
        .join("scalable")
        .join("apps")
        .join("io.github.chihiro.Metageitonion.svg");
    if icon.exists() {
        println!("cargo:rerun-if-changed={}", icon.display());
        xml.push_str(
            "    <file alias=\"icons/scalable/apps/io.github.chihiro.Metageitonion.svg\">io.github.chihiro.Metageitonion.svg</file>\n",
        );
    }
    xml.push_str("  </gresource>\n</gresources>\n");

    let xml_path = out_dir.join("resources.gresource.xml");
    std::fs::write(&xml_path, xml)?;
    let target = out_dir.join("resources.gresource");
    let status = Command::new("glib-compile-resources")
        .arg("--sourcedir")
        .arg(&ui_out)
        .arg("--sourcedir")
        .arg(manifest_dir.join("data/icons/hicolor/scalable/apps"))
        .arg("--target")
        .arg(&target)
        .arg(&xml_path)
        .status()
        .context("Could not run glib-compile-resources")?;
    if !status.success() {
        bail!("glib-compile-resources failed");
    }
    Ok(())
}

fn compile_blueprint(src: &Path, dest: &Path) -> Result<()> {
    let status = Command::new("blueprint-compiler")
        .arg("compile")
        .arg("--output")
        .arg(dest)
        .arg(src)
        .status()
        .with_context(|| format!("Could not run blueprint-compiler: {}", src.display()))?;
    if !status.success() {
        bail!("Failed to compile Blueprint: {}", src.display());
    }
    Ok(())
}
