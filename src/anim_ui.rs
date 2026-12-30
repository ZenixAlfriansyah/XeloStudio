//! Panel Animasi, Graph Editor, dan gambar tulang.

use crate::anim::*;
use crate::anim::file_name;
use crate::animx::More;
use crate::app::*;
use crate::scene::*;
use crate::ui::*;
use macroquad::prelude::*;

const AXIS: [Color; 3] = [Color::new(0.96, 0.21, 0.32, 1.0), Color::new(0.44, 0.75, 0.11, 1.0), Color::new(0.18, 0.55, 0.93, 1.0)];

/// Isi tab Animasi.
pub fn rows(app: &App, out: &mut Vec<Row>) {
    let act = Act::Anim;
    let t = app.anim.timeline;
    if let Some(o) = app.active() {
        object_rows(app, o, out);
        crate::animx::object_rows(app, o, out);
    } else {
        out.push(one("+ Armature", act(AnimAct::AddArmature)));
    }
    out.push(Row::Section("Easing"));
    out.push(Row::Label("Dari key ini ke berikutnya".into()));
    for pair in [0, 2, 4, 6] {
        out.push(two(EASES[pair].0, act(AnimAct::Ease(pair)), EASES[pair + 1].0, act(AnimAct::Ease(pair + 1))));
    }
    out.push(two("Graph Editor", act(AnimAct::Graph), "Dope Sheet", act(AnimAct::Dope)));
    out.push(Row::Buttons(vec![("Auto Keyframe".into(), app.anim.auto, act(AnimAct::AutoKey))]));
    crate::animx::scene_rows(app, out);
    out.push(Row::Section("Video"));
    out.push(one(format!("Lebar video: {} px", app.anim.video_width), act(AnimAct::VideoSize)));
    let audio = &app.anim.audio;
    out.push(one(audio.name.as_deref().map_or_else(|| "Pilih lagu (MP3)".into(), file_name), act(AnimAct::AudioPick)));
    if audio.name.is_some() {
        out.push(Row::Value(format!("Lagu dari detik: {:.0}", audio.start), act(AnimAct::AudioStart(10)), act(AnimAct::AudioStart(-1)), act(AnimAct::AudioStart(1))));
        out.push(one("Hapus audio", act(AnimAct::AudioClear)));
    }
    crate::animx::lens_rows(app, out);
    out.push(one("Ekspor video MP4", act(AnimAct::ExportVideo)));
    out.push(Row::Section("Timeline"));
    for (k, (name, v, step)) in [("Mulai", t.start, 1), ("Akhir", t.end, 10), ("FPS", t.fps, 1)].into_iter().enumerate() {
        out.push(Row::Value(format!("{name}: {v}"), Act::Pad(Field::Time(k)), act(AnimAct::StepTime(k, -step)), act(AnimAct::StepTime(k, step))));
    }
}

/// Rig, shape key, dan constraint objek aktif.
fn object_rows(app: &App, o: &Object, out: &mut Vec<Row>) {
    let act = Act::Anim;
    out.push(Row::Section("Rig"));
    if let Some(r) = app.rig() {
        let bones = app.objects[r].armature.as_ref().map_or(0, |a| a.bones.len());
        let shown = app.anim.bone.min(bones.saturating_sub(1)) + 1;
        out.push(Row::Value(format!("Tulang {shown}/{bones}"), act(AnimAct::StepBone(1)), act(AnimAct::StepBone(-1)), act(AnimAct::StepBone(1))));
    }
    if o.armature.is_some() {
        out.push(Row::Buttons(vec![("Pose Mode".into(), app.mode_now() == Mode::Pose, act(AnimAct::PoseMode))]));
        out.push(Row::Buttons(vec![("IK (tarik ujung)".into(), app.anim.ik, act(AnimAct::Ik))]));
        if app.anim.ik {
            out.push(Row::Value(format!("Panjang rantai: {}", app.anim.ik_length), act(AnimAct::IkLength(1)), act(AnimAct::IkLength(-1)), act(AnimAct::IkLength(1))));
        }
        out.push(two("Buat target IK", act(AnimAct::IkTarget), "Lepas", act(AnimAct::IkClear)));
        out.push(two("Extrude tulang", act(AnimAct::ExtrudeBone), "Hapus", act(AnimAct::RemoveBone)));
        out.push(one("Reset pose", act(AnimAct::ResetPose)));
        crate::animx::rig_rows(app, o, out);
    } else if o.is_mesh() {
        if o.skin.is_some() {
            out.push(two("Ikat ulang", act(AnimAct::Bind), "Lepas", act(AnimAct::Unbind)));
            out.push(Row::Buttons(vec![("Weight Paint".into(), app.mode_now() == Mode::Weight, act(AnimAct::WeightMode))]));
        } else {
            out.push(one("Ikat ke armature", act(AnimAct::Bind)));
        }
        out.push(one("+ Armature", act(AnimAct::AddArmature)));
    }

    if o.is_mesh() && o.curve.is_none() && o.text.is_none() {
        out.push(Row::Section("Shape Key"));
        out.push(one("+ Shape key", act(AnimAct::AddShape)));
        for (k, s) in o.shapes.iter().enumerate() {
            out.push(Row::Label(s.name.clone()));
            out.push(Row::Value(format!("Nilai: {:.2}", s.value), Act::Pad(Field::ShapeValue(k)), act(AnimAct::StepShape(k, -0.1)), act(AnimAct::StepShape(k, 0.1))));
            let editing = o.editing_shape == Some(k);
            let edit = if editing { ("Selesai".to_string(), true, act(AnimAct::DoneShape)) } else { ("Edit".to_string(), false, act(AnimAct::EditShape(k))) };
            out.push(Row::Buttons(vec![edit, ("Key".into(), false, act(AnimAct::KeyShape(k))), ("Hapus".into(), false, act(AnimAct::RemoveShape(k)))]));
        }
    }

    out.push(Row::Section("Constraint"));
    for pair in [0, 2, 4] {
        out.push(two(CONSTRAINTS[pair].0, act(AnimAct::AddConstraint(pair)), CONSTRAINTS[pair + 1].0, act(AnimAct::AddConstraint(pair + 1))));
    }
    out.push(one(CONSTRAINTS[6].0, act(AnimAct::AddConstraint(6))));
    for (k, c) in o.constraints.iter().enumerate() {
        let kind = CONSTRAINTS.iter().find(|x| x.1 == c.kind).map_or("?", |x| x.0);
        out.push(Row::Label(format!("{}. {kind}", k + 1)));
        let target = app.objects.iter().find(|t| t.id == c.target).map_or("?", |t| t.name.as_str());
        out.push(one(format!("Target: {target}"), act(AnimAct::CycleTarget(k))));
        out.push(Row::Value(format!("Pengaruh: {:.2}", c.influence), Act::Pad(Field::Influence(k)), act(AnimAct::StepInfluence(k, -0.1)), act(AnimAct::StepInfluence(k, 0.1))));
        if c.kind == ConstraintKind::LimitDistance {
            out.push(Row::Value(format!("Jarak: {:.2}", c.distance), Act::Pad(Field::Distance(k)), act(AnimAct::StepDistance(k, -0.5)), act(AnimAct::StepDistance(k, 0.5))));
        }
        if c.kind == ConstraintKind::FollowPath {
            let more = |m| act(AnimAct::More(m));
            out.push(Row::Value(format!("Lama: {:.0} frame", c.distance), Act::Pad(Field::Distance(k)), act(AnimAct::StepDistance(k, -10.0)), act(AnimAct::StepDistance(k, 10.0))));
            out.push(Row::Value(format!("Mulai: frame {}", c.start), more(More::PathStart(k, 10)), more(More::PathStart(k, -1)), more(More::PathStart(k, 1))));
            out.push(Row::Buttons(vec![("Hadap arah jalan".into(), c.face, more(More::FacePath(k)))]));
        }
        out.push(one("Hapus constraint", act(AnimAct::RemoveConstraint(k))));
    }
}

/// Kanal yang tersedia untuk objek aktif, beserta namanya.
fn channels(app: &App) -> Vec<(String, Channel)> {
    let Some(o) = app.active() else { return Vec::new() };
    let mut out = vec![("Posisi".to_string(), Channel::Pos), ("Rotasi".into(), Channel::Rot), ("Skala".into(), Channel::Scale)];
    out.extend(o.shapes.iter().enumerate().map(|(k, s)| (s.name.clone(), Channel::Shape(k))));
    if o.armature.is_some() {
        let b = app.anim.bone.min(app.bone_count().saturating_sub(1));
        out.push((format!("Putar T{}", b + 1), Channel::BoneRot(b)));
        out.push((format!("Geser T{}", b + 1), Channel::BoneLoc(b)));
    }
    out
}

fn dope_sheet(app: &mut App, input: &Input, view: Rect, u: f32) {
    let layout = dope_layout(view, u);
    let actions = [
        ("Kurva", AnimAct::Graph),
        ("Semua", AnimAct::DopeAll),
        ("Salin", AnimAct::DopeCopy),
        ("Tempel", AnimAct::DopePaste),
        ("Hapus", AnimAct::DopeDelete),
        ("< 1", AnimAct::DopeShift(-1)),
        ("1 >", AnimAct::DopeShift(1)),
    ];
    let w = layout.bar.w / actions.len() as f32;
    for (k, (name, act)) in actions.into_iter().enumerate() {
        if button(input, Rect::new(layout.bar.x + k as f32 * w, layout.bar.y, w, layout.bar.h), name, false) {
            app.anim_act(act, view);
        }
    }
    if !app.anim.dope {
        return;
    }
    let objects = app.dope_objects();
    let pages = objects.len().div_ceil(layout.count).max(1);
    app.anim.page = app.anim.page.min(pages - 1);
    let rows = layout.rows;
    let t = app.anim.timeline;
    let x = |f: f32| rows.x + (f - t.start as f32) / (t.end - t.start) as f32 * rows.w;
    let step = tick_step(t.end - t.start);
    for f in (t.start.div_ceil(step) * step..=t.end).step_by(step as usize) {
        draw_line(x(f as f32), rows.y, x(f as f32), rows.y + rows.h, 1.0, OUTLINE);
        label(&format!("{f}"), x(f as f32) - 4.0 * u, rows.y - 4.0 * u, 8.5 * u, DIM);
    }
    for (row, &i) in objects.iter().skip(app.anim.page * layout.count).take(layout.count).enumerate() {
        let o = &app.objects[i];
        let y = rows.y + row as f32 * layout.row;
        let name = Rect::new(view.x + 4.0 * u, y, rows.x - view.x - 12.0 * u, layout.row);
        rounded(Rect::new(name.x, name.y + u, name.w, name.h - 2.0 * u), 3.0 * u, if app.selected == Some(i) { BLUE_ON } else { FIELD });
        centered(&o.name, name, 9.5 * u, TEXT);
        draw_line(rows.x, y + layout.row, rows.x + rows.w, y + layout.row, 1.0, OUTLINE);
        for f in o.block_frames().into_iter().filter(|f| (t.start..=t.end).contains(f)) {
            let on = app.anim.chosen.contains(&(o.id, f));
            draw_poly(x(f as f32), y + layout.row / 2.0, 4, if on { 6.5 * u } else { 5.0 * u }, 0.0, if on { WHITE } else { ACTIVE_TEXT });
        }
    }
    draw_line(x(app.frame), rows.y, x(app.frame), rows.y + rows.h, 1.5 * u, BLUE_ON);
    if objects.is_empty() {
        centered("Belum ada key: ketuk Key + atau Auto", rows, 10.0 * u, DIM);
    }
    let foot = view.y + view.h - 6.0 * u;
    label("Ketuk key: pilih | Ketuk nama: semua | Seret: geser", view.x + 92.0 * u, foot, 8.5 * u, DIM);
    if pages > 1 && button(input, Rect::new(view.x + 4.0 * u, foot - 12.0 * u, 80.0 * u, 16.0 * u), &format!("Hal {}/{pages}", app.anim.page + 1), false) {
        app.anim.page = (app.anim.page + 1) % pages;
    }
    if let Some(at) = input.tap.filter(|p| view.contains(*p)) {
        app.dope_tap(at, view, u);
    }
}

pub fn graph_editor(app: &mut App, input: &Input, view: Rect, u: f32) {
    panel(view, Color::new(0.19, 0.19, 0.19, 1.0));
    if app.anim.dope {
        return dope_sheet(app, input, view, u);
    }
    let (mut bar, plot, ease_box) = graph_layout(view, u);
    let switch = Rect::new(bar.x + bar.w - 64.0 * u, bar.y, 64.0 * u, bar.h);
    bar.w -= 68.0 * u;
    if button(input, switch, "Dope Sheet", false) {
        app.anim_act(AnimAct::Dope, view);
        return;
    }
    let size = 10.0 * u;
    let list = channels(app);
    if list.is_empty() {
        centered("Pilih objek dulu", view, size, DIM);
        return;
    }
    // Kanal yang tidak berlaku lagi (objek diganti) kembali ke yang pertama.
    if !list.iter().any(|c| c.1 == app.anim.channel) {
        app.anim.channel = list[list.len() - if app.armature_active() { 2 } else { list.len() }].1;
        app.anim.key = None;
    }
    let cw = (bar.w / list.len() as f32).min(58.0 * u);
    for (k, (name, c)) in list.iter().enumerate() {
        if button(input, Rect::new(bar.x + k as f32 * cw, bar.y, cw, bar.h), name, app.anim.channel == *c) {
            app.anim.channel = *c;
            app.anim.key = None;
        }
    }
    let Some(o) = app.active() else { return };
    let track = o.track(app.anim.channel);
    let range = app.graph_range();
    let unit = app.graph_unit();
    let t = app.anim.timeline;

    panel(plot, Color::new(0.15, 0.15, 0.15, 1.0));
    for k in 0..=4 {
        let v = range.0 + (range.1 - range.0) * k as f32 / 4.0;
        let y = app.graph_point(plot, range, t.start as f32, v).y;
        draw_line(plot.x, y, plot.x + plot.w, y, 1.0, OUTLINE);
        label(&format!("{v:.1}"), view.x + 4.0 * u, y + 3.0 * u, 8.5 * u, DIM);
    }
    let step = tick_step(t.end - t.start);
    for f in (t.start.div_ceil(step) * step..=t.end).step_by(step as usize) {
        let x = app.graph_point(plot, range, f as f32, 0.0).x;
        draw_line(x, plot.y, x, plot.y + plot.h, 1.0, OUTLINE);
        label(&format!("{f}"), x - 4.0 * u, plot.y + plot.h + 10.0 * u, 8.5 * u, DIM);
    }
    let head = app.graph_point(plot, range, app.frame, 0.0).x;
    draw_line(head, plot.y, head, plot.y + plot.h, 1.5 * u, BLUE_ON);

    let axes = track.first().map_or(0, |k| k.1.len());
    for axis in 0..axes {
        let color = if axes == 1 { ACTIVE_TEXT } else { AXIS[axis] };
        let mut last: Option<Vec2> = None;
        for s in 0..=160 {
            let f = t.start as f32 + (t.end - t.start) as f32 * s as f32 / 160.0;
            let Some((a, b, w)) = segment(track.iter().map(|k| (k.0, k.2)), f) else { break };
            let v = track[a].1[axis] + (track[b].1[axis] - track[a].1[axis]) * w;
            let mut p = app.graph_point(plot, range, f, v * unit);
            p.y = p.y.clamp(plot.y, plot.y + plot.h);
            if let Some(q) = last {
                draw_line(q.x, q.y, p.x, p.y, 1.3 * u, color);
            }
            last = Some(p);
        }
        for (k, key) in track.iter().enumerate() {
            if key.0 < t.start || key.0 > t.end {
                continue;
            }
            let p = app.graph_point(plot, range, key.0 as f32, key.1[axis] * unit);
            let on = app.anim.key == Some((k, axis));
            draw_poly(p.x, p.y, 4, if on { 6.0 * u } else { 4.0 * u }, 0.0, if on { WHITE } else { color });
        }
    }
    if track.is_empty() {
        centered("Belum ada key di kanal ini: ketuk Key +", plot, size, DIM);
    }

    // Kotak kurva easing untuk ruas yang dimulai dari key terpilih.
    label("Kurva easing", ease_box.x, ease_box.y - 5.0 * u, size, TEXT);
    panel(ease_box, Color::new(0.15, 0.15, 0.15, 1.0));
    for v in [0.0, 1.0] {
        let y = ease_point(ease_box, [0.0, v]).y;
        draw_line(ease_box.x, y, ease_box.x + ease_box.w, y, 1.0, OUTLINE);
    }
    let Some((k, _)) = app.anim.key.filter(|k| k.0 + 1 < track.len()) else {
        centered("Ketuk sebuah key", ease_box, 8.5 * u, DIM);
        return;
    };
    let ease = track[k].2;
    let mut last = ease_point(ease_box, [0.0, 0.0]);
    for s in 1..=48 {
        let x = s as f32 / 48.0;
        let p = ease_point(ease_box, [x, ease.at(x).clamp(-0.5, 1.5)]);
        draw_line(last.x, last.y, p.x, p.y, 1.5 * u, ACTIVE_TEXT);
        last = p;
    }
    for (h, p) in handle_points(ease).into_iter().enumerate() {
        let (from, to) = (ease_point(ease_box, [h as f32, h as f32]), ease_point(ease_box, p));
        draw_line(from.x, from.y, to.x, to.y, u, DIM);
        draw_circle(to.x, to.y, 5.0 * u, WHITE);
    }
    let name = EASES.iter().find(|e| e.1 == ease).map_or("Bezier", |e| e.0);
    label(&format!("{name}, seret titik"), ease_box.x, ease_box.y + ease_box.h + 11.0 * u, 8.5 * u, DIM);
}

/// Jarak antar angka penggaris supaya tidak berdempetan.
pub fn tick_step(span: u32) -> u32 {
    [1, 2, 5, 10, 20, 25, 50, 100, 200, 500, 1000].into_iter().find(|s| span / s <= 12).unwrap_or(2000)
}

/// Tulang digambar di atas adegan supaya selalu terlihat.
pub fn bones(app: &App, view: Rect, u: f32) {
    let rig = app.rig();
    let working = app.mode_now() == Mode::Weight || app.mode_now() == Mode::Pose || app.editing_bones();
    for (i, o) in app.objects.iter().enumerate() {
        if !o.visible || o.armature.is_none() {
            continue;
        }
        for (k, (head, tail)) in app.bones_of(i).into_iter().enumerate() {
            let (Some(a), Some(b)) = (app.project(head, view), app.project(tail, view)) else { continue };
            let (a, b) = (vec2(a.0, a.1), vec2(b.0, b.1));
            if !view.contains(a) || !view.contains(b) {
                continue;
            }
            let chosen = working && rig == Some(i) && k == app.anim.bone;
            let pulled = app.anim.ik && app.mode_now() == Mode::Pose && rig == Some(i) && o.armature.as_ref().is_some_and(|a| a.chain(app.anim.bone, app.anim.ik_length).contains(&k));
            let color = if chosen {
                Color::new(0.35, 0.85, 1.0, 1.0)
            } else if pulled {
                Color::new(0.45, 0.95, 0.45, 1.0)
            } else if app.picked.contains(&i) {
                ORANGE
            } else {
                Color::new(0.75, 0.75, 0.75, 1.0)
            };
            // Bentuk belah ketupat: lebar di dekat pangkal.
            let along = b - a;
            let side = vec2(-along.y, along.x).normalize_or_zero() * (along.length() * 0.1).min(7.0 * u);
            let mid = a + along * 0.2;
            let fill = Color::new(color.r, color.g, color.b, 0.35);
            draw_triangle(a, mid + side, mid - side, fill);
            draw_triangle(b, mid + side, mid - side, fill);
            for (p, q) in [(a, mid + side), (a, mid - side), (mid + side, b), (mid - side, b)] {
                draw_line(p.x, p.y, q.x, q.y, 1.3 * u, color);
            }
            let joint = |p: Vec2, on: bool| draw_circle(p.x, p.y, if on { 5.0 * u } else { 2.5 * u }, if on { WHITE } else { color });
            let editing = chosen && app.editing_bones();
            joint(a, editing && !app.anim.tail);
            joint(b, editing && app.anim.tail);
        }
    }
}
