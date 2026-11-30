//! The command implementations behind `Harness::run`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use weft_base::{Modifiers, Point, Rect, Size, ThemeMode};
use weft_gfx::{RgbaImage, encode_png};
use weft_ui::{InputEvent, Key, NodeId, PointerButton, Ui};

use crate::{COMMANDS, Harness, Host};

type Reply = Result<Value, String>;

/// How long `ready` waits for the document to settle.
const READY_CAP: Duration = Duration::from_secs(5);
/// Longest a11y summary, in nodes.
const A11Y_CAP: usize = 1000;

/// A float as JSON, rounded to 2 decimals (`null` when not finite).
fn f(v: f32) -> Value {
    json!((f64::from(v) * 100.0).round() / 100.0)
}

fn rect_json(r: Rect) -> Value {
    json!({ "x": f(r.x), "y": f(r.y), "w": f(r.w), "h": f(r.h) })
}

fn num(token: &str) -> Option<f32> {
    token.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn need_num(token: Option<&str>, what: &str) -> Result<f32, String> {
    let token = token.ok_or_else(|| format!("missing {what}"))?;
    num(token).ok_or_else(|| format!("{what} must be a number, got `{token}`"))
}

fn send(host: &mut dyn Host, event: InputEvent) {
    host.ui().handle(event, Instant::now());
}

/// `tag#id.class` for logs and replies.
fn describe(ui: &Ui, node: NodeId) -> String {
    let mut s = ui.tag(node).unwrap_or("#text").to_string();
    if let Some(id) = ui.attr(node, "id").filter(|v| !v.is_empty()) {
        s.push('#');
        s.push_str(id);
    }
    if let Some(class) = ui.attr(node, "class") {
        for c in class.split_whitespace() {
            s.push('.');
            s.push_str(c);
        }
    }
    s
}

/// The node for `selector`, after making layout current.
fn resolve(ui: &mut Ui, selector: &str) -> Result<NodeId, String> {
    let selector = selector.trim();
    if selector.is_empty() {
        return Err("missing selector".to_string());
    }
    ui.layout();
    ui.query(selector)
        .ok_or_else(|| format!("no element matches `{selector}`"))
}

fn center(ui: &mut Ui, selector: &str) -> Result<(Point, NodeId), String> {
    let node = resolve(ui, selector)?;
    Ok((ui.rect(node).center(), node))
}

fn whitespace_normalized(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Byte spans of the whitespace-separated tokens of `s`.
fn token_spans(s: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(b)) => {
                spans.push((b, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(b) = start {
        spans.push((b, s.len()));
    }
    spans
}

/// Parses `cmd+shift+k`, `enter`, `f5`, `a`: the key, modifiers and the text it types.
fn parse_combo(combo: &str) -> Result<(Key, Modifiers, Option<String>), String> {
    let combo = combo.trim();
    if combo.is_empty() {
        return Err("missing key".to_string());
    }
    let (mods_part, key_part) = if let Some(head) = combo.strip_suffix('+') {
        (head.trim_end_matches('+'), "+")
    } else {
        match combo.rfind('+') {
            Some(i) => (&combo[..i], &combo[i + 1..]),
            None => ("", combo),
        }
    };
    let mut mods = Modifiers::default();
    for m in mods_part.split('+').filter(|m| !m.is_empty()) {
        match m.to_ascii_lowercase().as_str() {
            "cmd" | "command" | "meta" | "super" => mods.meta = true,
            "ctrl" | "control" => mods.ctrl = true,
            "alt" | "option" | "opt" => mods.alt = true,
            "shift" => mods.shift = true,
            other => return Err(format!("unknown modifier `{other}`")),
        }
    }
    let types_text = !mods.meta && !mods.ctrl;
    let lower = key_part.to_ascii_lowercase();
    let key = match lower.as_str() {
        "enter" | "return" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "space" => Key::Space,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        name => {
            if let Some(n) = name
                .strip_prefix('f')
                .and_then(|n| n.parse::<u8>().ok())
                .filter(|n| (1..=12).contains(n))
            {
                Key::F(n)
            } else if key_part.chars().count() == 1 {
                let ch = key_part.chars().next().unwrap_or(' ');
                if ch.is_uppercase() {
                    mods.shift = true;
                }
                let text = types_text.then(|| {
                    if mods.shift {
                        ch.to_uppercase().collect::<String>()
                    } else {
                        ch.to_string()
                    }
                });
                return Ok((Key::Character(ch.to_lowercase().collect()), mods, text));
            } else {
                return Err(format!("unknown key `{key_part}`"));
            }
        }
    };
    let text = (key == Key::Space && types_text).then(|| " ".to_string());
    Ok((key, mods, text))
}

fn crop(img: &RgbaImage, rect: Rect, scale: f32) -> Result<RgbaImage, String> {
    let clamp = |v: f32, max: u32| (v.max(0.0) as u32).min(max);
    let (x0, y0) = (
        clamp((rect.x * scale).floor(), img.width),
        clamp((rect.y * scale).floor(), img.height),
    );
    let (x1, y1) = (
        clamp((rect.right() * scale).ceil(), img.width),
        clamp((rect.bottom() * scale).ceil(), img.height),
    );
    if x1 <= x0 || y1 <= y0 {
        return Err("the element is outside the window".to_string());
    }
    let mut data = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let from = ((y * img.width + x0) * 4) as usize;
        let to = ((y * img.width + x1) * 4) as usize;
        data.extend_from_slice(&img.data[from..to]);
    }
    Ok(RgbaImage {
        width: x1 - x0,
        height: y1 - y0,
        data,
    })
}

impl Harness {
    pub(crate) fn command(&mut self, host: &mut dyn Host, name: &str, rest: &str) -> Reply {
        let args: Vec<&str> = rest.split_whitespace().collect();
        match name {
            "size" => {
                let w = need_num(args.first().copied(), "width")?;
                let h = need_num(args.get(1).copied(), "height")?;
                if w < 1.0 || h < 1.0 {
                    return Err("size must be positive".to_string());
                }
                host.resize(Size::new(w, h));
                host.pump();
                let v = host.ui().viewport();
                Ok(json!({ "w": f(v.w), "h": f(v.h) }))
            }
            "ready" => {
                let start = Instant::now();
                let mut settled = false;
                while start.elapsed() < READY_CAP {
                    host.pump();
                    if !host.ui().needs_frame(Instant::now()) {
                        settled = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(8));
                }
                Ok(json!({ "ready": settled, "ms": start.elapsed().as_millis() as u64 }))
            }
            "click" => self.click(host, rest, &args, PointerButton::Primary, true),
            "rclick" => self.click(host, rest, &args, PointerButton::Secondary, false),
            "hover" => {
                let (pos, node) = self.locate(host, rest, &args)?;
                send(host, InputEvent::PointerMove { pos });
                self.pointer = pos;
                host.pump();
                Ok(self.hit_reply(host, pos, node))
            }
            "down" | "up" => {
                let x = need_num(args.first().copied(), "x")?;
                let y = need_num(args.get(1).copied(), "y")?;
                let pos = Point::new(x, y);
                let button = PointerButton::Primary;
                send(host, InputEvent::PointerMove { pos });
                send(
                    host,
                    if name == "down" {
                        InputEvent::PointerDown {
                            pos,
                            button,
                            count: 1,
                        }
                    } else {
                        InputEvent::PointerUp { pos, button }
                    },
                );
                self.pointer = pos;
                host.pump();
                Ok(self.hit_reply(host, pos, None))
            }
            "drag" => {
                let x1 = need_num(args.first().copied(), "x1")?;
                let y1 = need_num(args.get(1).copied(), "y1")?;
                let x2 = need_num(args.get(2).copied(), "x2")?;
                let y2 = need_num(args.get(3).copied(), "y2")?;
                let steps = args
                    .get(4)
                    .map_or(Ok(8), |s| {
                        s.parse::<u32>()
                            .map_err(|_| format!("steps must be a number, got `{s}`"))
                    })?
                    .max(1);
                let (from, to) = (Point::new(x1, y1), Point::new(x2, y2));
                let button = PointerButton::Primary;
                send(host, InputEvent::PointerMove { pos: from });
                send(
                    host,
                    InputEvent::PointerDown {
                        pos: from,
                        button,
                        count: 1,
                    },
                );
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    send(
                        host,
                        InputEvent::PointerMove {
                            pos: Point::new(
                                from.x + (to.x - from.x) * t,
                                from.y + (to.y - from.y) * t,
                            ),
                        },
                    );
                }
                send(host, InputEvent::PointerUp { pos: to, button });
                self.pointer = to;
                host.pump();
                Ok(self.hit_reply(host, to, None))
            }
            "wheel" => {
                let numeric: Vec<Option<f32>> = args.iter().map(|a| num(a)).collect();
                let (pos, dx, dy) = if args.len() == 4 && numeric.iter().all(Option::is_some) {
                    (
                        Point::new(numeric[0].unwrap_or(0.0), numeric[1].unwrap_or(0.0)),
                        numeric[2].unwrap_or(0.0),
                        numeric[3].unwrap_or(0.0),
                    )
                } else if args.len() >= 3
                    && numeric[args.len() - 2].is_some()
                    && numeric[args.len() - 1].is_some()
                {
                    let spans = token_spans(rest);
                    let selector = &rest[..spans[args.len() - 3].1];
                    let (pos, _) = center(host.ui(), selector)?;
                    (
                        pos,
                        numeric[args.len() - 2].unwrap_or(0.0),
                        numeric[args.len() - 1].unwrap_or(0.0),
                    )
                } else {
                    return Err("usage: wheel SEL DX DY | X Y DX DY".to_string());
                };
                send(host, InputEvent::PointerMove { pos });
                send(
                    host,
                    InputEvent::Wheel {
                        pos,
                        delta: Point::new(dx, dy),
                        precise: true,
                    },
                );
                self.pointer = pos;
                host.pump();
                Ok(Value::Null)
            }
            "key" => {
                let (key, mods, text) = parse_combo(rest)?;
                if !mods.none() {
                    send(host, InputEvent::Modifiers(mods));
                }
                send(
                    host,
                    InputEvent::Key {
                        key: key.clone(),
                        mods,
                        pressed: true,
                        repeat: false,
                        text,
                    },
                );
                send(
                    host,
                    InputEvent::Key {
                        key,
                        mods,
                        pressed: false,
                        repeat: false,
                        text: None,
                    },
                );
                if !mods.none() {
                    send(host, InputEvent::Modifiers(Modifiers::default()));
                }
                host.pump();
                Ok(Value::Null)
            }
            "type" => {
                for ch in rest.chars() {
                    let (key, text) = match ch {
                        '\n' => (Key::Enter, None),
                        '\t' => (Key::Tab, None),
                        ' ' => (Key::Space, Some(" ".to_string())),
                        c => (
                            Key::Character(c.to_lowercase().collect()),
                            Some(c.to_string()),
                        ),
                    };
                    let mods = Modifiers::default();
                    send(
                        host,
                        InputEvent::Key {
                            key: key.clone(),
                            mods,
                            pressed: true,
                            repeat: false,
                            text,
                        },
                    );
                    send(
                        host,
                        InputEvent::Key {
                            key,
                            mods,
                            pressed: false,
                            repeat: false,
                            text: None,
                        },
                    );
                }
                host.pump();
                Ok(json!({ "chars": rest.chars().count() }))
            }
            "focus" => {
                let node = resolve(host.ui(), rest)?;
                host.ui().focus(Some(node));
                host.pump();
                Ok(Value::String(describe(host.ui(), node)))
            }
            "shot" => {
                let path = args.first().ok_or("usage: shot PATH [SEL]")?;
                let selector = rest.trim_start()[path.len()..].trim();
                if !selector.is_empty() {
                    resolve(host.ui(), selector)?;
                }
                let full = host.screenshot();
                let image = if selector.is_empty() {
                    full
                } else {
                    let ui = host.ui();
                    let node = resolve(ui, selector)?;
                    crop(&full, ui.rect(node), ui.scale())?
                };
                std::fs::write(path, encode_png(&image))
                    .map_err(|e| format!("cannot write {path}: {e}"))?;
                Ok(json!({ "path": path, "width": image.width, "height": image.height }))
            }
            "tree" => {
                let ui = host.ui();
                ui.layout();
                let node = if rest.trim().is_empty() {
                    ui.root()
                } else {
                    resolve(ui, rest)?
                };
                Ok(Value::String(ui.dump(node)))
            }
            "info" => {
                let ui = host.ui();
                let node = resolve(ui, rest)?;
                let info = ui.node_info(node).ok_or("the element is gone")?;
                let attrs: Map<String, Value> = info
                    .attrs
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                    .collect();
                Ok(json!({
                    "id": format!("{:?}", info.id),
                    "tag": info.tag,
                    "attrs": attrs,
                    "text": info.text,
                    "rect": rect_json(info.rect),
                    "children": info.children.len(),
                    "displayNone": info.display_none,
                }))
            }
            "css" => {
                let ui = host.ui();
                let node = resolve(ui, rest)?;
                let style = ui
                    .computed(node)
                    .ok_or("the element has no computed style (display: none?)")?;
                let map: Map<String, Value> = style
                    .to_css_pairs()
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), Value::String(v)))
                    .collect();
                Ok(Value::Object(map))
            }
            "rules" => {
                let ui = host.ui();
                let node = resolve(ui, rest)?;
                let rules: Vec<Value> = ui
                    .matched_rules(node)
                    .into_iter()
                    .map(|r| {
                        let declarations: Vec<Value> =
                            r.declarations.into_iter().map(|(name, value, important)| json!({ "name": name, "value": value, "important": important })).collect();
                        json!({
                            "sheet": r.sheet,
                            "selector": r.selector,
                            "specificity": [r.specificity.0, r.specificity.1, r.specificity.2],
                            "layer": r.layer,
                            "declarations": declarations,
                        })
                    })
                    .collect();
                Ok(Value::Array(rules))
            }
            "rect" => {
                let ui = host.ui();
                let node = resolve(ui, rest)?;
                Ok(rect_json(ui.rect(node)))
            }
            "text" => {
                let ui = host.ui();
                let node = resolve(ui, rest)?;
                Ok(Value::String(ui.text_content(node)))
            }
            "value" => {
                let ui = host.ui();
                let node = resolve(ui, rest)?;
                Ok(Value::String(ui.value(node)))
            }
            "count" => {
                if rest.trim().is_empty() {
                    return Err("missing selector".to_string());
                }
                let ui = host.ui();
                ui.layout();
                Ok(json!(ui.query_all(rest.trim()).len()))
            }
            "layers" => {
                let ui = host.ui();
                ui.layout();
                let layers: Vec<Value> = ui
                    .layers()
                    .into_iter()
                    .map(|(node, rect, reason)| json!({ "node": describe(ui, node), "rect": rect_json(rect), "reason": reason }))
                    .collect();
                Ok(Value::Array(layers))
            }
            "stats" => {
                let u = host.ui().stats();
                let r = host.render_stats();
                Ok(json!({
                    "ui": {
                        "nodes": u.nodes, "restyled": u.restyled, "relaid": u.relaid,
                        "styleMs": f(u.style_ms), "layoutMs": f(u.layout_ms), "paintMs": f(u.paint_ms),
                        "animations": u.animations, "frame": u.frame,
                    },
                    "render": {
                        "cmds": r.cmds, "drawCalls": r.draw_calls, "layers": r.layers, "backdrops": r.backdrops,
                        "glyphs": r.glyphs, "atlasPages": r.atlas_pages, "damage": r.damage.map(rect_json), "cpuMs": f(r.cpu_ms),
                    },
                }))
            }
            "a11y" => Ok(a11y_summary(host.ui())),
            "theme" => {
                let mode = match rest.trim() {
                    "light" => ThemeMode::Light,
                    "dark" => ThemeMode::Dark,
                    other => return Err(format!("theme must be `light` or `dark`, got `{other}`")),
                };
                host.ui().set_theme(mode);
                host.pump();
                Ok(Value::String(rest.trim().to_string()))
            }
            "sheet" => {
                let name = args.first().ok_or("usage: sheet NAME CSS")?;
                let css = rest.trim_start()[name.len()..].trim_start();
                if css.is_empty() {
                    return Err("usage: sheet NAME CSS".to_string());
                }
                let (id, errors) = host.ui().add_sheet(name, css);
                host.pump();
                let errors: Vec<Value> =
                    errors.into_iter().map(|e| json!({ "sheet": e.sheet, "line": e.line, "column": e.column, "message": e.message })).collect();
                Ok(json!({ "id": id.0, "errors": errors }))
            }
            "wait" => {
                let ms = need_num(args.first().copied(), "milliseconds")?;
                if ms < 0.0 {
                    return Err("milliseconds must not be negative".to_string());
                }
                host.wait(Duration::from_secs_f32(ms / 1000.0));
                Ok(Value::Null)
            }
            "freeze-anims" => {
                let on = match rest.trim() {
                    "on" => true,
                    "off" => false,
                    other => {
                        return Err(format!("freeze-anims takes `on` or `off`, got `{other}`"));
                    }
                };
                host.ui().set_animations_frozen(on);
                host.pump();
                Ok(Value::Bool(on))
            }
            "motion-at" => {
                let arg = rest.trim();
                if arg == "off" {
                    host.ui().set_motion_time(None);
                } else {
                    let ms = num(arg)
                        .filter(|ms| *ms >= 0.0)
                        .ok_or_else(|| format!("motion-at takes MS or `off`, got `{arg}`"))?;
                    host.ui()
                        .set_motion_time(Some(Duration::from_secs_f32(ms / 1000.0)));
                }
                host.pump();
                Ok(Value::Null)
            }
            "expect" => self.expect(host, rest),
            "help" => {
                let list: Vec<Value> = COMMANDS
                    .iter()
                    .map(|(name, help)| json!({ "name": name, "help": help }))
                    .collect();
                Ok(Value::Array(list))
            }
            other => Err(format!("unknown command `{other}` (try `help`)")),
        }
    }

    /// The point a command targets: `X Y ...` or a selector's centre.
    fn locate(
        &mut self,
        host: &mut dyn Host,
        rest: &str,
        args: &[&str],
    ) -> Result<(Point, Option<NodeId>), String> {
        if args.len() >= 2
            && let (Some(x), Some(y)) = (num(args[0]), num(args[1]))
        {
            return Ok((Point::new(x, y), None));
        }
        let (pos, node) = center(host.ui(), rest)?;
        Ok((pos, Some(node)))
    }

    fn hit_reply(&self, host: &mut dyn Host, pos: Point, node: Option<NodeId>) -> Value {
        let ui = host.ui();
        let hit = node.or_else(|| ui.hit_test(pos)).map(|n| describe(ui, n));
        json!({ "x": f(pos.x), "y": f(pos.y), "hit": hit })
    }

    fn click(
        &mut self,
        host: &mut dyn Host,
        rest: &str,
        args: &[&str],
        button: PointerButton,
        counted: bool,
    ) -> Reply {
        let (pos, node) = self.locate(host, rest, args)?;
        let clicks = if counted && node.is_none() {
            args.get(2)
                .map_or(Ok(1), |c| {
                    c.parse::<u8>()
                        .map_err(|_| format!("count must be a number, got `{c}`"))
                })?
                .max(1)
        } else {
            1
        };
        send(host, InputEvent::PointerMove { pos });
        for count in 1..=clicks {
            send(host, InputEvent::PointerDown { pos, button, count });
            send(host, InputEvent::PointerUp { pos, button });
        }
        self.pointer = pos;
        host.pump();
        Ok(self.hit_reply(host, pos, node))
    }

    fn expect(&mut self, host: &mut dyn Host, rest: &str) -> Reply {
        const USAGE: &str =
            "usage: expect SEL exists | missing | count N | text TEXT | value TEXT | class NAME";
        let spans = token_spans(rest);
        let word = |i: usize| &rest[spans[i].0..spans[i].1];
        let n = spans.len();
        if n < 2 {
            return Err(USAGE.to_string());
        }
        let selector_to = |i: usize| rest[..spans[i - 1].1].to_string();
        let ui = host.ui();
        ui.layout();

        // Forms with a fixed tail are matched from the right, the text forms from the left.
        if matches!(word(n - 1), "exists" | "missing") {
            let selector = selector_to(n - 1);
            let found = ui.query(&selector).is_some();
            let want = word(n - 1) == "exists";
            return if found == want {
                Ok(Value::Bool(true))
            } else {
                Err(format!(
                    "expected `{selector}` to {}",
                    if want { "exist" } else { "be missing" }
                ))
            };
        }
        if n >= 3 && word(n - 2) == "count" {
            let selector = selector_to(n - 2);
            let want: usize = word(n - 1)
                .parse()
                .map_err(|_| format!("count must be a number, got `{}`", word(n - 1)))?;
            let got = ui.query_all(&selector).len();
            return if got == want {
                Ok(Value::Bool(true))
            } else {
                Err(format!("expected {want} of `{selector}`, found {got}"))
            };
        }
        if n >= 3 && word(n - 2) == "class" {
            let selector = selector_to(n - 2);
            let class = word(n - 1);
            let node = resolve(ui, &selector)?;
            return if ui.has_class(node, class) {
                Ok(Value::Bool(true))
            } else {
                Err(format!(
                    "expected `{selector}` to have class `{class}`; classes: `{}`",
                    ui.attr(node, "class").unwrap_or("")
                ))
            };
        }
        let Some(i) = (1..n).find(|&i| matches!(word(i), "text" | "value")) else {
            return Err(USAGE.to_string());
        };
        let selector = selector_to(i);
        let expected = whitespace_normalized(&rest[spans[i].1..]);
        let node = resolve(ui, &selector)?;
        let (what, got) = if word(i) == "text" {
            ("text", ui.text_content(node))
        } else {
            ("value", ui.value(node))
        };
        let got = whitespace_normalized(&got);
        if got == expected {
            Ok(Value::Bool(true))
        } else {
            Err(format!(
                "expected `{selector}` {what} `{expected}`, got `{got}`"
            ))
        }
    }
}

/// Role and name of every node of the accessibility tree, depth first.
fn a11y_summary(ui: &mut Ui) -> Value {
    let update = ui.a11y_tree();
    let nodes: HashMap<_, _> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut out = Vec::new();
    let mut stack: Vec<(accesskit::NodeId, usize)> = update
        .tree
        .as_ref()
        .map(|t| (t.root, 0))
        .into_iter()
        .collect();
    let mut truncated = false;
    while let Some((id, depth)) = stack.pop() {
        let Some(node) = nodes.get(&id) else { continue };
        if out.len() >= A11Y_CAP {
            truncated = true;
            break;
        }
        out.push(json!({
            "depth": depth,
            "role": format!("{:?}", node.role()),
            "name": node.label().or_else(|| node.value()).unwrap_or(""),
            "value": node.value(),
        }));
        stack.extend(node.children().iter().rev().map(|c| (*c, depth + 1)));
    }
    json!({ "nodes": nodes.len(), "truncated": truncated, "tree": out })
}
