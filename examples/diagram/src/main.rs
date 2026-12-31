//! A one-line diagram of an electricity network on the kit's `Board`: symbols joined by wires,
//! read from a JSON file (`cargo run -p weft-diagram -- network.json`; `sample.json` without one).

#![forbid(unsafe_code)]

use std::collections::HashMap;

use serde_json::Value;
use weft::prelude::*;
use weft::{Path, Point, Rect, TextAlign, path};
use weft_kit::{
    Board, BoardItem, BoardModel, BoardPort, BoardTool, BoardWire, CanvasBox, ContextMenuModel,
    MenuOption, PortFlow, PortSide, WireEnd, WireLook,
};

/// What is drawn for an item.
#[derive(Clone, Copy, PartialEq)]
enum Symbol {
    Grid,
    Bus,
    Transformer,
    Tap,
    Building,
}

struct Part {
    symbol: Symbol,
    label: String,
    badges: Vec<String>,
}

struct State {
    board: BoardModel,
    parts: HashMap<String, Part>,
    menu: ContextMenuModel,
}

fn ports(symbol: Symbol) -> Vec<BoardPort> {
    let input = |id: &str, side| BoardPort::new(id, side).flow(PortFlow::In);
    let output = |id: &str, side| BoardPort::new(id, side).flow(PortFlow::Out);
    match symbol {
        Symbol::Grid => vec![output("elec-out", PortSide::Bottom)],
        Symbol::Bus => [("left", 0.2), ("center", 0.5), ("right", 0.8)]
            .into_iter()
            .flat_map(|(name, at)| {
                [
                    input(&format!("top-{name}"), PortSide::Top).at(at).slides(),
                    output(&format!("bottom-{name}"), PortSide::Bottom)
                        .at(at)
                        .slides(),
                ]
            })
            .collect(),
        Symbol::Transformer | Symbol::Tap => vec![
            input("top", PortSide::Top),
            output("bottom", PortSide::Bottom),
        ],
        Symbol::Building => vec![
            input("top", PortSide::Top),
            output("bottom", PortSide::Bottom),
            input("left", PortSide::Left),
            output("right", PortSide::Right),
        ],
    }
}

fn number(v: &Value, key: &str) -> f32 {
    v[key].as_f64().unwrap_or(0.0) as f32
}

fn words(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

/// Reads a diagram to show in a window of `size`.
fn read(source: &str, size: (f32, f32)) -> Result<State, String> {
    let file: Value = serde_json::from_str(source).map_err(|e| e.to_string())?;
    let mut parts = HashMap::new();
    let mut items = Vec::new();
    for n in list(&file, "nodes") {
        let symbol = match n["kind"].as_str() {
            Some("grid") => Symbol::Grid,
            Some("bus") => Symbol::Bus,
            Some("transformer") => Symbol::Transformer,
            Some("tap") => Symbol::Tap,
            Some("building") => Symbol::Building,
            other => return Err(format!("no symbol for {other:?}")),
        };
        let id = words(n, "id");
        let label = words(n, "label");
        // A bus bar is thinner than `CanvasBox::new` allows.
        let frame = CanvasBox {
            x: number(n, "x"),
            y: number(n, "y"),
            w: number(n, "w"),
            h: number(n, "h"),
            rotation_deg: 0.0,
        };
        items.push(
            BoardItem::new(&id, &label, frame)
                .ports(ports(symbol))
                .resizes(symbol == Symbol::Bus, false),
        );
        let badges = list(n, "badges");
        parts.insert(
            id,
            Part {
                symbol,
                label,
                badges: badges
                    .iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect(),
            },
        );
    }
    let square = WireLook {
        width: 2.0,
        corner: 0.0,
        ..WireLook::default()
    };
    let wires = list(&file, "edges")
        .iter()
        .map(|e| {
            let end = |item, port| WireEnd::new(words(e, item), words(e, port));
            let label = words(e, "label");
            BoardWire {
                bends: list(e, "bends")
                    .iter()
                    .map(|p| Point::new(number(p, "x"), number(p, "y")))
                    .collect(),
                label: (!label.is_empty()).then_some(label),
                look: WireLook {
                    dash: match e["cable"].as_str() {
                        Some("underground") => vec![6.0, 4.0],
                        Some("submarine") => vec![2.0, 6.0],
                        _ => Vec::new(),
                    },
                    ..square.clone()
                },
                ..BoardWire::new(
                    words(e, "id"),
                    end("source", "sourceHandle"),
                    end("target", "targetHandle"),
                )
            }
        })
        .collect();
    let mut board = BoardModel::wired(items, wires);
    board.new_wires = square;
    board.tool = BoardTool::Hand;
    board.view.min_zoom = 0.45;
    board.view.max_zoom = 1.8;
    // Where the corner of the world is and how large it is drawn; the board zooms about its middle.
    let v = &file["view"];
    if v.is_object() {
        let zoom = number(v, "zoom");
        board.view.zoom = zoom;
        board.view.pan_x = number(v, "x") + (zoom - 1.0) * size.0 * 0.5;
        board.view.pan_y = number(v, "y") + (zoom - 1.0) * size.1 * 0.5;
    }
    Ok(State {
        board,
        parts,
        menu: ContextMenuModel::new(),
    })
}

/// The two rings of a transformer, or the square of the grid with its hatching.
fn drawing(symbol: Symbol, ink: Color, quiet: Color, page: Color, width: f32) -> El<State> {
    let (w, h, outline, hatch) = match symbol {
        Symbol::Grid => {
            let side = 63.0;
            let mut hatch = Path::new();
            for i in 1..24 {
                let d = i as f32 * 5.25;
                hatch
                    .move_to(Point::new((d - side).max(0.0), d.min(side)))
                    .line_to(Point::new(d.min(side), (d - side).max(0.0)));
            }
            let edge = Path::rect(Rect::new(1.0, 1.0, side - 2.0, side - 2.0));
            (side, side, vec![edge], Some(hatch))
        }
        _ => {
            let ring = |y| Path::circle(Point::new(24.0, y), 23.0);
            (48.0, 89.0, vec![ring(24.0), ring(65.0)], None)
        }
    };
    let layer = |p: Path| {
        path(p)
            .view_box(Rect::new(0.0, 0.0, w, h))
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h)
    };
    let filled = hatch.is_none();
    el().size(w, h)
        .children(hatch.map(|p| layer(p).path_stroke(quiet, 1.0)))
        .children(outline.into_iter().map(|p| {
            let ring = layer(p).path_stroke(ink, width);
            if filled { ring.path_fill(page) } else { ring }
        }))
}

fn building(part: &Part, chosen: bool, cx: &Cx) -> El<State> {
    let t = cx.theme();
    let c = &t.colors;
    // The badges sit as far from the tile's edge below as at its sides, and their corners are
    // concentric with it, its line of 1 px included.
    let inset = 6.0;
    let badge = |name: &String| {
        let tint = match name.as_str() {
            "PV" => c.warning,
            "BESS" => c.accent,
            "HP" | "Boiler" => c.danger,
            _ => c.text_faint,
        };
        row()
            .w_full()
            .h(24.0)
            .shrink(0.0)
            .align(Align::Center)
            .justify(Justify::Center)
            .radius(inset)
            .fill(c.raised.lerp(tint, 0.2))
            .child(
                text(name.clone())
                    .font_size(13.0)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
    };
    col()
        .align(Align::Center)
        .gap(inset)
        .child(
            col()
                .w_full()
                .shrink(0.0)
                .align(Align::Center)
                .gap(4.0)
                .pad(inset)
                .radius(inset * 2.0 + 1.0)
                .fill(if chosen {
                    c.raised.lerp(c.accent, 0.14)
                } else {
                    c.raised
                })
                .border(1.0, if chosen { c.accent } else { c.line })
                .child(
                    icon(Builtin::Building)
                        .size(28.0)
                        .color(if chosen { c.accent } else { c.text_body })
                        .el(),
                )
                .children(part.badges.iter().map(badge)),
        )
        .child(
            text(part.label.clone())
                .max_lines(2)
                .text_align(TextAlign::Center)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(c.text_body),
        )
}

fn symbol(part: &Part, chosen: bool, cx: &Cx) -> El<State> {
    let c = &cx.theme().colors;
    let ink = if chosen { c.accent } else { c.text_muted };
    match part.symbol {
        Symbol::Bus => el().radius(1.0).fill(ink),
        Symbol::Tap => el().radius(8.0).fill(c.raised).border(3.0, ink),
        Symbol::Building => building(part, chosen, cx),
        s => drawing(
            s,
            ink,
            c.line_strong,
            c.raised,
            if chosen { 2.5 } else { 2.0 },
        ),
    }
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let (w, h) = cx.size();
    let mut menu = Vec::new();
    if let Some(wire) = s
        .board
        .wires
        .iter()
        .find(|w| Some(&w.id) == s.board.wire.as_ref())
    {
        menu.push(
            MenuOption::new("Straighten")
                .disabled(wire.bends.is_empty())
                .on_press(|s: &mut State, _| {
                    s.board.straighten();
                }),
        );
    }
    menu.push(
        MenuOption::new("Delete")
            .danger(true)
            .on_press(|s: &mut State, _| {
                s.board.delete_selection();
            }),
    );
    col().fill(cx.theme().colors.page).child(
        Board::new("diagram", "Diagram", &s.board, |s: &mut State| &mut s.board)
            .size(w, h)
            .tools("Select", "Pan")
            .outlines(false)
            .context_menu(&s.menu, |s| &mut s.menu, menu)
            .item_view(move |it, chosen| match s.parts.get(&it.id) {
                Some(part) => symbol(part, chosen, cx),
                None => el(),
            })
            .build(cx),
    )
}

fn main() -> Result<(), String> {
    let args = Args::parse(std::env::args().skip(1))?;
    let size = args.size.unwrap_or((960.0, 640.0));
    let state = match args.targets.first() {
        Some(file) => {
            let source =
                std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
            read(&source, size).map_err(|e| format!("{file}: {e}"))?
        }
        None => read(include_str!("../sample.json"), size)?,
    };
    args.launch("Diagram", size, state, view)
}
