//! Read the site's public files once at startup. Request URLs are lookup
//! keys in this table and never become paths on the host filesystem.
use std::{collections::HashMap, fs, io, path::Path, sync::Arc};

pub struct Asset {
    pub mime: &'static str,
    pub bytes: Arc<[u8]>,
}

pub struct Site(HashMap<String, Asset>);

impl Site {
    pub fn load(root: &Path) -> io::Result<Self> {
        let mut site = Self(HashMap::new());
        site.add(root, "index.html", "text/html; charset=utf-8")?;
        site.add(root, "main.js", "text/javascript; charset=utf-8")?;
        site.directory(root, "resources")?;
        // The published resolved examples are convenient inputs for the API.
        // The rest of the scenarios directory holds offline comparison data.
        if root.join("scenarios").is_dir() {
            for entry in fs::read_dir(root.join("scenarios"))? {
                let entry = entry?;
                if entry.file_type()?.is_file()
                    && entry.path().extension().is_some_and(|e| e == "json")
                {
                    site.add(
                        root,
                        &format!("scenarios/{}", entry.file_name().to_string_lossy()),
                        "application/json",
                    )?;
                }
            }
        }
        Ok(site)
    }

    fn directory(&mut self, root: &Path, dir: &str) -> io::Result<()> {
        for entry in fs::read_dir(root.join(dir))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = format!("{dir}/{}", entry.file_name().to_string_lossy());
            if kind.is_dir() {
                self.directory(root, &name)?;
            } else if kind.is_file() {
                let mime = match name.rsplit('.').next().unwrap_or("") {
                    "js" | "mjs" => "text/javascript; charset=utf-8",
                    "css" => "text/css; charset=utf-8",
                    "wasm" => "application/wasm",
                    "json" => "application/json",
                    "woff2" => "font/woff2",
                    "svg" => "image/svg+xml",
                    "png" => "image/png",
                    _ => continue,
                };
                self.add(root, &name, mime)?;
            }
        }
        Ok(())
    }

    fn add(&mut self, root: &Path, name: &str, mime: &'static str) -> io::Result<()> {
        let bytes = fs::read(root.join(name))?.into();
        self.0.insert(format!("/{name}"), Asset { mime, bytes });
        Ok(())
    }

    pub fn get(&self, path: &str) -> Option<&Asset> {
        self.0.get(if path == "/" { "/index.html" } else { path })
    }
}
