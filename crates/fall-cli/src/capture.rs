//! Native producer for the dense scalar, XYZ and variable-polyline subset of
//! FALLCAP 1.0. Compress each 128-frame group immediately. Only compressed
//! groups remain in memory while waiting for the last solver time and events.
use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use std::io::{self, Write};

struct Field {
    owner: Option<usize>,
    path: Vec<String>,
    shape: String,
    values: Vec<f64>,
    vertices: Vec<u32>,
}

struct Group {
    first: u32,
    count: u32,
    start: f64,
    end: f64,
    raw_bytes: u32,
    gzip: Vec<u8>,
}

pub struct Capture {
    pub manifest: Value,
    fields: Vec<Field>,
    groups: Vec<Group>,
    count: u32,
    pending: u32,
    start: f64,
    end: f64,
}

impl Capture {
    pub fn frame_count(&self) -> u32 {
        self.count
    }

    /// The recorder always emits the same named objects and fields. A cleared
    /// guide is still hardware. Remeshing only changes a polyline's length.
    pub fn new(
        bodies: &[Value],
        scene: Value,
        input: Value,
        feature: &str,
    ) -> Result<Self, String> {
        let definitions: Value =
            serde_json::from_str(include_str!("../../../captures/codec/quantities.json")).unwrap();
        let ids: Vec<_> = bodies.iter().map(|b| &b["id"]).collect();
        let order: Vec<_> = (0..ids.len()).collect();
        let mut columns = Vec::new();
        let mut fields = Vec::new();
        let mut quantities = json!({});
        let mut add =
            |owner: Option<usize>, path: Vec<String>, key: String| -> Result<(), String> {
                let d = definitions[&key]
                    .as_array()
                    .ok_or_else(|| format!("unknown capture quantity {key}"))?;
                let shape = d[1].as_str().unwrap();
                let quantity = format!("ui.v1.{key}");
                quantities[&quantity] =
                    json!({"unit":d[0],"shape":shape,"meaning":d[2],"clock":"frame"});
                let idx = owner.map_or(-1, |i| i as i64);
                let constant = matches!(
                    key.as_str(),
                    "forces.averageWindow" | "runningMaxima.forceAvgWindow"
                );
                let desc = if constant {
                    json!({"constant":bodies[owner.unwrap()][&path[0]][&path[1]]})
                } else {
                    let slot = fields.len();
                    fields.push(Field {
                        owner,
                        path: path.clone(),
                        shape: shape.into(),
                        values: Vec::new(),
                        vertices: vec![0],
                    });
                    json!({"slot":slot,"kind":shape})
                };
                let mut desc = desc;
                desc["owner"] = json!(idx);
                desc["path"] = json!(path);
                desc["quantity"] = json!(quantity);
                columns.push(desc);
                Ok(())
            };
        add(None, vec!["time".into()], "time".into())?;
        for (i, b) in bodies.iter().enumerate() {
            for (section, entries) in b.as_object().unwrap() {
                let Some(entries) = entries.as_object() else {
                    continue;
                };
                for key in entries.keys() {
                    let mut meaning = format!("{section}.{key}");
                    if meaning == "forces.current" || meaning == "runningMaxima.force" {
                        let role = &scene["roles"][b["id"].as_str().unwrap()];
                        meaning.push_str(match (b["type"].as_str(), role.as_str()) {
                            (Some("rope"), Some("sling")) => ".sling",
                            (Some("rope"), _) => ".rope",
                            _ => ".point",
                        });
                    }
                    add(Some(i), vec![section.clone(), key.clone()], meaning)?;
                }
            }
        }
        for (i, b) in bodies.iter().enumerate() {
            for key in ["name", "type"] {
                columns.push(json!({"owner":i,"path":[key],"constant":b[key]}));
            }
        }
        let manifest = json!({"profile":"fall-replay-1","producer":{"engine":"fall-core","host":"fall-cli",
            "version":env!("CARGO_PKG_VERSION"),"target_os":std::env::consts::OS,"target_arch":std::env::consts::ARCH},
            "coordinates":{"axes":["away from wall","up","sideways along route"],"unit":"m"},
            "envelope":{"name":input["id"]},"ids":ids,"orders":[[0,order]],"columns":columns,
            "quantities":quantities,"presentation":{"defaults":"fall-ui-1"},"scene":scene,
            "requires":{"playback":[],"rerun":[feature]},"rerun":{"feature":feature,"input":input}});
        Ok(Self {
            manifest,
            fields,
            groups: Vec::new(),
            count: 0,
            pending: 0,
            start: 0.0,
            end: 0.0,
        })
    }

    pub fn push(&mut self, time: f64, bodies: &[Value]) -> Result<(), String> {
        if self.pending == 0 {
            self.start = time;
        }
        self.end = time;
        for field in &mut self.fields {
            let Some(owner) = field.owner else {
                field.values.push(time);
                continue;
            };
            let value = &bodies[owner][&field.path[0]][&field.path[1]];
            let scalar = |v: &Value| {
                v.as_f64()
                    .filter(|x| x.is_finite())
                    .ok_or("nonfinite capture sample")
            };
            let mut triple = |v: &Value| -> Result<(), String> {
                let a = v
                    .as_array()
                    .filter(|a| a.len() == 3)
                    .ok_or("invalid XYZ sample")?;
                for component in a {
                    field.values.push(scalar(component)?);
                }
                Ok(())
            };
            match field.shape.as_str() {
                "scalar" => field.values.push(scalar(value)?),
                "xyz" => triple(value)?,
                "polyline" => {
                    for p in value.as_array().ok_or("missing polyline")? {
                        triple(p)?;
                    }
                    field.vertices.push(
                        u32::try_from(field.values.len() / 3).map_err(|_| "too many vertices")?,
                    );
                }
                _ => return Err("unsupported column shape".into()),
            }
        }
        self.count = self.count.checked_add(1).ok_or("too many frames")?;
        self.pending += 1;
        if self.pending == 128 {
            self.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.pending == 0 {
            return Ok(());
        }
        let mut raw = Vec::new();
        for field in &mut self.fields {
            let offsets = field.shape == "polyline";
            let array_bytes = field.vertices.len() * 4;
            let size = field.values.len() * 8 + if offsets { 4 + array_bytes } else { 0 };
            raw.extend(length(size)?.to_le_bytes());
            if offsets {
                raw.extend(length(array_bytes)?.to_le_bytes());
                for &v in &field.vertices {
                    raw.extend(v.to_le_bytes());
                }
                field.vertices.truncate(1);
            }
            // Group equal byte positions of consecutive f64 words before gzip.
            for lane in 0..8 {
                raw.extend(field.values.iter().map(|v| v.to_le_bytes()[lane]));
            }
            field.values.clear();
        }
        let raw_bytes = reader_length(raw.len())?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(&raw)?;
        let gzip = encoder.finish()?;
        reader_length(gzip.len())?;
        self.groups.push(Group {
            first: self.count - self.pending,
            count: self.pending,
            start: self.start,
            end: self.end,
            raw_bytes,
            gzip,
        });
        self.pending = 0;
        Ok(())
    }

    pub fn write(mut self, out: &mut impl Write) -> io::Result<()> {
        self.flush()?;
        self.manifest["count"] = json!(self.count);
        let meta = serde_json::to_vec(&self.manifest)?;
        out.write_all(b"FALLCAP\0")?;
        out.write_all(&1u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&reader_length(meta.len())?.to_le_bytes())?;
        reader_length(self.groups.len().saturating_mul(32))?;
        out.write_all(&length(self.groups.len())?.to_le_bytes())?;
        out.write_all(&meta)?;
        for g in &self.groups {
            out.write_all(&g.first.to_le_bytes())?;
            out.write_all(&g.count.to_le_bytes())?;
            out.write_all(&g.start.to_le_bytes())?;
            out.write_all(&g.end.to_le_bytes())?;
            out.write_all(&length(g.gzip.len())?.to_le_bytes())?;
            out.write_all(&g.raw_bytes.to_le_bytes())?;
        }
        for g in self.groups {
            out.write_all(&g.gzip)?;
        }
        out.flush()
    }
}

fn length(n: usize) -> io::Result<u32> {
    u32::try_from(n).map_err(|_| io::Error::other("capture exceeds the format's size limit"))
}

fn reader_length(n: usize) -> io::Result<u32> {
    if n > 256 * 1024 * 1024 {
        return Err(io::Error::other(
            "capture section exceeds the reference reader's 256 MiB limit",
        ));
    }
    length(n)
}
