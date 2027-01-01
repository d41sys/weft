//! Space and graphs: Map, Canvas, Scene, NodeGraph and Schematic.

use std::rc::Rc;

use web_time::Instant;
use weft::{Align, Cx, El, col, el, row, text};
use weft_kit::{
    Board, Button, ButtonSize, ButtonVariant, CanvasBox, GeoPin, GraphEdge, GraphNode, NodeGraph,
    NodeGraphModel, PartShape, PartState, Scene3D, Schematic, SchematicLine, SchematicPart,
    Segmented, SnapAxis, SnapGuide, SnapGuides, Text, TextInk, TileMap, Tone, TransformHandles,
    TypeSize,
};

use super::{live_tiles, st};
use crate::App;
use crate::doc::{DocPage, Example, readout, stage_w};

fn pins() -> [GeoPin; 6] {
    [
        GeoPin::new("paris", "Paris", 48.86, 2.35).metric("12 ms"),
        GeoPin::new("lyon", "Lyon", 45.76, 4.84).metric("15 ms"),
        GeoPin::new("london", "London", 51.51, -0.13).metric("9 ms"),
        GeoPin::new("newyork", "New York", 40.71, -74.0)
            .metric("71 ms")
            .tone(Tone::Warning),
        GeoPin::new("tokyo", "Tokyo", 35.68, 139.69).metric("120 ms"),
        GeoPin::new("sydney", "Sydney", -33.87, 151.21)
            .metric("Down")
            .tone(Tone::Danger),
    ]
}

pub fn map(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let bundled = m.map_tiles.clone();
    let fetched = m.map_live.source();
    let max_tile_zoom = if m.map_live.online() {
        live_tiles::MAX_ZOOM
    } else {
        m.map_tiles.max_zoom()
    };
    // A failed tile is asked for again once its wait is over; this element wakes then, and is
    // in the view only while one waits.
    let retry = m.map_live.retry_in(Instant::now()).map(|secs| {
        el().key("map-retry")
            .absolute()
            .size(0.0, 0.0)
            .on_interval(secs, |s: &mut App| {
                let m = st(s);
                m.map_live.release_due(&mut m.map_view, Instant::now());
            })
    });
    let chosen = m
        .map_selected
        .as_deref()
        .map_or("No pin chosen".to_string(), |id| format!("Chose {id}"));
    DocPage::of("map")
        .example(
            Example::new(
                "map-pins",
                "OpenStreetMap tiles, fetched on demand",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        TileMap::new("map-world", "World map", &m.map_view, |s: &mut App| {
                            &mut st(s).map_view
                        })
                        .size(stage_w(cx, 660.0), 380.0)
                        .max_tile_zoom(max_tile_zoom)
                        .tiles(move |id| bundled.get(id).or_else(|| fetched(id)))
                        .on_need(|s: &mut App, _, ids| {
                            let m = st(s);
                            m.map_live.need(ids, &mut m.map_view, Instant::now());
                        })
                        .pins(pins())
                        .cluster(48.0)
                        .cluster_label(|n| format!("{n} places"))
                        .selected(m.map_selected.as_deref())
                        .on_select(|s: &mut App, _, id| st(s).map_selected = id)
                        .popup(|_| text("Edge region, latency over the last hour"))
                        .close_label("Close")
                        .attribution(
                            Text::new("© OpenStreetMap contributors")
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .build(cx),
                        )
                        .zoom_controls("Zoom in", "Zoom out")
                        .build(cx),
                    )
                    .child(readout(cx, "map-chosen", chosen))
                    .children(retry),
            )
            .description(
                "Zooms 0 to 2 of the world ship with the gallery. Deeper tiles are fetched from tile.openstreetmap.org as the map asks for them, and the bundled ones are drawn larger until they come.",
            )
            .code(
                r#"// BundledTiles::new([("0-0-0.png", include_bytes!("osm/0-0-0.png")), …])
let bundled = s.bundled.clone();
let fetched = s.live.source(); // the tiles the app's workers have brought so far
TileMap::new("map", "World map", &s.view, |s: &mut App| &mut s.view)
    .size(660.0, 380.0)
    .max_tile_zoom(19)
    .tiles(move |id| bundled.get(id).or_else(|| fetched(id)))
    // What the map would show and has not got: queued (the newest 64), fetched (curl on two
    // workers, or the browser's fetch) and sent back through the runtime's Proxy. A tile pushed out of the queue is forgotten, so the map asks again if it shows.
    .on_need(|s: &mut App, _, ids| s.live.need(ids, &mut s.view, Instant::now()))
    .pins([GeoPin::new("paris", "Paris", 48.86, 2.35).metric("12 ms"), …])
    .cluster(48.0)
    .selected(s.chosen.as_deref())
    .on_select(|s: &mut App, _, id| s.chosen = id)
    .popup(|_| text("Edge region, latency over the last hour"))
    .close_label("Close")
    .attribution(Text::new("© OpenStreetMap contributors").build(cx))
    .zoom_controls("Zoom in", "Zoom out")
    .build(cx)

// When a fetch is done, on whatever thread it ran:
proxy.send(move |s: &mut App, _| s.live.finished(id, bytes.map(Picture::from_bytes)));"#,
            )
            .note("The kit fetches nothing: the app hands it a picture per tile, and hears on_need for the ones it lacks. While one is on its way, the nearest coarser tile is drawn larger in its place.")
            .note("On a desktop two workers fetch the tiles with curl into the person's cache directory (weft-kit-gallery/tiles under ~/Library/Caches, %LOCALAPPDATA%, or $XDG_CACHE_HOME or ~/.cache); a browser fetches six at a time and keeps them in its own cache. A fetch that fails leaves the coarser tile and is tried again after 5 s, then 10 s, up to 5 min.")
            .note("Scripts and snapshots stay on the bundled tiles, so their pictures never depend on the network; WEFT_GALLERY_OFFLINE=1 keeps a window offline too.")
            .note("Drag pans, and a drag let go while moving carries on and slows. The buttons, + / - and a bubble zoom in a glide; Cmd or Ctrl with the wheel zooms about the pointer.")
            .note("Coarser tiles stay visible until the new tiles fade in. Press outside a pin's popup or use Escape to close it.")
            .note("Pins close together gather into a bubble; pressing it zooms onto them.")
            .note("Map data © OpenStreetMap contributors, under the ODbL; the attribution must stay visible."),
        )
        .build(s, cx)
}

pub fn canvas(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let chosen = if m.board.selection.is_empty() {
        "Nothing chosen".to_string()
    } else {
        format!("Chosen: {}", m.board.selection.join(", "))
    };
    let b = m.transform;
    // The stage is in a card, whose padding and border are 15 px a side. The targets keep their
    // places across it.
    let artboard = stage_w(cx, 690.0) - 30.0;
    let across = artboard / 660.0;
    DocPage::of("canvas")
        .example(
            Example::new(
                "canvas-board",
                "Board",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        Board::new("canvas-board-main", "Artboard", &m.board, |s: &mut App| {
                            &mut st(s).board
                        })
                        .size(stage_w(cx, 660.0), 340.0)
                        .tools("Select", "Hand")
                        .minimap("Overview")
                        .on_change(|s: &mut App, _| st(s).board_changes += 1)
                        .build(cx),
                    )
                    .child(readout(cx, "canvas-chosen", chosen)),
            )
            .description(
                "Drag on the empty board for a marquee, drag an item to move it; it snaps to the others' edges.",
            )
            .code(
                r#"let model = BoardModel::new(vec![
    BoardItem::new("title", "Title", CanvasBox::new(60.0, 60.0, 200.0, 64.0)),
    BoardItem::new("photo", "Photo", CanvasBox::new(320.0, 60.0, 180.0, 130.0)),
]);
Board::new("board", "Artboard", &s.board, |s: &mut App| &mut s.board)
    .size(660.0, 340.0)
    .tools("Select", "Hand")
    .minimap("Overview")
    .on_change(|s: &mut App, _| s.dirty = true)
    .build(cx)"#,
            )
            .note("Shift and a press add an item to the choice; the one chosen item has eight resize handles.")
            .note("item_view draws what an item shows; without it an item is a card with its label.")
            .note("Cmd or Ctrl with the wheel zooms about the pointer in a glide, as + / - and 0 do; the dots between the grid's dots fade in as it zooms, so the grid never jumps.")
            .note("The overview shows every item and the part in view; drag in it to move about."),
        )
        .example(
            Example::new(
                "canvas-transform",
                "TransformHandles",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        TransformHandles::new("canvas-transform-stage", "Artboard", m.transform)
                            .size(artboard, 260.0)
                            .snap_threshold(10.0)
                            .selection_label("Hero")
                            .targets([
                                ("Nav", CanvasBox::new(24.0 * across, 40.0, 120.0 * across, 80.0)),
                                ("Panel", CanvasBox::new(480.0 * across, 40.0, 150.0 * across, 120.0)),
                            ])
                            .on_change(|s: &mut App, _, next| st(s).transform = next)
                            .build(cx),
                    )
                    .child(readout(cx, "canvas-transform-box", format!(
                        "x {:.0} y {:.0} · {:.0} × {:.0} · {:.0}°",
                        b.x, b.y, b.w, b.h, b.rotation_deg
                    ))),
            )
            .description("Eight handles, a rotation knob, a size readout and snapping to the targets.")
            .code(
                r#"TransformHandles::new("xform", "Artboard", s.frame)
    .size(660.0, 260.0)
    .snap_threshold(10.0)
    .selection_label("Hero")
    .targets([("Nav", CanvasBox::new(24.0, 40.0, 120.0, 80.0))])
    .on_change(|s: &mut App, _, next| s.frame = next)
    .build(cx)"#,
            )
            .note("The arrow keys nudge the selection while the stage has the focus."),
        )
        .example(
            Example::new(
                "canvas-guides",
                "SnapGuides",
                col()
                    .size(stage_w(cx, 660.0), 160.0)
                    .child(SnapGuides::new(
                        [
                            SnapGuide {
                                axis: SnapAxis::Vertical,
                                position: 200.0,
                                start: 20.0,
                                end: 140.0,
                                gap_px: None,
                                gap_mid: None,
                            },
                            SnapGuide {
                                axis: SnapAxis::Horizontal,
                                position: 80.0,
                                start: 60.0,
                                end: 420.0,
                                gap_px: Some(24.0),
                                gap_mid: Some(312.0),
                            },
                        ],
                        stage_w(cx, 660.0),
                        160.0,
                    )
                    .tone(Tone::Danger)
                    .build(cx)),
            )
            .description("The guides alone, over an editor that does its own layout.")
            .code(
                r#"SnapGuides::new(guides, 660.0, 160.0)
    .tone(Tone::Danger)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

const MESHES: [&str; 3] = ["Torus", "Sphere", "Cube"];

pub fn scene(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let mesh = Rc::clone(&m.meshes[m.mesh]);
    let triangles = mesh.triangle_count();
    DocPage::of("scene")
        .example(
            Example::new(
                "scene-orbit",
                "Orbit camera",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(
                                Segmented::new("scene-mesh", "Mesh", MESHES)
                                    .selected(Some(m.mesh))
                                    .on_select(|s: &mut App, _, i| st(s).mesh = i)
                                    .build(cx),
                            )
                            .child(
                                Button::new("scene-reset", "Reset camera")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .on_press(|s: &mut App, _| {
                                        st(s).camera = weft_kit::OrbitCamera::new(35.0, 25.0, 4.0)
                                    })
                                    .build(cx),
                            ),
                    )
                    .child(
                        Scene3D::new("scene-view", "3D preview", mesh, &m.camera, |s: &mut App| {
                            &mut st(s).camera
                        })
                        .mesh_version(m.mesh as u64)
                        .size(stage_w(cx, 660.0), 320.0)
                        .color(t.colors.warning)
                        .build(cx),
                    )
                    .child(readout(cx, "scene-info", format!(
                        "{} · {triangles} triangles · yaw {:.0}° pitch {:.0}°",
                        MESHES[m.mesh], m.camera.yaw, m.camera.pitch
                    ))),
            )
            .description("Drag orbits, the wheel or a pinch zooms; the arrows and + / - work with the focus.")
            .code(
                r#"Scene3D::new("scene", "3D preview", Rc::new(Mesh::torus(1.0, 0.38, 32, 16)),
    &s.camera, |s: &mut App| &mut s.camera)
    .mesh_version(s.mesh_version)
    .size(660.0, 320.0)
    .color(t.colors.warning)
    .build(cx)"#,
            )
            .note("The GPU draws it with flat light, or a surface shader of yours; mesh_version tells it when the mesh changed."),
        )
        .example(
            Example::new(
                "scene-spin",
                "Spin and colour",
                Scene3D::new(
                    "scene-spinner",
                    "Spinning cube",
                    Rc::clone(&m.meshes[2]),
                    &m.spin_camera,
                    |s: &mut App| &mut st(s).spin_camera,
                )
                .size(240.0, 200.0)
                .color(t.colors.success)
                .spin(30.0)
                .mesh_version(2)
                .build(cx),
            )
            .code(
                r#"Scene3D::new("spin", "Spinning cube", Rc::new(Mesh::cube(1.6)), &s.camera, get)
    .color(t.colors.success)
    .spin(30.0)
    .build(cx)"#,
            )
            .note("spin turns the model by itself; under reduced motion it stays still."),
        )
        .build(s, cx)
}

/// The graph of the NodeGraph page.
pub fn graph() -> NodeGraphModel {
    let mut graph = NodeGraphModel::new(
        [
            GraphNode::new("load", "Load documents", 20.0, 40.0)
                .subtitle("S3 bucket")
                .outputs(["docs"]),
            GraphNode::new("embed", "Embed", 240.0, 20.0)
                .subtitle("text-embedding-3")
                .tone(Tone::Accent)
                .inputs(["docs"])
                .outputs(["vectors"]),
            GraphNode::new("filter", "Filter PII", 240.0, 170.0)
                .tone(Tone::Warning)
                .inputs(["docs"])
                .outputs(["clean"]),
            GraphNode::new("store", "Vector store", 460.0, 90.0)
                .tone(Tone::Success)
                .inputs(["vectors", "clean"]),
        ],
        [
            GraphEdge::new("load", 0, "embed", 0),
            GraphEdge::new("load", 0, "filter", 0),
            GraphEdge::new("embed", 0, "store", 0),
            GraphEdge::new("filter", 0, "store", 1),
        ],
    );
    graph.selected = Some("embed".into());
    graph
}

pub fn node_graph(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("node-graph")
        .example(
            Example::new(
                "node-graph-pipeline",
                "Pipeline",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        NodeGraph::editable("node-graph-main", &m.graph, |s: &mut App| {
                            &mut st(s).graph
                        })
                        .size(stage_w(cx, 660.0), 300.0)
                        .build(cx),
                    )
                    .child(readout(
                        cx,
                        "node-graph-selected",
                        format!(
                            "Selected: {} · {} wires",
                            m.graph.selected.as_deref().unwrap_or("none"),
                            m.graph.edges.len()
                        ),
                    )),
            )
            .description(
                "Drag a node and its wires follow. Pull a wire from an output to an input, or off an input to take it away.",
            )
            .code(
                r#"let model = NodeGraphModel::new([
    GraphNode::new("load", "Load documents", 20.0, 40.0).outputs(["docs"]),
    GraphNode::new("embed", "Embed", 240.0, 20.0)
        .tone(Tone::Accent).inputs(["docs"]).outputs(["vectors"]),
    GraphNode::new("store", "Vector store", 460.0, 90.0).inputs(["vectors"]),
], [
    GraphEdge::new("load", 0, "embed", 0),
    GraphEdge::new("embed", 0, "store", 0),
]);

NodeGraph::editable("graph", &s.graph, |s: &mut App| &mut s.graph)
    .size(660.0, 300.0)
    .on_change(|s: &mut App, _| s.dirty = true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The parts of the Schematic page's drawing.
pub fn schematic_parts() -> Vec<SchematicPart> {
    vec![
        SchematicPart::new("tank", "Feed tank", (1.0, 2.0), (2.0, 4.0)).shape(PartShape::Vessel),
        SchematicPart::new("pump", "P-101", (5.0, 3.0), (2.0, 2.0))
            .shape(PartShape::Circle)
            .note("1450 rpm"),
        SchematicPart::new("hx", "Exchanger", (9.0, 2.0), (3.0, 2.0))
            .state(PartState::Warning, "Outlet 86 °C"),
        SchematicPart::new("valve", "V-12", (9.0, 5.0), (2.0, 1.0))
            .state(PartState::Fault, "Stuck closed"),
    ]
}

pub fn schematic(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let chosen = if m.schematic.selection.is_empty() {
        "Selected: none".to_string()
    } else {
        format!("Selected: {}", m.schematic.selection.join(", "))
    };
    DocPage::of("schematic")
        .example(
            Example::new(
                "schematic-process",
                "Process",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child({
                        let drawing = Schematic::new("schematic-main", "Cooling loop", 16, 8)
                            .cell(40.0)
                            .model(&m.schematic, |s: &mut App| &mut st(s).schematic)
                            .line(SchematicLine::new("tank", "pump").arrow(true))
                            .line(SchematicLine::new("pump", "hx").arrow(true))
                            .line(SchematicLine::new("hx", "valve"))
                            .callout((13.0, 1.0), "Return to tank")
                            .title_row("Drawing", "CL-01")
                            .title_row("Rev", "C")
                            .build(cx);
                        if crate::narrow(cx) {
                            // The drawing keeps its size, and the window scrolls across it.
                            let sheet = row().key("schematic-sheet").w_full().scroll_x();
                            sheet.child(drawing.shrink(0.0))
                        } else {
                            drawing
                        }
                    })
                    .child(readout(cx, "schematic-selected", chosen)),
            )
            .description(
                "Drag a part: its lines follow, and let go it settles in whole cells. Shift and a press add a part to the choice.",
            )
            .code(
                r#"let model = SchematicModel::new([
    SchematicPart::new("tank", "Feed tank", (1.0, 2.0), (2.0, 4.0)).shape(PartShape::Vessel),
    SchematicPart::new("pump", "P-101", (5.0, 3.0), (2.0, 2.0)).shape(PartShape::Circle),
    SchematicPart::new("hx", "Exchanger", (9.0, 2.0), (3.0, 2.0))
        .state(PartState::Warning, "Outlet 86 °C"),
]);
Schematic::new("schematic", "Cooling loop", 16, 8)
    .cell(40.0)
    .model(&s.model, |s: &mut App| &mut s.model)
    .line(SchematicLine::new("tank", "pump").arrow(true))
    .callout((13.0, 1.0), "Return to tank")
    .title_row("Drawing", "CL-01")
    .build(cx)"#,
            )
            .note(
                "A part takes a tone only when something is wrong, and its note says so in words.",
            )
            .note("Lines turn on rounded elbows and meet each part at a port. The part under the pointer and the chosen ones draw their lines in the accent.")
            .note("With the focus on a part, the arrows move the choice a cell and Escape clears it; a press on the empty sheet clears it too.")
            .note("Without a model, Schematic::part draws a drawing that is only looked at."),
        )
        .build(s, cx)
}
