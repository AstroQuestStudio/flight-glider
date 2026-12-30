//! Télémétrie du banc de référence (NG-09) : p50/p95/p99, 1 % min i/s, mémoire processus (RAM),
//! empreinte maillages/images (VRAM estimée des ressources chargées), temps de chargement froid/chaud
//! et export JSON structuré.

use std::fmt::Write as _;
use std::time::Instant;

use bevy::mesh::Indices;
use bevy::prelude::*;

/// Mémoire processus mesurée par le système d'exploitation (MiB).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessMem {
    pub rss_mib: f64,
    pub peak_rss_mib: f64,
}

#[cfg(windows)]
pub fn process_memory_mib() -> ProcessMem {
    #[repr(C)]
    #[allow(non_snake_case)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut core::ffi::c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut pmc = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc,
            std::mem::size_of::<ProcessMemoryCounters>() as u32,
        )
    };
    if ok != 0 {
        const MIB: f64 = 1024.0 * 1024.0;
        ProcessMem {
            rss_mib: pmc.WorkingSetSize as f64 / MIB,
            peak_rss_mib: pmc.PeakWorkingSetSize as f64 / MIB,
        }
    } else {
        ProcessMem::default()
    }
}

#[cfg(not(windows))]
pub fn process_memory_mib() -> ProcessMem {
    #[cfg(target_os = "linux")]
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        let mut rss_kib = 0.0;
        let mut peak_kib = 0.0;
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                rss_kib = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0);
            } else if let Some(rest) = line.strip_prefix("VmHWM:") {
                peak_kib = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0);
            }
        }
        return ProcessMem {
            rss_mib: rss_kib / 1024.0,
            peak_rss_mib: peak_kib / 1024.0,
        };
    }
    ProcessMem::default()
}

/// Chronomètres de préparation et d'entrée en vol (froid vs chaud).
#[derive(Resource, Clone, Debug)]
pub struct LoadTiming {
    pub prepare_ms: f64,
    pub seed: u64,
    pub glider: String,
    pub site: String,
    pub flight_enter: Option<Instant>,
    pub first_frame_ms: Option<f64>,
    pub terrain_ready_ms: Option<f64>,
}

impl Default for LoadTiming {
    fn default() -> Self {
        Self {
            prepare_ms: 0.0,
            seed: 0,
            glider: String::new(),
            site: String::new(),
            flight_enter: None,
            first_frame_ms: None,
            terrain_ready_ms: None,
        }
    }
}

/// Statistiques de latence d'image (ms) et cadence (i/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStats {
    pub count: usize,
    pub duration_s: f64,
    pub mean_ms: f64,
    pub avg_fps: f64,
    pub low_1pct_ms: f64,
    pub low_1pct_fps: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

impl FrameStats {
    pub fn from_samples(samples_ms: &[f64], duration_s: f64) -> Option<Self> {
        let mut s: Vec<f64> = samples_ms
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .collect();
        if s.is_empty() {
            return None;
        }
        s.sort_by(f64::total_cmp);
        let n = s.len();
        let pct = |p: f64| s[((n - 1) as f64 * p).round() as usize];
        let mean_ms = s.iter().sum::<f64>() / n as f64;
        let worst_n = (n / 100).max(1);
        let low_1pct_ms = s[n - worst_n..].iter().sum::<f64>() / worst_n as f64;
        Some(Self {
            count: n,
            duration_s,
            mean_ms,
            avg_fps: 1000.0 / mean_ms,
            low_1pct_ms,
            low_1pct_fps: 1000.0 / low_1pct_ms,
            p50_ms: pct(0.50),
            p95_ms: pct(0.95),
            p99_ms: pct(0.99),
            max_ms: s[n - 1],
        })
    }
}

/// Taille des ressources GPU chargées dans les registres Bevy (images + tampons de sommets/indices).
#[derive(Clone, Copy, Debug, Default)]
pub struct AssetsMem {
    pub images_mib: f64,
    pub meshes_mib: f64,
    pub image_count: usize,
    pub mesh_count: usize,
}

pub fn assets_memory_mib(images: &Assets<Image>, meshes: &Assets<Mesh>) -> AssetsMem {
    let mut img_bytes = 0usize;
    let mut image_count = 0usize;
    for (_, img) in images.iter() {
        image_count += 1;
        if let Some(data) = &img.data {
            img_bytes += data.len();
        }
    }
    let mut mesh_bytes = 0usize;
    let mut mesh_count = 0usize;
    for (_, mesh) in meshes.iter() {
        mesh_count += 1;
        if mesh
            .asset_usage
            .contains(bevy::asset::RenderAssetUsages::MAIN_WORLD)
        {
            for (_, attr) in mesh.attributes() {
                mesh_bytes += attr.get_bytes().len();
            }
            if let Some(idx) = mesh.indices() {
                mesh_bytes += match idx {
                    Indices::U16(v) => v.len() * 2,
                    Indices::U32(v) => v.len() * 4,
                };
            }
        }
    }
    const MIB: f64 = 1024.0 * 1024.0;
    AssetsMem {
        images_mib: img_bytes as f64 / MIB,
        meshes_mib: mesh_bytes as f64 / MIB,
        image_count,
        mesh_count,
    }
}

/// Rapport complet sérialisable en JSON pour comparaison reproductible entre builds et commits.
pub struct BenchReport {
    pub label: String,
    pub run_kind: String,
    pub seed: u64,
    pub glider: String,
    pub site: String,
    pub res: (u32, u32),
    pub quality: String,
    pub aa: String,
    pub stats: FrameStats,
    pub mem: ProcessMem,
    pub assets: AssetsMem,
    pub terrain_chunks: usize,
    pub world_entities: u32,
    pub prepare_ms: f64,
    pub first_frame_ms: f64,
    pub terrain_ready_ms: Option<f64>,
    pub adapter_name: String,
    pub adapter_backend: String,
    pub adapter_type: String,
    pub adapter_driver: String,
    pub cpu_scopes_ms: Vec<(String, f64, u64)>,
    pub render_cpu_passes_ms: Vec<(String, f64)>,
    pub gpu_passes_ms: Vec<(String, f64)>,
    /// Preuve de soumission de la forêt (`--attendre-terrain`, forêt active).
    pub forest_proof: Option<crate::foret_preuve::RapportForet>,
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl BenchReport {
    pub fn to_json(&self) -> String {
        let mut o = String::from("{\n");
        let _ = writeln!(o, "  \"label\": {},", json_escape(&self.label));
        let _ = writeln!(o, "  \"run_kind\": {},", json_escape(&self.run_kind));
        let _ = writeln!(o, "  \"seed\": {},", self.seed);
        let _ = writeln!(o, "  \"glider\": {},", json_escape(&self.glider));
        let _ = writeln!(o, "  \"site\": {},", json_escape(&self.site));
        let _ = writeln!(o, "  \"resolution\": [{}, {}],", self.res.0, self.res.1);
        let _ = writeln!(o, "  \"quality\": {},", json_escape(&self.quality));
        let _ = writeln!(o, "  \"aa\": {},", json_escape(&self.aa));
        let _ = writeln!(o, "  \"load\": {{");
        let _ = writeln!(o, "    \"prepare_ms\": {:.3},", self.prepare_ms);
        let _ = writeln!(o, "    \"first_frame_ms\": {:.3},", self.first_frame_ms);
        match self.terrain_ready_ms {
            Some(v) => {
                let _ = writeln!(o, "    \"terrain_ready_ms\": {:.3}", v);
            }
            None => {
                let _ = writeln!(o, "    \"terrain_ready_ms\": null");
            }
        }
        let _ = writeln!(o, "  }},");
        let _ = writeln!(o, "  \"frames\": {{");
        let _ = writeln!(o, "    \"count\": {},", self.stats.count);
        let _ = writeln!(o, "    \"duration_s\": {:.3},", self.stats.duration_s);
        let _ = writeln!(o, "    \"mean_ms\": {:.3},", self.stats.mean_ms);
        let _ = writeln!(o, "    \"avg_fps\": {:.2},", self.stats.avg_fps);
        let _ = writeln!(o, "    \"low_1pct_ms\": {:.3},", self.stats.low_1pct_ms);
        let _ = writeln!(o, "    \"low_1pct_fps\": {:.2},", self.stats.low_1pct_fps);
        let _ = writeln!(o, "    \"p50_ms\": {:.3},", self.stats.p50_ms);
        let _ = writeln!(o, "    \"p95_ms\": {:.3},", self.stats.p95_ms);
        let _ = writeln!(o, "    \"p99_ms\": {:.3},", self.stats.p99_ms);
        let _ = writeln!(o, "    \"max_ms\": {:.3}", self.stats.max_ms);
        let _ = writeln!(o, "  }},");
        if let Some(p) = &self.forest_proof {
            let _ = writeln!(o, "  \"forest_proof\": {},", p.to_json());
        }
        let _ = writeln!(o, "  \"memory\": {{");
        let _ = writeln!(o, "    \"rss_mib\": {:.2},", self.mem.rss_mib);
        let _ = writeln!(o, "    \"peak_rss_mib\": {:.2},", self.mem.peak_rss_mib);
        let _ = writeln!(
            o,
            "    \"assets_images_mib\": {:.2},",
            self.assets.images_mib
        );
        let _ = writeln!(
            o,
            "    \"assets_meshes_mib\": {:.2},",
            self.assets.meshes_mib
        );
        let _ = writeln!(o, "    \"image_count\": {},", self.assets.image_count);
        let _ = writeln!(o, "    \"mesh_count\": {},", self.assets.mesh_count);
        let _ = writeln!(o, "    \"terrain_chunks\": {},", self.terrain_chunks);
        let _ = writeln!(o, "    \"world_entities\": {}", self.world_entities);
        let _ = writeln!(o, "  }},");
        let _ = writeln!(o, "  \"gpu\": {{");
        let _ = writeln!(o, "    \"name\": {},", json_escape(&self.adapter_name));
        let _ = writeln!(
            o,
            "    \"backend\": {},",
            json_escape(&self.adapter_backend)
        );
        let _ = writeln!(o, "    \"type\": {},", json_escape(&self.adapter_type));
        let _ = writeln!(o, "    \"driver\": {}", json_escape(&self.adapter_driver));
        let _ = writeln!(o, "  }},");
        let _ = writeln!(o, "  \"cpu_scopes_ms_per_frame\": [");
        let frames = self.stats.count.max(1) as f64;
        for (i, (name, total_ms, calls)) in self.cpu_scopes_ms.iter().enumerate() {
            let comma = if i + 1 < self.cpu_scopes_ms.len() {
                ","
            } else {
                ""
            };
            let _ = writeln!(
                o,
                "    {{\"name\": {}, \"ms_per_frame\": {:.4}, \"calls\": {}}}{}",
                json_escape(name),
                total_ms / frames,
                calls,
                comma
            );
        }
        let _ = writeln!(o, "  ],");
        let _ = writeln!(o, "  \"render_cpu_passes_ms\": [");
        for (i, (name, ms)) in self.render_cpu_passes_ms.iter().enumerate() {
            let comma = if i + 1 < self.render_cpu_passes_ms.len() {
                ","
            } else {
                ""
            };
            let _ = writeln!(
                o,
                "    {{\"name\": {}, \"ms\": {:.4}}}{}",
                json_escape(name),
                ms,
                comma
            );
        }
        let _ = writeln!(o, "  ],");
        let _ = writeln!(o, "  \"gpu_passes_ms\": [");
        for (i, (name, ms)) in self.gpu_passes_ms.iter().enumerate() {
            let comma = if i + 1 < self.gpu_passes_ms.len() {
                ","
            } else {
                ""
            };
            let _ = writeln!(
                o,
                "    {{\"name\": {}, \"ms\": {:.4}}}{}",
                json_escape(name),
                ms,
                comma
            );
        }
        let _ = writeln!(o, "  ]");
        o.push_str("}\n");
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ng09_statistiques_et_1pct_low_deterministes() {
        let mut samples = vec![10.0; 99];
        samples.push(50.0);
        let st = FrameStats::from_samples(&samples, 10.0).expect("stats valides");
        assert_eq!(st.count, 100);
        assert!((st.p50_ms - 10.0).abs() < 1e-6);
        assert!((st.max_ms - 50.0).abs() < 1e-6);
        assert!((st.low_1pct_ms - 50.0).abs() < 1e-6);
        assert!((st.low_1pct_fps - 20.0).abs() < 1e-6);
    }

    #[test]
    fn ng09_memoire_processus_et_json_valides() {
        let mem = process_memory_mib();
        #[cfg(windows)]
        {
            assert!(mem.rss_mib > 1.0, "RSS attendue > 1 MiB : {:?}", mem);
            assert!(
                mem.peak_rss_mib >= mem.rss_mib,
                "pic RAM >= RAM courante : {:?}",
                mem
            );
        }
        let stats = FrameStats::from_samples(&[16.0, 17.0, 20.0], 1.0).unwrap();
        let report = BenchReport {
            label: "test \"quote\"".into(),
            run_kind: "cold".into(),
            seed: 42,
            glider: "ask21".into(),
            site: "corbas".into(),
            res: (1280, 720),
            quality: "moyen".into(),
            aa: "smaa-haut".into(),
            stats,
            mem,
            assets: AssetsMem::default(),
            terrain_chunks: 12,
            world_entities: 100,
            prepare_ms: 120.5,
            first_frame_ms: 45.0,
            terrain_ready_ms: Some(320.0),
            adapter_name: "Test GPU".into(),
            adapter_backend: "Vulkan".into(),
            adapter_type: "IntegratedGpu".into(),
            adapter_driver: "1.0".into(),
            cpu_scopes_ms: vec![("scope\\a".into(), 12.0, 3)],
            render_cpu_passes_ms: vec![],
            gpu_passes_ms: vec![],
            forest_proof: None,
        };
        let json = report.to_json();
        assert!(json.contains("\"seed\": 42"));
        assert!(json.contains("\"low_1pct_fps\":"));
        assert!(json.contains("\"test \\\"quote\\\"\""));
        assert!(json.contains("\"scope\\\\a\""));
    }
}
