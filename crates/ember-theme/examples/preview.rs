//! Writes a self-contained HTML page previewing every built-in theme.
//!
//!     cargo run -p ember-theme --example preview -- out/preview.html

use ember_theme::contrast::check_contrast;
use ember_theme::css::css_declarations;
use ember_theme::presets::all_presets;
use std::path::{Path, PathBuf};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "out/preview.html".into()));
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("create output folder");
    }
    // Wallpaper paths in the page are relative to the page itself.
    let depth = out.parent().map(|p| p.components().count()).unwrap_or(0);
    let up = "../".repeat(depth);
    let wall_root = format!("{up}assets/wallpapers/");

    let mut sections = String::new();
    for t in all_presets() {
        let issues = check_contrast(&t.palette);
        let badge = if issues.is_empty() {
            "<span class=\"badge ok\">AA ✓</span>".to_string()
        } else {
            let list: Vec<String> =
                issues.iter().map(|i| format!("{}/{} {:.2}", i.fg.key(), i.bg.key(), i.ratio)).collect();
            format!("<span class=\"badge bad\">{}</span>", esc(&list.join(", ")))
        };
        let swatches: String = t
            .palette
            .iter()
            .map(|(r, c)| {
                format!(
                    "<div class=\"sw\" title=\"{k} {h}\"><i style=\"background:{h}\"></i><span>{k}</span></div>",
                    k = r.key(),
                    h = c.to_hex()
                )
            })
            .collect();
        let wall = t
            .wallpaper
            .default
            .as_ref()
            .and_then(|d| t.wallpaper.items.iter().find(|i| &i.id == d))
            .map(|i| format!("--wall:url('{}{}');", wall_root, esc(&i.path)))
            .unwrap_or_default();
        let has_wall = if wall.is_empty() { "" } else { " has-wall" };
        sections.push_str(&format!(
            r#"<section class="theme{has_wall}" style="{vars}{wall}">
  <header><h2>{name}</h2><span class="meta">{app} · {mood}</span>{badge}</header>
  <div class="stage">
    <div class="card">
      <p class="eyebrow">CPU · Turbo</p>
      <p class="big">72<small>°C</small></p>
      <p class="body">Fans holding at 4 300 rpm. Everything's cool.</p>
      <p class="sub">GPU 61 °C · 3 800 rpm</p>
      <div class="row"><button class="btn">Apply</button><button class="ghost">Reset</button></div>
      <div class="bar"><i></i></div>
    </div>
    <div class="chips"><span class="ok">Success</span><span class="warn">Warning</span><span class="err">Danger</span><span class="a2">Accent 2</span></div>
  </div>
  <div class="swatches">{swatches}</div>
</section>
"#,
            vars = esc(&css_declarations(&t).replace('\n', " ")),
            name = esc(&t.meta.name),
            app = format!("{:?}", t.meta.appearance).to_lowercase(),
            mood = format!("{:?}", t.meta.mood).to_lowercase(),
        ));
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Ember — theme preview</title>
<style>
*{{box-sizing:border-box}} body{{margin:0;background:#0b0b10;color:#ddd;font:14px/1.5 system-ui,sans-serif;padding:32px}}
h1{{font-weight:600;margin:0 0 4px}} .lead{{color:#999;margin:0 0 28px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(420px,1fr));gap:20px}}
.theme{{position:relative;border-radius:calc(var(--ember-radius-card) + 6px);overflow:hidden;background:var(--ember-base);color:var(--ember-text);font-family:var(--ember-font-ui);border:1px solid rgb(var(--ember-surface1-rgb)/.6)}}
.theme.has-wall::before{{content:"";position:absolute;inset:0;background:var(--wall) center/cover;opacity:1}}
.theme.has-wall::after{{content:"";position:absolute;inset:0;background:rgb(var(--ember-crust-rgb)/var(--ember-overlay-dim))}}
.theme>*{{position:relative;z-index:1}}
header{{display:flex;align-items:center;gap:10px;padding:16px 18px 0}}
h2{{font-size:16px;margin:0;font-weight:var(--ember-heading-weight)}} .meta{{color:var(--ember-subtext0);font-size:12px;flex:1}}
.badge{{font-size:11px;padding:2px 8px;border-radius:99px}} .badge.ok{{background:rgb(var(--ember-success-rgb)/.18);color:var(--ember-success)}} .badge.bad{{background:rgb(var(--ember-danger-rgb)/.2);color:var(--ember-danger)}}
.stage{{display:flex;gap:14px;align-items:flex-end;padding:16px 18px}}
.card{{flex:1;background:rgb(var(--ember-surface0-rgb)/var(--ember-card-opacity));backdrop-filter:blur(var(--ember-blur));border:var(--ember-border-width) solid rgb(var(--ember-surface1-rgb)/.7);border-radius:var(--ember-radius-card);padding:14px 16px}}
.eyebrow{{margin:0;font-size:11px;letter-spacing:.08em;text-transform:uppercase;color:var(--ember-subtext1)}}
.big{{margin:2px 0;font:700 40px/1 var(--ember-font-mono);letter-spacing:var(--ember-num-tracking);color:var(--ember-text)}} .big small{{font-size:16px;color:var(--ember-subtext0)}}
.body{{margin:6px 0 2px;color:var(--ember-text)}} .sub{{margin:0;color:var(--ember-subtext1);font-size:12px}}
.row{{display:flex;gap:8px;margin-top:12px}}
.btn{{background:var(--ember-accent);color:var(--ember-on-accent);border:0;border-radius:var(--ember-radius-button);padding:7px 14px;font-weight:600;cursor:pointer;transition:transform var(--ember-dur) var(--ember-ease)}} .btn:hover{{transform:translateY(-2px)}}
.ghost{{background:transparent;color:var(--ember-text);border:1px solid var(--ember-surface2);border-radius:var(--ember-radius-button);padding:7px 14px}}
.bar{{height:4px;border-radius:4px;background:var(--ember-surface1);margin-top:14px;overflow:hidden}} .bar i{{display:block;height:100%;width:72%;background:linear-gradient(90deg,var(--ember-accent),var(--ember-accent2))}}
.chips{{display:flex;flex-direction:column;gap:6px;font-size:12px}} .chips span{{padding:3px 10px;border-radius:99px;background:rgb(var(--ember-base-rgb)/.75)}}
.ok{{color:var(--ember-success)}} .warn{{color:var(--ember-warning)}} .err{{color:var(--ember-danger)}} .a2{{color:var(--ember-accent2)}}
.swatches{{display:grid;grid-template-columns:repeat(9,1fr);gap:4px;padding:0 18px 16px;background:linear-gradient(transparent,rgb(var(--ember-base-rgb)/.85) 30%)}}
.sw{{display:flex;flex-direction:column;align-items:center;font-size:9px;color:var(--ember-subtext0);min-width:0}} .sw i{{width:100%;height:18px;border-radius:5px;border:1px solid rgb(var(--ember-text-rgb)/.12)}} .sw span{{overflow:hidden;text-overflow:ellipsis;max-width:100%}}
</style></head><body>
<h1>Ember themes</h1><p class="lead">All 23 built-in presets, in gallery order. Catppuccin cards show your default wallpaper behind the UI.</p>
<div class="grid">
{sections}</div></body></html>
"#
    );
    std::fs::write(&out, html).expect("write preview");
    println!("wrote {}", Path::new(&out).display());
}
