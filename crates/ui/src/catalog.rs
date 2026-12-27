//! Built-in 100% open-source (MIT) Free Live Wallpaper Catalog for `daiblos`.
//!
//! Enables every user — including users without a Steam Wallpaper Engine license — to browse,
//! install with one click, customize via `project.json` properties, and apply GPU-efficient
//! interactive live wallpapers immediately with zero external account or download errors.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// One entry in the built-in Free Open Catalog.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    /// Stable slug identifier (e.g. `"aurora-borealis"`).
    pub id: String,
    /// Display title.
    pub title: String,
    /// Author / license badge.
    pub author: String,
    /// Concise description.
    pub description: String,
    /// Wallpaper type (`"Web"`).
    pub wallpaper_type: String,
    /// Visual tags for filtering.
    pub tags: Vec<String>,
    /// True if this wallpaper reacts to system audio via WASAPI.
    pub audio_reactive: bool,
    /// Inline SVG data URI preview card.
    pub preview_data_uri: String,
    /// True if already installed into `%LOCALAPPDATA%\daiblos\catalog\<id>`.
    pub installed: bool,
}

/// Returns the local directory where 1-click Free Catalog wallpapers are installed
/// (`%LOCALAPPDATA%\daiblos\catalog`).
#[must_use]
#[cfg(windows)]
pub fn catalog_install_root() -> PathBuf {
    if let Some(root) = daiblos_scene::portable::app_data_dir() {
        return root.join("catalog");
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("daiblos").join("catalog")
}

/// Returns the local directory where 1-click Free Catalog wallpapers are installed
///
/// Linux sibling: the XDG base directory.
#[cfg(target_os = "linux")]
#[must_use]
pub fn catalog_install_root() -> PathBuf {
    let base = daiblos_scene::linux_paths::data_home().unwrap_or_else(std::env::temp_dir);
    base.join("daiblos").join("catalog")
}

/// Lists all built-in Free Open Catalog wallpapers, marking any already installed locally.
#[must_use]
pub fn list_free_catalog(installed_ids: &BTreeSet<String>) -> Vec<CatalogItem> {
    let root = catalog_install_root();
    BUILTIN_SPECS
        .iter()
        .map(|spec| {
            let on_disk = root.join(spec.id).join("project.json").is_file();
            CatalogItem {
                id: spec.id.to_string(),
                title: spec.title.to_string(),
                author: "daiblos Open Catalog (MIT)".to_string(),
                description: spec.description.to_string(),
                wallpaper_type: "Web".to_string(),
                tags: spec.tags.iter().map(|t| (*t).to_string()).collect(),
                audio_reactive: spec.audio_reactive,
                preview_data_uri: svg_to_data_uri(spec.preview_svg),
                installed: on_disk || installed_ids.contains(spec.id),
            }
        })
        .collect()
}

/// Installs a Free Open Catalog wallpaper by `id` into `%LOCALAPPDATA%\daiblos\catalog\<id>`
/// and returns the installed folder path (containing `project.json`, `index.html`, `preview.svg`).
pub fn install_catalog_wallpaper(id: &str) -> Result<(PathBuf, String), String> {
    install_catalog_wallpaper_into(&catalog_install_root(), id)
}

/// [`install_catalog_wallpaper`] into a folder under `root`.
pub fn install_catalog_wallpaper_into(root: &Path, id: &str) -> Result<(PathBuf, String), String> {
    let spec = BUILTIN_SPECS
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("unknown catalog wallpaper `{id}`"))?;

    let dir = root.join(spec.id);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create catalog dir `{}`: {e}", dir.display()))?;

    fs::write(dir.join("project.json"), spec.project_json)
        .map_err(|e| format!("failed to write project.json: {e}"))?;
    fs::write(dir.join("index.html"), spec.index_html)
        .map_err(|e| format!("failed to write index.html: {e}"))?;
    fs::write(dir.join("preview.svg"), spec.preview_svg)
        .map_err(|e| format!("failed to write preview.svg: {e}"))?;

    Ok((dir, spec.title.to_string()))
}

fn svg_to_data_uri(svg: &str) -> String {
    let mut encoded = String::with_capacity(svg.len() + 64);
    encoded.push_str("data:image/svg+xml;utf8,");
    for b in svg.bytes() {
        match b {
            b'#' => encoded.push_str("%23"),
            b'<' => encoded.push_str("%3C"),
            b'>' => encoded.push_str("%3E"),
            b'"' => encoded.push_str("%27"),
            b'\r' | b'\n' => encoded.push(' '),
            c if c.is_ascii() => encoded.push(c as char),
            c => {
                use std::fmt::Write as _;
                let _ = write!(&mut encoded, "%{c:02X}");
            }
        }
    }
    encoded
}

const CATALOG_PREVIEW_AURORA_BOREALIS: &str =
    include_str!("../frontend/catalog/previews/aurora-borealis.svg");
const CATALOG_PREVIEW_SYNTHWAVE_HORIZON: &str =
    include_str!("../frontend/catalog/previews/synthwave-horizon.svg");
const CATALOG_PREVIEW_BOKEH_DRIFT: &str =
    include_str!("../frontend/catalog/previews/bokeh-drift.svg");
const CATALOG_PREVIEW_AUDIO_ECLIPSE: &str =
    include_str!("../frontend/catalog/previews/audio-eclipse.svg");
const CATALOG_PREVIEW_ORBITAL_CONSTELLATION: &str =
    include_str!("../frontend/catalog/previews/orbital-constellation.svg");
const CATALOG_PREVIEW_MINIMAL_HORIZON_CLOCK: &str =
    include_str!("../frontend/catalog/previews/minimal-horizon-clock.svg");

struct BuiltinSpec {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    tags: &'static [&'static str],
    audio_reactive: bool,
    preview_svg: &'static str,
    project_json: &'static str,
    index_html: &'static str,
}

const BUILTIN_SPECS: &[BuiltinSpec] = &[
    BuiltinSpec {
        id: "aurora-borealis",
        title: "Northern Lights Aurora",
        description: "Flowing emerald and violet aurora curtains drifting over a twinkling starfield. Customizable colors, wave speed, and star density.",
        tags: &["Nature", "Relaxing", "Landscape", "Abstract"],
        audio_reactive: false,
        preview_svg: CATALOG_PREVIEW_AURORA_BOREALIS,
        project_json: r##"{
  "title": "Northern Lights Aurora",
  "type": "web",
  "file": "index.html",
  "preview": "preview.svg",
  "tags": ["Nature", "Relaxing", "Landscape"],
  "general": {
    "properties": {
      "schemecolor": { "order": 0, "text": "Primary Aurora Color", "type": "color", "value": "0.1 0.95 0.65" },
      "secondarycolor": { "order": 1, "text": "Secondary Aurora Color", "type": "color", "value": "0.52 0.32 0.96" },
      "speed": { "order": 2, "text": "Wave Speed", "type": "slider", "min": 0.2, "max": 3.0, "step": 0.1, "value": 1.0 },
      "stars": { "order": 3, "text": "Star Density", "type": "slider", "min": 20, "max": 260, "step": 10, "value": 120 }
    }
  }
}"##,
        index_html: r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body,canvas{margin:0;width:100%;height:100%;overflow:hidden;background:#040914;display:block}</style></head><body><canvas id="c"></canvas><script>
const c=document.getElementById("c"),ctx=c.getContext("2d");
let W=0,H=0,paused=false,t=0,last=performance.now();
let cfg={c1:[26,242,166],c2:[133,82,245],speed:1,stars:120};
let starList=[];
function parseCol(s){const p=String(s).split(" ").map(Number);return p.length>=3?p.slice(0,3).map(v=>Math.round(Math.max(0,Math.min(1,v))*255)):[26,242,166];}
function rebuildStars(){starList=Array.from({length:cfg.stars},()=>({x:Math.random(),y:Math.random()*0.72,r:0.6+Math.random()*1.7,p:Math.random()*6.28}));}
function resize(){W=c.width=innerWidth;H=c.height=innerHeight;}
addEventListener("resize",resize);resize();rebuildStars();
window.wallpaperPropertyListener={
  applyUserProperties(p){
    if(p.schemecolor)cfg.c1=parseCol(p.schemecolor.value);
    if(p.secondarycolor)cfg.c2=parseCol(p.secondarycolor.value);
    if(p.speed)cfg.speed=Number(p.speed.value)||1;
    if(p.stars){cfg.stars=Math.max(20,Math.min(300,Number(p.stars.value)||120));rebuildStars();}
  },
  setPaused(v){paused=!!v;if(!paused)last=performance.now();}
};
function draw(now){
  requestAnimationFrame(draw);
  if(paused)return;
  const dt=Math.min(0.05,(now-last)/1000);last=now;t+=dt*cfg.speed;
  const bg=ctx.createLinearGradient(0,0,0,H);
  bg.addColorStop(0,"#030814");bg.addColorStop(0.65,"#09172b");bg.addColorStop(1,"#040912");
  ctx.fillStyle=bg;ctx.fillRect(0,0,W,H);
  for(const s of starList){
    const a=0.35+0.65*(0.5+0.5*Math.sin(t*1.6+s.p));
    ctx.fillStyle=`rgba(230,242,255,${a.toFixed(2)})`;
    ctx.beginPath();ctx.arc(s.x*W,s.y*H,s.r,0,6.283);ctx.fill();
  }
  ctx.save();ctx.globalCompositeOperation="lighter";
  for(let b=0;b<4;b++){
    const phase=t*0.35+b*1.4;
    const baseY=H*(0.24+b*0.09);
    const col=b%2===0?cfg.c1:cfg.c2;
    const g=ctx.createLinearGradient(0,baseY-H*0.22,0,baseY+H*0.26);
    g.addColorStop(0,`rgba(${col[0]},${col[1]},${col[2]},0)`);
    g.addColorStop(0.45,`rgba(${col[0]},${col[1]},${col[2]},0.22)`);
    g.addColorStop(1,`rgba(${col[0]},${col[1]},${col[2]},0)`);
    ctx.fillStyle=g;ctx.beginPath();ctx.moveTo(0,H);
    for(let x=0;x<=W+40;x+=40){
      const nx=x/W;
      const y=baseY+Math.sin(nx*5.2+phase)*H*0.07+Math.cos(nx*9.1-phase*1.3)*H*0.035;
      ctx.lineTo(x,y);
    }
    ctx.lineTo(W,H);ctx.closePath();ctx.fill();
  }
  ctx.restore();
  ctx.fillStyle="#030710";ctx.beginPath();ctx.moveTo(0,H);
  ctx.lineTo(0,H*0.86);ctx.lineTo(W*0.18,H*0.76);ctx.lineTo(W*0.35,H*0.84);
  ctx.lineTo(W*0.58,H*0.73);ctx.lineTo(W*0.78,H*0.82);ctx.lineTo(W,H*0.77);ctx.lineTo(W,H);ctx.fill();
}
requestAnimationFrame(draw);
</script></body></html>"##,
    },
    BuiltinSpec {
        id: "synthwave-horizon",
        title: "Synthwave Sunset Grid",
        description: "Retro-futuristic glowing sunset over an infinite perspective neon grid with audio-reactive horizon pulse.",
        tags: &["Retro", "Cyberpunk", "Sci-Fi", "Music"],
        audio_reactive: true,
        preview_svg: CATALOG_PREVIEW_SYNTHWAVE_HORIZON,
        project_json: r##"{
  "title": "Synthwave Sunset Grid",
  "type": "web",
  "file": "index.html",
  "preview": "preview.svg",
  "tags": ["Retro", "Cyberpunk", "Music"],
  "general": {
    "supportsaudioprocessing": true,
    "properties": {
      "schemecolor": { "order": 0, "text": "Grid Neon Color", "type": "color", "value": "0.96 0.24 0.62" },
      "suncolor": { "order": 1, "text": "Sun Accent Color", "type": "color", "value": "1 0.78 0.28" },
      "speed": { "order": 2, "text": "Grid Speed", "type": "slider", "min": 0.2, "max": 3.0, "step": 0.1, "value": 1.0 }
    }
  }
}"##,
        index_html: r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body,canvas{margin:0;width:100%;height:100%;overflow:hidden;background:#0e031f;display:block}</style></head><body><canvas id="c"></canvas><script>
const c=document.getElementById("c"),ctx=c.getContext("2d");
let W=0,H=0,paused=false,t=0,last=performance.now(),bass=0;
let cfg={grid:[245,61,158],sun:[255,199,71],speed:1};
function parseCol(s){const p=String(s).split(" ").map(Number);return p.length>=3?p.slice(0,3).map(v=>Math.round(Math.max(0,Math.min(1,v))*255)):[245,61,158];}
function resize(){W=c.width=innerWidth;H=c.height=innerHeight;}
addEventListener("resize",resize);resize();
window.wallpaperPropertyListener={
  applyUserProperties(p){
    if(p.schemecolor)cfg.grid=parseCol(p.schemecolor.value);
    if(p.suncolor)cfg.sun=parseCol(p.suncolor.value);
    if(p.speed)cfg.speed=Number(p.speed.value)||1;
  },
  setPaused(v){paused=!!v;if(!paused)last=performance.now();}
};
window.wallpaperRegisterAudioListener(arr=>{
  if(!arr||arr.length<16)return;
  let sum=0;for(let i=0;i<10;i++)sum+=(arr[i]||0)+(arr[64+i]||0);
  bass=bass*0.75+Math.min(1,sum/10)*0.25;
});
function draw(now){
  requestAnimationFrame(draw);
  if(paused)return;
  const dt=Math.min(0.05,(now-last)/1000);last=now;t+=dt*cfg.speed;
  const hor=H*0.58;
  const sky=ctx.createLinearGradient(0,0,0,hor);
  sky.addColorStop(0,"#0d031d");sky.addColorStop(0.55,"#2c0b47");sky.addColorStop(1,`rgba(${cfg.grid[0]},${cfg.grid[1]},${cfg.grid[2]},0.42)`);
  ctx.fillStyle=sky;ctx.fillRect(0,0,W,hor);
  const r=Math.min(W,H)*(0.17+bass*0.035);
  const sg=ctx.createLinearGradient(W/2,hor-r*1.6,W/2,hor+r*0.2);
  sg.addColorStop(0,`rgb(${cfg.sun[0]},${cfg.sun[1]},${cfg.sun[2]})`);
  sg.addColorStop(0.65,`rgb(${cfg.grid[0]},${cfg.grid[1]},${cfg.grid[2]})`);
  sg.addColorStop(1,"#7e22ce");
  ctx.save();ctx.beginPath();ctx.arc(W/2,hor-r*0.35,r,0,6.283);ctx.clip();
  ctx.fillStyle=sg;ctx.fillRect(W/2-r,hor-r*1.4,r*2,r*2);
  ctx.fillStyle="#24083a";
  for(let i=0;i<6;i++){const sy=hor-r*0.18+i*r*0.12;ctx.fillRect(W/2-r,sy,r*2,2+i*1.6);}
  ctx.restore();
  ctx.fillStyle="#0a0216";ctx.fillRect(0,hor,W,H-hor);
  ctx.strokeStyle=`rgba(${cfg.grid[0]},${cfg.grid[1]},${cfg.grid[2]},0.75)`;ctx.lineWidth=1.5;
  const cols=16;
  for(let i=-cols;i<=cols;i++){
    ctx.beginPath();ctx.moveTo(W/2+i*W*0.04,hor);ctx.lineTo(W/2+i*W*0.26,H);ctx.stroke();
  }
  const rows=14,off=(t*0.85)%1;
  for(let i=0;i<rows;i++){
    const f=(i+off)/rows;const y=hor+Math.pow(f,2.35)*(H-hor);
    ctx.beginPath();ctx.moveTo(0,y);ctx.lineTo(W,y);ctx.stroke();
  }
  const glow=ctx.createLinearGradient(0,hor-18,0,hor+24);
  glow.addColorStop(0,"transparent");
  glow.addColorStop(0.5,`rgba(${cfg.grid[0]},${cfg.grid[1]},${cfg.grid[2]},${0.45+bass*0.4})`);
  glow.addColorStop(1,"transparent");
  ctx.fillStyle=glow;ctx.fillRect(0,hor-18,W,42);
}
requestAnimationFrame(draw);
</script></body></html>"##,
    },
    BuiltinSpec {
        id: "bokeh-drift",
        title: "Golden Bokeh Drift",
        description: "Soft depth-of-field luminous bokeh orbs drifting smoothly across a dark velvet backdrop with mouse parallax.",
        tags: &["Abstract", "Relaxing"],
        audio_reactive: false,
        preview_svg: CATALOG_PREVIEW_BOKEH_DRIFT,
        project_json: r##"{
  "title": "Golden Bokeh Drift",
  "type": "web",
  "file": "index.html",
  "preview": "preview.svg",
  "tags": ["Abstract", "Relaxing"],
  "general": {
    "properties": {
      "schemecolor": { "order": 0, "text": "Primary Bokeh Color", "type": "color", "value": "0.96 0.58 0.08" },
      "accentcolor": { "order": 1, "text": "Accent Bokeh Color", "type": "color", "value": "0.99 0.85 0.32" },
      "count": { "order": 2, "text": "Orb Count", "type": "slider", "min": 15, "max": 90, "step": 5, "value": 42 },
      "speed": { "order": 3, "text": "Drift Speed", "type": "slider", "min": 0.2, "max": 2.5, "step": 0.1, "value": 1.0 }
    }
  }
}"##,
        index_html: r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body,canvas{margin:0;width:100%;height:100%;overflow:hidden;background:#080607;display:block}</style></head><body><canvas id="c"></canvas><script>
const c=document.getElementById("c"),ctx=c.getContext("2d");
let W=0,H=0,paused=false,mx=0.5,my=0.5,last=performance.now();
let cfg={c1:[245,148,20],c2:[252,217,82],count:42,speed:1};
let orbs=[];
function parseCol(s){const p=String(s).split(" ").map(Number);return p.length>=3?p.slice(0,3).map(v=>Math.round(Math.max(0,Math.min(1,v))*255)):[245,148,20];}
function rebuild(){orbs=Array.from({length:cfg.count},()=>{const z=0.2+Math.random()*0.8;return{x:Math.random(),y:Math.random(),z,r:(24+Math.random()*115)*z,vx:(-0.008-Math.random()*0.015)*z,vy:(Math.random()-0.5)*0.006,mix:Math.random(),p:Math.random()*6.28};});}
function resize(){W=c.width=innerWidth;H=c.height=innerHeight;}
addEventListener("resize",resize);addEventListener("mousemove",e=>{mx=e.clientX/Math.max(1,W);my=e.clientY/Math.max(1,H);});
resize();rebuild();
window.wallpaperPropertyListener={
  applyUserProperties(p){
    if(p.schemecolor)cfg.c1=parseCol(p.schemecolor.value);
    if(p.accentcolor)cfg.c2=parseCol(p.accentcolor.value);
    if(p.count){cfg.count=Math.max(10,Math.min(100,Number(p.count.value)||42));rebuild();}
    if(p.speed)cfg.speed=Number(p.speed.value)||1;
  },
  setPaused(v){paused=!!v;if(!paused)last=performance.now();}
};
function draw(now){
  requestAnimationFrame(draw);
  if(paused)return;
  const dt=Math.min(0.05,(now-last)/1000);last=now;
  ctx.fillStyle="#070506";ctx.fillRect(0,0,W,H);
  ctx.save();ctx.globalCompositeOperation="lighter";
  for(const o of orbs){
    o.x+=o.vx*dt*cfg.speed;o.y+=o.vy*dt*cfg.speed;o.p+=dt*0.9;
    if(o.x<-0.15)o.x=1.15;if(o.y<-0.15)o.y=1.15;if(o.y>1.15)o.y=-0.15;
    const px=o.x*W+(mx-0.5)*48*o.z,py=o.y*H+(my-0.5)*36*o.z;
    const r=o.r*(0.92+0.08*Math.sin(o.p));
    const col=[0,1,2].map(i=>Math.round(cfg.c1[i]+(cfg.c2[i]-cfg.c1[i])*o.mix));
    const a=0.14+0.26*(0.5+0.5*Math.sin(o.p*0.7));
    const g=ctx.createRadialGradient(px,py,r*0.15,px,py,r);
    g.addColorStop(0,`rgba(${col[0]},${col[1]},${col[2]},${(a*1.1).toFixed(3)})`);
    g.addColorStop(0.75,`rgba(${col[0]},${col[1]},${col[2]},${(a*0.65).toFixed(3)})`);
    g.addColorStop(1,`rgba(${col[0]},${col[1]},${col[2]},0)`);
    ctx.fillStyle=g;ctx.beginPath();ctx.arc(px,py,r,0,6.283);ctx.fill();
  }
  ctx.restore();
}
requestAnimationFrame(draw);
</script></body></html>"##,
    },
    BuiltinSpec {
        id: "audio-eclipse",
        title: "Audio Eclipse Visualizer",
        description: "Real-time 128-band WASAPI circular audio visualizer with smooth glowing spectrum bars and ambient pulse.",
        tags: &["Music", "Abstract", "Technology"],
        audio_reactive: true,
        preview_svg: CATALOG_PREVIEW_AUDIO_ECLIPSE,
        project_json: r##"{
  "title": "Audio Eclipse Visualizer",
  "type": "web",
  "file": "index.html",
  "preview": "preview.svg",
  "tags": ["Music", "Abstract", "Technology"],
  "general": {
    "supportsaudioprocessing": true,
    "properties": {
      "schemecolor": { "order": 0, "text": "Primary Ring Color", "type": "color", "value": "0.22 0.74 0.97" },
      "accentcolor": { "order": 1, "text": "Peak Glow Color", "type": "color", "value": "0.66 0.33 0.97" },
      "sensitivity": { "order": 2, "text": "Audio Sensitivity", "type": "slider", "min": 0.4, "max": 3.0, "step": 0.1, "value": 1.3 }
    }
  }
}"##,
        index_html: r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body,canvas{margin:0;width:100%;height:100%;overflow:hidden;background:#070a12;display:block}</style></head><body><canvas id="c"></canvas><script>
const c=document.getElementById("c"),ctx=c.getContext("2d");
let W=0,H=0,paused=false,rot=0,last=performance.now();
let cfg={c1:[56,189,248],c2:[168,85,247],sens:1.3};
const bars=new Float32Array(64),target=new Float32Array(64);
function parseCol(s){const p=String(s).split(" ").map(Number);return p.length>=3?p.slice(0,3).map(v=>Math.round(Math.max(0,Math.min(1,v))*255)):[56,189,248];}
function resize(){W=c.width=innerWidth;H=c.height=innerHeight;}
addEventListener("resize",resize);resize();
window.wallpaperPropertyListener={
  applyUserProperties(p){
    if(p.schemecolor)cfg.c1=parseCol(p.schemecolor.value);
    if(p.accentcolor)cfg.c2=parseCol(p.accentcolor.value);
    if(p.sensitivity)cfg.sens=Number(p.sensitivity.value)||1.3;
  },
  setPaused(v){paused=!!v;if(!paused)last=performance.now();}
};
window.wallpaperRegisterAudioListener(arr=>{
  if(!arr||arr.length<128)return;
  for(let i=0;i<64;i++)target[i]=Math.min(1.5,((arr[i]||0)+(arr[64+i]||0))*0.5*cfg.sens);
});
function draw(now){
  requestAnimationFrame(draw);
  if(paused)return;
  const dt=Math.min(0.05,(now-last)/1000);last=now;rot+=dt*0.14;
  ctx.fillStyle="#070a12";ctx.fillRect(0,0,W,H);
  let energy=0;
  for(let i=0;i<64;i++){bars[i]+=(target[i]-bars[i])*Math.min(1,dt*14);energy+=bars[i];}
  energy/=64;
  const cx=W/2,cy=H/2,baseR=Math.min(W,H)*(0.18+energy*0.03);
  const bg=ctx.createRadialGradient(cx,cy,baseR*0.2,cx,cy,baseR*2.4);
  bg.addColorStop(0,`rgba(${cfg.c2[0]},${cfg.c2[1]},${cfg.c2[2]},${0.18+energy*0.22})`);
  bg.addColorStop(1,"rgba(7,10,18,0)");
  ctx.fillStyle=bg;ctx.fillRect(0,0,W,H);
  ctx.save();ctx.translate(cx,cy);ctx.rotate(rot);
  for(let i=0;i<64;i++){
    const ang=(i/64)*Math.PI*2;
    const h=8+bars[i]*Math.min(W,H)*0.19;
    const tCol=Math.min(1,bars[i]);
    const col=[0,1,2].map(k=>Math.round(cfg.c1[k]+(cfg.c2[k]-cfg.c1[k])*tCol));
    ctx.strokeStyle=`rgb(${col[0]},${col[1]},${col[2]})`;
    ctx.lineWidth=Math.max(2,Math.min(W,H)*0.005);ctx.lineCap="round";
    ctx.beginPath();
    ctx.moveTo(Math.cos(ang)*baseR,Math.sin(ang)*baseR);
    ctx.lineTo(Math.cos(ang)*(baseR+h),Math.sin(ang)*(baseR+h));
    ctx.stroke();
  }
  ctx.beginPath();ctx.arc(0,0,baseR-3,0,6.283);ctx.fillStyle="#070a12";ctx.fill();
  ctx.strokeStyle=`rgba(${cfg.c1[0]},${cfg.c1[1]},${cfg.c1[2]},0.65)`;ctx.lineWidth=2;ctx.stroke();
  ctx.restore();
}
requestAnimationFrame(draw);
</script></body></html>"##,
    },
    BuiltinSpec {
        id: "orbital-constellation",
        title: "Constellation Mesh",
        description: "Interactive geometric particle network that gently links nearby stars and responds to your mouse cursor.",
        tags: &["Technology", "Abstract", "Sci-Fi"],
        audio_reactive: false,
        preview_svg: CATALOG_PREVIEW_ORBITAL_CONSTELLATION,
        project_json: r##"{
  "title": "Constellation Mesh",
  "type": "web",
  "file": "index.html",
  "preview": "preview.svg",
  "tags": ["Technology", "Abstract", "Sci-Fi"],
  "general": {
    "properties": {
      "schemecolor": { "order": 0, "text": "Node & Line Color", "type": "color", "value": "0.22 0.74 0.97" },
      "nodes": { "order": 1, "text": "Node Count", "type": "slider", "min": 25, "max": 120, "step": 5, "value": 65 },
      "speed": { "order": 2, "text": "Motion Speed", "type": "slider", "min": 0.2, "max": 2.5, "step": 0.1, "value": 0.9 }
    }
  }
}"##,
        index_html: r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body,canvas{margin:0;width:100%;height:100%;overflow:hidden;background:#080c15;display:block}</style></head><body><canvas id="c"></canvas><script>
const c=document.getElementById("c"),ctx=c.getContext("2d");
let W=0,H=0,paused=false,mx=-999,my=-999,last=performance.now();
let cfg={col:[56,189,248],nodes:65,speed:0.9},pts=[];
function parseCol(s){const p=String(s).split(" ").map(Number);return p.length>=3?p.slice(0,3).map(v=>Math.round(Math.max(0,Math.min(1,v))*255)):[56,189,248];}
function rebuild(){pts=Array.from({length:cfg.nodes},()=>({x:Math.random()*W,y:Math.random()*H,vx:(Math.random()-0.5)*34,vy:(Math.random()-0.5)*34,r:1.6+Math.random()*2.2}));}
function resize(){W=c.width=innerWidth;H=c.height=innerHeight;if(!pts.length)rebuild();}
addEventListener("resize",resize);addEventListener("mousemove",e=>{mx=e.clientX;my=e.clientY;});
resize();
window.wallpaperPropertyListener={
  applyUserProperties(p){
    if(p.schemecolor)cfg.col=parseCol(p.schemecolor.value);
    if(p.nodes){cfg.nodes=Math.max(20,Math.min(130,Number(p.nodes.value)||65));rebuild();}
    if(p.speed)cfg.speed=Number(p.speed.value)||0.9;
  },
  setPaused(v){paused=!!v;if(!paused)last=performance.now();}
};
function draw(now){
  requestAnimationFrame(draw);
  if(paused)return;
  const dt=Math.min(0.05,(now-last)/1000);last=now;
  ctx.fillStyle="#080c15";ctx.fillRect(0,0,W,H);
  const maxD=Math.min(W,H)*0.22;
  for(const p of pts){
    p.x+=p.vx*dt*cfg.speed;p.y+=p.vy*dt*cfg.speed;
    if(p.x<0||p.x>W)p.vx*=-1;if(p.y<0||p.y>H)p.vy*=-1;
  }
  for(let i=0;i<pts.length;i++){
    const a=pts[i];
    for(let j=i+1;j<pts.length;j++){
      const b=pts[j],d=Math.hypot(a.x-b.x,a.y-b.y);
      if(d<maxD){
        ctx.strokeStyle=`rgba(${cfg.col[0]},${cfg.col[1]},${cfg.col[2]},${((1-d/maxD)*0.38).toFixed(3)})`;
        ctx.lineWidth=1;ctx.beginPath();ctx.moveTo(a.x,a.y);ctx.lineTo(b.x,b.y);ctx.stroke();
      }
    }
    const dm=Math.hypot(a.x-mx,a.y-my);
    if(dm<maxD*1.15){
      ctx.strokeStyle=`rgba(${cfg.col[0]},${cfg.col[1]},${cfg.col[2]},${((1-dm/(maxD*1.15))*0.65).toFixed(3)})`;
      ctx.lineWidth=1.2;ctx.beginPath();ctx.moveTo(a.x,a.y);ctx.lineTo(mx,my);ctx.stroke();
    }
    ctx.fillStyle=`rgba(${cfg.col[0]},${cfg.col[1]},${cfg.col[2]},0.92)`;
    ctx.beginPath();ctx.arc(a.x,a.y,a.r,0,6.283);ctx.fill();
  }
}
requestAnimationFrame(draw);
</script></body></html>"##,
    },
    BuiltinSpec {
        id: "minimal-horizon-clock",
        title: "Minimalist Glass Clock",
        description: "Ultra-low-CPU ambient desktop clock with crisp typography, live date, and subtle breathing accent glow.",
        tags: &["Relaxing", "Abstract", "Technology"],
        audio_reactive: false,
        preview_svg: CATALOG_PREVIEW_MINIMAL_HORIZON_CLOCK,
        project_json: r##"{
  "title": "Minimalist Glass Clock",
  "type": "web",
  "file": "index.html",
  "preview": "preview.svg",
  "tags": ["Relaxing", "Abstract"],
  "general": {
    "properties": {
      "schemecolor": { "order": 0, "text": "Accent Glow Color", "type": "color", "value": "0.23 0.51 0.96" },
      "use24h": { "order": 1, "text": "24-Hour Format", "type": "bool", "value": true },
      "showseconds": { "order": 2, "text": "Show Seconds", "type": "bool", "value": false }
    }
  }
}"##,
        index_html: r##"<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;width:100%;height:100%;overflow:hidden;display:grid;place-items:center;font-family:"Segoe UI Variable","Segoe UI",sans-serif;background:#090d14;color:#f8fafc;user-select:none}
.wrap{text-align:center;position:relative;z-index:2}
#time{font-size:clamp(64px,11vw,148px);font-weight:250;letter-spacing:0.06em;line-height:1;font-variant-numeric:tabular-nums;text-shadow:0 12px 48px rgba(0,0,0,.45)}
#date{margin-top:16px;font-size:clamp(14px,1.6vw,22px);letter-spacing:0.24em;text-transform:uppercase;color:rgba(226,232,240,.68)}
#glow{position:fixed;width:54vmax;height:54vmax;border-radius:50%;filter:blur(90px);opacity:.22;pointer-events:none;transition:background .4s ease}
</style></head><body><div id="glow"></div><div class="wrap"><div id="time">00:00</div><div id="date"></div></div><script>
let cfg={accent:"rgb(59,130,246)",use24h:true,showSeconds:false},paused=false;
const timeEl=document.getElementById("time"),dateEl=document.getElementById("date"),glowEl=document.getElementById("glow");
function parseCol(s){const p=String(s).split(" ").map(Number);return p.length>=3?`rgb(${p.slice(0,3).map(v=>Math.round(Math.max(0,Math.min(1,v))*255)).join(",")})`:"rgb(59,130,246)";}
function tick(){
  if(paused)return;
  const d=new Date();
  let h=d.getHours(),ampm="";
  if(!cfg.use24h){ampm=h>=12?" PM":" AM";h=h%12||12;}
  const pad=n=>String(n).padStart(2,"0");
  timeEl.textContent=`${pad(h)}:${pad(d.getMinutes())}${cfg.showSeconds?":"+pad(d.getSeconds()):""}${ampm}`;
  dateEl.textContent=d.toLocaleDateString(undefined,{weekday:"long",month:"long",day:"numeric"});
  glowEl.style.background=`radial-gradient(circle, ${cfg.accent}, transparent 70%)`;
}
window.wallpaperPropertyListener={
  applyUserProperties(p){
    if(p.schemecolor)cfg.accent=parseCol(p.schemecolor.value);
    if(p.use24h!==undefined)cfg.use24h=Boolean(p.use24h.value);
    if(p.showseconds!==undefined)cfg.showSeconds=Boolean(p.showseconds.value);
    tick();
  },
  setPaused(v){paused=!!v;if(!paused)tick();}
};
tick();setInterval(tick,1000);
</script></body></html>"##,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_catalog_entries_have_valid_project_json_and_previews() {
        let items = list_free_catalog(&BTreeSet::new());
        assert!(items.len() >= 6);
        for spec in BUILTIN_SPECS {
            let proj = daiblos_scene::WallpaperProject::parse_str(spec.project_json)
                .unwrap_or_else(|e| panic!("invalid project.json for {}: {e}", spec.id));
            assert_eq!(proj.file, "index.html");
            assert!(spec.preview_svg.contains("<svg"));
        }
    }
}
