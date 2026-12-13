//! Standard and conversational component bindings mapping [`weft_genui::library`] schemas onto
//! `weft-kit` widgets and read-only chart adapters.

use std::collections::BTreeMap;

use weft::{
    Align, Builtin, Cursor, El, Family, Justify, Role, TextAlign, col, el, icon, row, text,
    wrap_row,
};
use weft_genui::{
    ActionSpec, FieldRules, GenUiLibrary, PropValue, StatePath, UiNode, UiNodeKind, Value,
    chat_library, safe_open_url, standard_library,
};
use weft_md::Markdown;

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::chart::{BarChart, BarPoint};
use crate::check::{Check, Checkbox, RadioButton, Switch, SwitchSize};
use crate::choice::Tone;
use crate::code_block::CodeBlock;
use crate::containers::{Accordion, AccordionItem, Collapsible};
use crate::dataviz_charts::{RadarChart, RadarSeries};
use crate::divider::Divider;
use crate::donut_chart::{PieChart, PieSlice};
use crate::gauge::Sparkline;
use crate::heatmap_grid::{Heatmap, HeatmapRow};
use crate::icon_provider::IconProvider;
use crate::line_chart::{LineChart, LineSeries};
use crate::look::{Press, Pressing, pressable, tone_color, tone_ink};
use crate::segment_track::{Segment, SegmentTrack};
use crate::select::Select;
use crate::slider::{Slider, SliderEvent};
use crate::tag::{Tag, TagSize};
use crate::text_input::{TextInput, Textarea};

use super::view::{GenUiActionEvent, MAX_RENDER_DEPTH, RenderCtx};

/// Returns the full standard generative UI library (`root = Stack(...)`) bound to `weft-kit`.
pub fn standard_kit_library() -> GenUiLibrary {
    standard_library()
}

/// Returns the conversational turn generative UI library (`root = Card(...)`) bound to `weft-kit`.
pub fn chat_kit_library() -> GenUiLibrary {
    chat_library()
}

/// Returns `true` if `name` has a native `weft-kit` renderer binding.
pub fn is_bound_component(name: &str) -> bool {
    resolve_kit_component(name).is_some()
}

/// Exhaustive catalog of every component registered across [`standard_kit_library`] and
/// [`chat_kit_library`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KitComponent {
    // 6.1 Layout & Structural Chrome (15 shared + Stack + Modal)
    Stack,
    Card,
    CardHeader,
    SectionBlock,
    SectionItem,
    Accordion,
    AccordionItem,
    Tabs,
    TabItem,
    Carousel,
    Separator,
    CompositeCardBlock,
    ContextCardBlock,
    OverviewCardBlock,
    SnippetCardBlock,
    VisualCardBlock,
    Modal,
    // 6.2 Content, Typography & Media (21 shared)
    Text,
    BoldText,
    TextContent,
    InlineHeader,
    Label,
    MarkDownRenderer,
    CodeBlock,
    Callout,
    TextCallout,
    MetricIndicator,
    Tag,
    TagBlock,
    Chips,
    ChipItem,
    Icon,
    IconText,
    Image,
    ImageBlock,
    ImageGallery,
    ImageText,
    ImageTextLarge,
    // 6.3 Lists, Steps & Tables (8 shared + EditableTable)
    ListBlock,
    ListItem,
    EntityList,
    EntityItem,
    Steps,
    StepEntry,
    Table,
    TableCol,
    EditableTable,
    // 6.4 Interactive Forms & Actions (16 shared + FollowUpBlock + FollowUpItem)
    Form,
    FormControl,
    Input,
    TextArea,
    Select,
    SelectOpt,
    DatePicker,
    Slider,
    CheckBoxGroup,
    RadioGroup,
    SwitchGroup,
    OptionCards,
    OptionCardItem,
    Button,
    IconButton,
    Buttons,
    FollowUpBlock,
    FollowUpItem,
    // 6.5 Read-Only Chart Adapters (6 shared)
    BarChart,
    LineChart,
    PieChart,
    RadarChart,
    Heatmap,
    Sparkline,
}

fn resolve_kit_component(name: &str) -> Option<KitComponent> {
    if !name.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
        return None;
    }
    Some(match name.to_ascii_lowercase().as_str() {
        "stack" => KitComponent::Stack,
        "card" => KitComponent::Card,
        "cardheader" => KitComponent::CardHeader,
        "sectionblock" => KitComponent::SectionBlock,
        "sectionitem" => KitComponent::SectionItem,
        "accordion" => KitComponent::Accordion,
        "accordionitem" => KitComponent::AccordionItem,
        "tabs" => KitComponent::Tabs,
        "tabitem" => KitComponent::TabItem,
        "carousel" => KitComponent::Carousel,
        "separator" => KitComponent::Separator,
        "compositecardblock" => KitComponent::CompositeCardBlock,
        "contextcardblock" => KitComponent::ContextCardBlock,
        "overviewcardblock" => KitComponent::OverviewCardBlock,
        "snippetcardblock" => KitComponent::SnippetCardBlock,
        "visualcardblock" => KitComponent::VisualCardBlock,
        "modal" => KitComponent::Modal,
        "text" => KitComponent::Text,
        "boldtext" => KitComponent::BoldText,
        "textcontent" => KitComponent::TextContent,
        "inlineheader" => KitComponent::InlineHeader,
        "label" => KitComponent::Label,
        "markdownrenderer" => KitComponent::MarkDownRenderer,
        "codeblock" => KitComponent::CodeBlock,
        "callout" => KitComponent::Callout,
        "textcallout" => KitComponent::TextCallout,
        "metricindicator" => KitComponent::MetricIndicator,
        "tag" => KitComponent::Tag,
        "tagblock" => KitComponent::TagBlock,
        "chips" => KitComponent::Chips,
        "chipitem" => KitComponent::ChipItem,
        "icon" => KitComponent::Icon,
        "icontext" => KitComponent::IconText,
        "image" => KitComponent::Image,
        "imageblock" => KitComponent::ImageBlock,
        "imagegallery" => KitComponent::ImageGallery,
        "imagetext" => KitComponent::ImageText,
        "imagetextlarge" => KitComponent::ImageTextLarge,
        "listblock" => KitComponent::ListBlock,
        "listitem" => KitComponent::ListItem,
        "entitylist" => KitComponent::EntityList,
        "entityitem" => KitComponent::EntityItem,
        "steps" => KitComponent::Steps,
        "stepentry" => KitComponent::StepEntry,
        "table" => KitComponent::Table,
        "tablecol" => KitComponent::TableCol,
        "editabletable" => KitComponent::EditableTable,
        "form" => KitComponent::Form,
        "formcontrol" => KitComponent::FormControl,
        "input" => KitComponent::Input,
        "textarea" => KitComponent::TextArea,
        "select" => KitComponent::Select,
        "selectopt" => KitComponent::SelectOpt,
        "datepicker" => KitComponent::DatePicker,
        "slider" => KitComponent::Slider,
        "checkboxgroup" => KitComponent::CheckBoxGroup,
        "radiogroup" => KitComponent::RadioGroup,
        "switchgroup" => KitComponent::SwitchGroup,
        "optioncards" => KitComponent::OptionCards,
        "optioncarditem" => KitComponent::OptionCardItem,
        "button" => KitComponent::Button,
        "iconbutton" => KitComponent::IconButton,
        "buttons" => KitComponent::Buttons,
        "followupblock" => KitComponent::FollowUpBlock,
        "followupitem" => KitComponent::FollowUpItem,
        "barchart" => KitComponent::BarChart,
        "linechart" => KitComponent::LineChart,
        "piechart" => KitComponent::PieChart,
        "radarchart" => KitComponent::RadarChart,
        "heatmap" => KitComponent::Heatmap,
        "sparkline" => KitComponent::Sparkline,
        _ => return None,
    })
}

pub(crate) fn render_component<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    node: &UiNode,
    name: &str,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let Some(kind) = resolve_kit_component(name) else {
        return render_unknown(ctx, name, node_key);
    };
    match kind {
        KitComponent::Stack => render_stack(ctx, props, node_key, depth),
        KitComponent::Card => render_card(ctx, props, node_key, depth),
        KitComponent::CardHeader => render_card_header(ctx, props, node_key, depth),
        KitComponent::SectionBlock => render_section_block(ctx, props, node_key, depth),
        KitComponent::SectionItem => render_section_item(ctx, props, node_key, depth),
        KitComponent::Accordion => render_accordion(ctx, props, node_key, depth),
        KitComponent::AccordionItem => {
            render_accordion_item_standalone(ctx, props, node_key, depth)
        }
        KitComponent::Tabs => render_tabs(ctx, props, node_key, depth),
        KitComponent::TabItem => render_tab_item_standalone(ctx, props, node_key, depth),
        KitComponent::Carousel => render_carousel(ctx, props, node_key, depth),
        KitComponent::Separator => render_separator(ctx, props, node_key),
        KitComponent::CompositeCardBlock => render_composite_card(ctx, props, node_key, depth),
        KitComponent::ContextCardBlock => render_context_card(ctx, props, node_key),
        KitComponent::OverviewCardBlock => render_overview_card(ctx, props, node_key, depth),
        KitComponent::SnippetCardBlock => render_snippet_card(ctx, props, node_key),
        KitComponent::VisualCardBlock => render_visual_card(ctx, props, node_key, depth),
        KitComponent::Modal => render_modal(ctx, props, node_key, depth),
        KitComponent::Text => build_text_node(ctx, props, node_key),
        KitComponent::BoldText => build_bold_node(ctx, props, node_key),
        KitComponent::TextContent => render_text_content(ctx, props, node_key),
        KitComponent::InlineHeader => render_inline_header(ctx, props, node_key),
        KitComponent::Label => build_label_node(ctx, props, node_key),
        KitComponent::MarkDownRenderer => render_markdown(ctx, props, node_key),
        KitComponent::CodeBlock => render_code_block(ctx, props, node_key),
        KitComponent::Callout => render_callout(ctx, props, node_key),
        KitComponent::TextCallout => render_text_callout(ctx, props, node_key),
        KitComponent::MetricIndicator => render_metric_indicator(ctx, props, node_key),
        KitComponent::Tag => render_tag(ctx, props, node_key),
        KitComponent::TagBlock => render_tag_block(ctx, props, node_key, depth),
        KitComponent::Chips => render_chips(ctx, props, node_key),
        KitComponent::ChipItem => render_chip_item_standalone(ctx, props, node_key),
        KitComponent::Icon => render_icon(ctx, props, node_key),
        KitComponent::IconText => build_icon_row(ctx, props, node_key),
        KitComponent::Image => render_image(ctx, props, node_key),
        KitComponent::ImageBlock => render_image_block(ctx, props, node_key),
        KitComponent::ImageGallery => render_image_gallery(ctx, props, node_key, depth),
        KitComponent::ImageText => build_media_card(ctx, props, node_key, false),
        KitComponent::ImageTextLarge => build_media_card(ctx, props, node_key, true),
        KitComponent::ListBlock => render_list_block(ctx, props, node_key, depth),
        KitComponent::ListItem => render_list_item(ctx, props, node_key, depth),
        KitComponent::EntityList => render_entity_list(ctx, props, node_key, depth),
        KitComponent::EntityItem => render_entity_item(ctx, props, node_key),
        KitComponent::Steps => render_steps(ctx, props, node_key),
        KitComponent::StepEntry => render_step_entry_standalone(ctx, props, node_key),
        KitComponent::Table => render_table(ctx, props, node_key),
        KitComponent::TableCol => render_table_col_standalone(ctx, props, node_key),
        KitComponent::EditableTable => render_editable_table(ctx, props, node_key),
        KitComponent::Form => render_form(ctx, node, props, node_key, depth),
        KitComponent::FormControl => render_form_control(ctx, props, node_key, depth),
        KitComponent::Input => render_input(ctx, props, node_key, false),
        KitComponent::TextArea => render_textarea(ctx, props, node_key),
        KitComponent::Select => render_select(ctx, props, node_key),
        KitComponent::SelectOpt => render_select_opt_standalone(ctx, props, node_key),
        KitComponent::DatePicker => render_input(ctx, props, node_key, true),
        KitComponent::Slider => render_slider(ctx, props, node_key),
        KitComponent::CheckBoxGroup => render_checkbox_group(ctx, props, node_key),
        KitComponent::RadioGroup => render_radio_group(ctx, props, node_key),
        KitComponent::SwitchGroup => render_switch_group(ctx, props, node_key),
        KitComponent::OptionCards => render_option_cards(ctx, props, node_key),
        KitComponent::OptionCardItem => render_option_card_standalone(ctx, props, node_key),
        KitComponent::Button => render_button(ctx, props, node_key),
        KitComponent::IconButton => render_icon_button(ctx, props, node_key),
        KitComponent::Buttons => render_buttons(ctx, props, node_key, depth),
        KitComponent::FollowUpBlock => render_follow_up_block(ctx, props, node_key, depth),
        KitComponent::FollowUpItem => render_follow_up_item(ctx, props, node_key),
        KitComponent::BarChart => render_bar_chart(ctx, props, node_key),
        KitComponent::LineChart => render_line_chart(ctx, props, node_key),
        KitComponent::PieChart => render_pie_chart(ctx, props, node_key),
        KitComponent::RadarChart => render_radar_chart(ctx, props, node_key),
        KitComponent::Heatmap => render_heatmap(ctx, props, node_key),
        KitComponent::Sparkline => render_sparkline(ctx, props, node_key),
    }
}

// ---------------------------------------------------------------------------
// Prop Extraction Helpers (non-speaking identifiers, zero English literals)
// ---------------------------------------------------------------------------

fn prop_str(props: &BTreeMap<String, PropValue>, k: &str) -> String {
    match props.get(k).and_then(PropValue::as_value) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => Value::Number(*n).to_display_string(),
        Some(Value::Bool(b)) => Value::Bool(*b).to_display_string(),
        _ => String::new(),
    }
}

fn prop_opt_str(props: &BTreeMap<String, PropValue>, k: &str) -> Option<String> {
    let s = prop_str(props, k);
    if s.is_empty() { None } else { Some(s) }
}

fn prop_f64(props: &BTreeMap<String, PropValue>, k: &str) -> Option<f64> {
    props
        .get(k)
        .and_then(PropValue::as_value)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
}

fn prop_bool(props: &BTreeMap<String, PropValue>, k: &str, default: bool) -> bool {
    props
        .get(k)
        .and_then(PropValue::as_value)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn prop_val<'a>(props: &'a BTreeMap<String, PropValue>, k: &str) -> Option<&'a Value> {
    props.get(k).and_then(PropValue::as_value)
}

fn prop_node<'a>(props: &'a BTreeMap<String, PropValue>, k: &str) -> Option<&'a UiNode> {
    props.get(k).and_then(PropValue::as_node)
}

fn prop_nodes<'a>(props: &'a BTreeMap<String, PropValue>, k: &str) -> &'a [UiNode] {
    props
        .get(k)
        .and_then(PropValue::as_node_list)
        .unwrap_or(&[])
}

fn prop_action<'a>(props: &'a BTreeMap<String, PropValue>, k: &str) -> Option<&'a ActionSpec> {
    props.get(k).and_then(PropValue::as_action)
}

fn prop_binding_path(props: &BTreeMap<String, PropValue>, k: &str) -> Option<StatePath> {
    match props.get(k) {
        Some(PropValue::Binding { path, .. }) => Some(path.clone()),
        _ => None,
    }
}

fn parse_tone(raw: &str) -> Tone {
    match raw.to_ascii_lowercase().as_str() {
        "info" | "accent" => Tone::Accent,
        "success" => Tone::Success,
        "warning" => Tone::Warning,
        "danger" | "error" => Tone::Danger,
        _ => Tone::Neutral,
    }
}

fn prop_tone(props: &BTreeMap<String, PropValue>, k: &str) -> Tone {
    parse_tone(&prop_str(props, k))
}

fn resolve_icon_glyph(name: &str, fallback: Builtin) -> weft::Icon {
    if !name.is_empty()
        && let Some(found) = IconProvider::get(name)
    {
        return found;
    }
    fallback.into()
}

fn resolve_builtin(name: &str) -> Option<Builtin> {
    if name.is_empty() {
        None
    } else {
        Builtin::from_name(name)
    }
}

fn field_key(prefix: &str, kind: &str, name: &str, fallback_key: &str) -> String {
    if name.is_empty() {
        fallback_key.to_string()
    } else {
        format!("{prefix}:{kind}:{name}")
    }
}

fn render_unknown<S: 'static>(ctx: &RenderCtx<'_, '_, S>, name: &str, node_key: &str) -> El<S> {
    let t = ctx.cx.theme();
    let msg = (ctx.labels.format_unknown_component)(name);
    card_frame(t, CardStyle::Sunken, row())
        .key(format!("{node_key}:unk"))
        .w_full()
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(
            icon(Builtin::Info)
                .size(13.0)
                .color(t.colors.text_muted)
                .el(),
        )
        .child(
            text(msg)
                .font_size(t.text.xs.size)
                .color(t.colors.text_muted),
        )
}

fn render_field_error<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    field: &str,
    key_base: &str,
) -> Option<El<S>> {
    if field.is_empty() {
        return None;
    }
    let err_msg = ctx.session.validation_error_message(field, &ctx.labels)?;
    let t = ctx.cx.theme();
    Some(
        text(err_msg)
            .key(format!("{key_base}:err"))
            .role(Role::Alert)
            .font_size(t.text.xs.size)
            .color(tone_ink(t, Tone::Danger))
            .wrap(true),
    )
}

// ---------------------------------------------------------------------------
// 6.1 Layout & Structural Chrome
// ---------------------------------------------------------------------------

fn render_stack<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let dir = prop_str(props, "direction");
    let horizontal = dir.eq_ignore_ascii_case("horizontal");
    let wrap_on = prop_bool(props, "wrap", false);
    let gap = match prop_str(props, "gap").to_ascii_lowercase().as_str() {
        "none" => 0.0,
        "xs" => t.spacing.s1,
        "sm" => t.spacing.s2,
        "lg" => t.spacing.s4,
        _ => t.spacing.s3,
    };
    let align = match prop_str(props, "align").to_ascii_lowercase().as_str() {
        "center" => Align::Center,
        "end" => Align::End,
        "stretch" => Align::Stretch,
        _ => Align::Start,
    };

    let mut box_el = if horizontal && wrap_on {
        wrap_row().w_full().gap(gap).align(align)
    } else if horizontal {
        row().w_full().gap(gap).align(align)
    } else {
        col().w_full().gap(gap).align(align)
    }
    .key(node_key);

    for (i, child) in prop_nodes(props, "children").iter().enumerate() {
        let ck = format!("{node_key}:c{i}");
        box_el = box_el.child(ctx.render_node(child, &ck, depth + 1));
    }
    box_el
}

fn render_card<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let style = match prop_str(props, "variant").to_ascii_lowercase().as_str() {
        "elevated" => CardStyle::Raised,
        "sunken" => CardStyle::Sunken,
        _ => CardStyle::Panel,
    };
    let pad = match prop_str(props, "padding").to_ascii_lowercase().as_str() {
        "sm" => t.spacing.s2,
        "lg" => t.spacing.s4,
        _ => t.spacing.s3,
    };

    let mut box_el = card_frame(t, style, col())
        .key(node_key)
        .w_full()
        .pad(pad)
        .gap(t.spacing.s2);
    for (i, child) in prop_nodes(props, "children").iter().enumerate() {
        let ck = format!("{node_key}:c{i}");
        box_el = box_el.child(ctx.render_node(child, &ck, depth + 1));
    }
    box_el
}

fn render_card_header<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let sub = prop_opt_str(props, "subtitle");
    let badge = prop_opt_str(props, "badge");

    let mut head_text = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.5).child(
        text(ttl)
            .role(Role::Heading)
            .font_size(t.text.md.size)
            .weight(t.text.weight.semibold)
            .color(c.text_strong)
            .wrap(true),
    );
    if let Some(s) = sub {
        head_text = head_text.child(
            text(s)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }

    let mut bar = row()
        .key(node_key)
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(head_text);
    if let Some(b) = badge {
        bar = bar.child(
            Tag::new(b)
                .tone(Tone::Accent)
                .size(TagSize::Small)
                .build(ctx.cx),
        );
    }
    if let Some(act_node) = prop_node(props, "action") {
        let ak = format!("{node_key}:act");
        bar = bar.child(ctx.render_node(act_node, &ak, depth + 1));
    }
    bar
}

fn render_section_block<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let mut out = col().key(node_key).w_full().gap(t.spacing.s2);
    if let Some(ttl) = prop_opt_str(props, "title") {
        out = out.child(
            text(ttl)
                .role(Role::Heading)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        );
    }
    for (i, sec) in prop_nodes(props, "sections").iter().enumerate() {
        let sk = format!("{node_key}:s{i}");
        out = out.child(ctx.render_node(sec, &sk, depth + 1));
    }
    out
}

fn render_section_item<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let ttl = prop_str(props, "title");
    let sub = prop_opt_str(props, "subtitle");
    let default_collapsed = prop_bool(props, "collapsed", false);
    let collapsed = ctx
        .session
        .section_is_collapsed(node_key, default_collapsed);

    let mut body = col().w_full().gap(t.spacing.s2);
    for (i, ch) in prop_nodes(props, "children").iter().enumerate() {
        let ck = format!("{node_key}:c{i}");
        body = body.child(ctx.render_node(ch, &ck, depth + 1));
    }

    let mut coll = Collapsible::new(node_key, ttl, !collapsed).body(body);
    if let Some(s) = sub {
        coll = coll.subtitle(s);
    }
    if let Some(write) = ctx.write.clone() {
        let k = node_key.to_string();
        coll = coll.on_toggle(move |s, _, _| {
            if let Some(sess) = write(s) {
                sess.toggle_section(&k, default_collapsed);
            }
        });
    }
    coll.build(ctx.cx)
}

fn render_accordion<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let multiple = prop_bool(props, "multiple", false);
    let defaults: Vec<String> = prop_val(props, "default_open")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let open_ids = ctx.session.accordion_open_ids(node_key, &defaults);

    let mut acc = Accordion::new(node_key, open_ids);
    for (i, item_node) in prop_nodes(props, "items").iter().enumerate() {
        if let UiNodeKind::Component { props: iprops, .. } = &item_node.kind {
            let id = prop_opt_str(iprops, "id").unwrap_or_else(|| format!("i{i}"));
            let ttl = prop_str(iprops, "title");
            let mut body = col().w_full().gap(t.spacing.s2);
            for (ci, ch) in prop_nodes(iprops, "children").iter().enumerate() {
                let ck = format!("{node_key}:a{i}:c{ci}");
                body = body.child(ctx.render_node(ch, &ck, depth + 1));
            }
            acc = acc.item(AccordionItem::new(id, ttl, body));
        }
    }
    if let Some(write) = ctx.write.clone() {
        let k = node_key.to_string();
        acc = acc.on_toggle(move |s, _, id| {
            if let Some(sess) = write(s) {
                sess.toggle_accordion(&k, &id, multiple, &defaults);
            }
        });
    }
    acc.build(ctx.cx)
}

fn render_accordion_item_standalone<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    render_section_item(ctx, props, node_key, depth)
}

fn render_tabs<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let items = prop_nodes(props, "items");
    let mut tabs: Vec<(String, String, Option<Builtin>, &[UiNode])> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if let UiNodeKind::Component { props: iprops, .. } = &item.kind {
            let id = prop_opt_str(iprops, "id").unwrap_or_else(|| format!("t{i}"));
            let lbl = prop_opt_str(iprops, "label").unwrap_or_else(|| id.clone());
            let ic = prop_opt_str(iprops, "icon").and_then(|n| resolve_builtin(&n));
            let children = prop_nodes(iprops, "children");
            tabs.push((id, lbl, ic, children));
        }
    }
    if tabs.is_empty() {
        return el().key(node_key);
    }

    let active_binding = prop_binding_path(props, "active");
    let prop_active = prop_opt_str(props, "active");
    let active_id = if active_binding.is_some() {
        prop_active.unwrap_or_else(|| tabs[0].0.clone())
    } else {
        ctx.session
            .active_tab(node_key)
            .map(str::to_string)
            .or(prop_active)
            .unwrap_or_else(|| tabs[0].0.clone())
    };
    let active_idx = tabs
        .iter()
        .position(|(id, _, _, _)| id == &active_id)
        .unwrap_or(0);

    let mut track = SegmentTrack::new(format!("{node_key}:bar"), ctx.labels.region.clone())
        .role(Role::TabList)
        .size(ButtonSize::Compact)
        .equal(false)
        .selected(Some(active_idx));
    for (_, lbl, ic, _) in &tabs {
        let mut seg = Segment::new(lbl.clone());
        if let Some(b) = ic {
            seg = seg.icon(*b);
        }
        track = track.segment(seg);
    }
    let write = ctx.write.clone();
    let tab_ids: Vec<String> = tabs.iter().map(|(id, _, _, _)| id.clone()).collect();
    let tab_lbls: Vec<String> = tabs.iter().map(|(_, l, _, _)| l.clone()).collect();
    let tab_key = node_key.to_string();
    let bar = track.build_with(ctx.cx, |i, cell| {
        let mut cell = cell
            .key(format!("{tab_key}:tab:{}", tab_ids[i]))
            .role(Role::Tab)
            .label(tab_lbls[i].clone())
            .selected(i == active_idx)
            .focusable();
        if let Some(w) = write.clone() {
            let next_id = tab_ids[i].clone();
            let bpath = active_binding.clone();
            let tk = tab_key.clone();
            cell = cell.on_press_with(move |s, _| {
                if let Some(sess) = w(s) {
                    if let Some(p) = &bpath {
                        sess.set_state(p, Value::String(next_id.clone()));
                    } else {
                        sess.set_active_tab(&tk, &next_id);
                    }
                }
            });
        }
        cell
    });

    let mut panel = col()
        .key(format!("{node_key}:panel"))
        .role(Role::TabPanel)
        .w_full()
        .gap(t.spacing.s2);
    for (ci, ch) in tabs[active_idx].3.iter().enumerate() {
        let ck = format!("{node_key}:p{active_idx}:c{ci}");
        panel = panel.child(ctx.render_node(ch, &ck, depth + 1));
    }

    col()
        .key(node_key)
        .w_full()
        .gap(t.spacing.s2)
        .child(bar)
        .child(panel)
}

fn render_tab_item_standalone<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let mut out = col().key(node_key).w_full().gap(t.spacing.s2);
    for (i, ch) in prop_nodes(props, "children").iter().enumerate() {
        let ck = format!("{node_key}:c{i}");
        out = out.child(ctx.render_node(ch, &ck, depth + 1));
    }
    out
}

fn render_carousel<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let items = prop_nodes(props, "items");
    if items.is_empty() {
        return el().key(node_key);
    }
    let show_dots = prop_bool(props, "show_dots", true);
    let active_binding = prop_binding_path(props, "active");
    let raw_idx = if active_binding.is_some() {
        prop_f64(props, "active").unwrap_or(0.0).max(0.0) as usize
    } else {
        ctx.session.carousel_pos(node_key)
    };
    let idx = raw_idx.min(items.len() - 1);
    let len = items.len();

    let slide_key = format!("{node_key}:s{idx}");
    let slide = ctx.render_node(&items[idx], &slide_key, depth + 1);

    let prev_idx = if idx == 0 { len - 1 } else { idx - 1 };
    let next_idx = (idx + 1) % len;

    let mut prev_btn = IconButton::new(
        format!("{node_key}:prev"),
        ctx.labels.previous.clone(),
        Builtin::ChevronLeft,
    )
    .variant(ButtonVariant::Secondary)
    .size(ButtonSize::XSmall);
    let mut next_btn = IconButton::new(
        format!("{node_key}:next"),
        ctx.labels.next.clone(),
        Builtin::ChevronRight,
    )
    .variant(ButtonVariant::Secondary)
    .size(ButtonSize::XSmall);

    if let Some(w) = ctx.write.clone() {
        let bp = active_binding.clone();
        let nk = node_key.to_string();
        prev_btn = prev_btn.on_press(move |s, _| {
            if let Some(sess) = w(s) {
                if let Some(p) = &bp {
                    sess.set_state(p, Value::Number(prev_idx as f64));
                } else {
                    sess.set_carousel_pos(&nk, prev_idx);
                }
            }
        });
    }
    if let Some(w) = ctx.write.clone() {
        let bp = active_binding;
        let nk = node_key.to_string();
        next_btn = next_btn.on_press(move |s, _| {
            if let Some(sess) = w(s) {
                if let Some(p) = &bp {
                    sess.set_state(p, Value::Number(next_idx as f64));
                } else {
                    sess.set_carousel_pos(&nk, next_idx);
                }
            }
        });
    }

    let mut controls = row()
        .w_full()
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(t.spacing.s2)
        .child(prev_btn.build(ctx.cx));

    if show_dots {
        let mut dots = row()
            .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
            .align(Align::Center);
        for i in 0..len {
            let dot_h = (t.spacing.s1 + t.spacing.s2) * 0.5;
            dots = dots.child(
                el().size(if i == idx { t.spacing.s4 } else { dot_h }, dot_h)
                    .radius(t.radii.pill)
                    .fill(if i == idx { c.accent } else { c.line_strong }),
            );
        }
        controls = controls.child(dots);
    }

    controls = controls.child(next_btn.build(ctx.cx));

    col()
        .key(node_key)
        .w_full()
        .gap(t.spacing.s2)
        .child(slide)
        .child(controls)
}

fn render_separator<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let orient = prop_str(props, "orientation");
    let mut div = if orient.eq_ignore_ascii_case("vertical") {
        Divider::vertical()
    } else {
        Divider::horizontal()
    };
    if let Some(lbl) = prop_opt_str(props, "label") {
        div = div.label(lbl);
    }
    div.build(ctx.cx).key(node_key)
}

fn render_composite_card<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let mut card = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .pad(t.spacing.s3)
        .gap(t.spacing.s2);

    if let Some(h) = prop_node(props, "header") {
        let hk = format!("{node_key}:hdr");
        card = card
            .child(ctx.render_node(h, &hk, depth + 1))
            .child(Divider::horizontal().build(ctx.cx));
    }
    for (i, ch) in prop_nodes(props, "body").iter().enumerate() {
        let bk = format!("{node_key}:b{i}");
        card = card.child(ctx.render_node(ch, &bk, depth + 1));
    }
    let footers = prop_nodes(props, "footer");
    if !footers.is_empty() {
        let mut frow = wrap_row().w_full().gap(t.spacing.s2);
        for (i, ch) in footers.iter().enumerate() {
            let fk = format!("{node_key}:f{i}");
            frow = frow.child(ctx.render_node(ch, &fk, depth + 1));
        }
        card = card.child(Divider::horizontal().build(ctx.cx)).child(frow);
    }
    card
}

fn render_context_card<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let desc = prop_str(props, "description");
    let ic = prop_opt_str(props, "icon");

    let mut head = row().w_full().align(Align::Center).gap(t.spacing.s2);
    if let Some(name) = ic {
        head = head.child(
            icon(resolve_icon_glyph(&name, Builtin::Info))
                .size(15.0)
                .color(c.accent)
                .el(),
        );
    }
    head = head.child(
        text(ttl.clone())
            .font_size(t.text.sm.size)
            .weight(t.text.weight.semibold)
            .color(c.text_strong)
            .grow(1.0)
            .min_w(0.0),
    );

    let mut inner = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .pad(t.spacing.s3)
        .gap(t.spacing.s2)
        .child(head)
        .child(
            text(desc)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );

    if let Some(Value::Object(meta)) = prop_val(props, "meta")
        && !meta.is_empty()
    {
        let mut pills = wrap_row().w_full().gap(t.spacing.s1);
        for (k, v) in meta {
            pills = pills.child(
                Tag::new(format!("{k}: {}", v.to_display_string()))
                    .size(TagSize::Small)
                    .build(ctx.cx),
            );
        }
        inner = inner.child(pills);
    }

    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        inner = pressable(t, inner, false)
            .press(t, Press::Card)
            .role(Role::Button)
            .label(ttl)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| disp.dispatch_action(s, a, &act));
    }
    inner
}

fn render_overview_card<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");

    let mut out = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .pad(t.spacing.s3)
        .gap(t.spacing.s3)
        .child(
            text(ttl)
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );

    if let Some(sum) = prop_opt_str(props, "summary") {
        out = out.child(
            text(sum)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }

    let mut grid = wrap_row().w_full().gap(t.spacing.s2);
    for (i, m) in prop_nodes(props, "metrics").iter().enumerate() {
        let mk = format!("{node_key}:m{i}");
        grid = grid.child(ctx.render_node(m, &mk, depth + 1));
    }
    out = out.child(grid);

    if let Some(foot) = prop_node(props, "footer") {
        let fk = format!("{node_key}:ft");
        out = out
            .child(Divider::horizontal().build(ctx.cx))
            .child(ctx.render_node(foot, &fk, depth + 1));
    }
    out
}

fn render_snippet_card<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let code = prop_str(props, "code");
    let lang = prop_str(props, "language");

    let mut head = row().w_full().align(Align::Center).gap(t.spacing.s2).child(
        text(ttl)
            .font_size(t.text.sm.size)
            .weight(t.text.weight.semibold)
            .color(c.text_strong)
            .grow(1.0)
            .min_w(0.0),
    );
    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        head = head.child(
            IconButton::new(
                format!("{node_key}:act"),
                ctx.labels.region.clone(),
                Builtin::Play,
            )
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::XSmall)
            .on_press(move |s, a| disp.dispatch_action(s, a, &act))
            .build(ctx.cx),
        );
    }

    let mut out = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .pad(t.spacing.s3)
        .gap(t.spacing.s2)
        .child(head)
        .child(CodeBlock::new(format!("{node_key}:code"), lang, code).build(ctx.cx));

    if let Some(cap) = prop_opt_str(props, "caption") {
        out = out.child(
            text(cap)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }
    out
}

fn render_visual_card<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");

    let mut head = row().w_full().align(Align::Center).gap(t.spacing.s2).child(
        text(ttl.clone())
            .font_size(t.text.sm.size)
            .weight(t.text.weight.semibold)
            .color(c.text_strong)
            .grow(1.0)
            .min_w(0.0),
    );
    if let Some(b) = prop_opt_str(props, "badge") {
        head = head.child(
            Tag::new(b)
                .tone(Tone::Accent)
                .size(TagSize::Small)
                .build(ctx.cx),
        );
    }

    let mut out = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .pad(t.spacing.s3)
        .gap(t.spacing.s2)
        .child(head);
    if let Some(media) = prop_node(props, "media") {
        let mk = format!("{node_key}:med");
        out = out.child(ctx.render_node(media, &mk, depth + 1));
    }
    if let Some(cap) = prop_opt_str(props, "caption") {
        out = out.child(
            text(cap)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }
    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        out = pressable(t, out, false)
            .press(t, Press::Card)
            .role(Role::Button)
            .label(ttl)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| disp.dispatch_action(s, a, &act));
    }
    out
}

fn render_modal<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    if !prop_bool(props, "open", false) {
        return el().key(node_key);
    }
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let max_w = match prop_str(props, "size").to_ascii_lowercase().as_str() {
        "sm" => 360.0,
        "lg" => 640.0,
        _ => 480.0,
    };

    let mut close_btn = IconButton::new(
        format!("{node_key}:close"),
        ctx.labels.close.clone(),
        Builtin::Close,
    )
    .variant(ButtonVariant::Ghost)
    .size(ButtonSize::XSmall);

    if let (Some(w), Some(open_path)) = (ctx.write.clone(), prop_binding_path(props, "open")) {
        close_btn = close_btn.on_press(move |s, _| {
            if let Some(sess) = w(s) {
                sess.set_state(&open_path, Value::Bool(false));
            }
        });
    }

    let mut body = col().w_full().gap(t.spacing.s2);
    for (i, ch) in prop_nodes(props, "children").iter().enumerate() {
        let ck = format!("{node_key}:c{i}");
        body = body.child(ctx.render_node(ch, &ck, depth + 1));
    }

    let mut card = card_frame(t, CardStyle::Raised, col())
        .key(node_key)
        .role(Role::Dialog)
        .label(ttl.clone())
        .w_full()
        .max_w(max_w)
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    text(ttl)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .grow(1.0),
                )
                .child(close_btn.build(ctx.cx)),
        )
        .child(Divider::horizontal().build(ctx.cx))
        .child(body);

    let footers = prop_nodes(props, "footer");
    if !footers.is_empty() {
        let mut frow = row().w_full().justify(Justify::End).gap(t.spacing.s2);
        for (i, ch) in footers.iter().enumerate() {
            let fk = format!("{node_key}:f{i}");
            frow = frow.child(ctx.render_node(ch, &fk, depth + 1));
        }
        card = card.child(Divider::horizontal().build(ctx.cx)).child(frow);
    }
    card
}

// ---------------------------------------------------------------------------
// 6.2 Content, Typography & Media
// ---------------------------------------------------------------------------

fn build_text_node<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let body = prop_str(props, "content");
    let size = match prop_str(props, "size").to_ascii_lowercase().as_str() {
        "xs" => t.text.xs.size,
        "sm" => t.text.sm.size,
        "lg" => t.text.lg.size,
        "xl" => t.text.xl.size,
        _ => t.text.md.size,
    };
    let tone_raw = prop_str(props, "tone");
    let color = if tone_raw.is_empty() || tone_raw.eq_ignore_ascii_case("neutral") {
        c.text_body
    } else {
        tone_ink(t, parse_tone(&tone_raw))
    };
    let align = match prop_str(props, "align").to_ascii_lowercase().as_str() {
        "center" => TextAlign::Center,
        "end" => TextAlign::End,
        _ => TextAlign::Start,
    };
    text(body)
        .key(node_key)
        .font_size(size)
        .color(color)
        .text_align(align)
        .wrap(true)
}

fn build_bold_node<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let body = prop_str(props, "content");
    let size = match prop_str(props, "size").to_ascii_lowercase().as_str() {
        "xs" => t.text.xs.size,
        "sm" => t.text.sm.size,
        "lg" => t.text.lg.size,
        _ => t.text.md.size,
    };
    text(body)
        .key(node_key)
        .font_size(size)
        .weight(t.text.weight.semibold)
        .color(t.colors.text_strong)
        .wrap(true)
}

fn render_text_content<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let body = prop_str(props, "content");
    let (sz, lh) = match prop_str(props, "size").to_ascii_lowercase().as_str() {
        "sm" => (t.text.sm.size, t.text.sm.line),
        "lg" => (t.text.lg.size, t.text.lg.line),
        _ => (t.text.md.size, t.text.md.line),
    };
    text(body)
        .key(node_key)
        .font_size(sz)
        .line_height(lh)
        .color(t.colors.text_body)
        .wrap(true)
}

fn render_inline_header<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let lvl = prop_f64(props, "level").unwrap_or(2.0) as u32;
    let size = match lvl {
        1 => t.text.xl.size,
        2 => t.text.lg.size,
        3 => t.text.md.size,
        _ => t.text.sm.size,
    };
    let mut out = col().key(node_key).w_full().gap(t.spacing.s1 * 0.5).child(
        text(ttl)
            .role(Role::Heading)
            .font_size(size)
            .weight(t.text.weight.semibold)
            .color(c.text_strong)
            .wrap(true),
    );
    if let Some(sub) = prop_opt_str(props, "subtitle") {
        out = out.child(
            text(sub)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }
    out
}

fn build_label_node<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let body = prop_str(props, "text");
    let req = prop_bool(props, "required", false);
    let mut r = row().align(Align::Center).gap(t.spacing.s1 * 0.75).child(
        text(body)
            .font_size(t.text.xs.size)
            .weight(t.text.weight.medium)
            .color(c.text_strong),
    );
    if req {
        r = r.child(
            text("*")
                .font_size(t.text.xs.size)
                .color(tone_ink(t, Tone::Danger)),
        );
    }
    let mut out = col().key(node_key).gap(t.spacing.s1 * 0.5).child(r);
    if let Some(h) = prop_opt_str(props, "hint") {
        out = out.child(
            text(h)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }
    out
}

fn render_markdown<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let src = prop_str(props, "markdown");
    let disp = ctx.dispatcher();
    let mut md = Markdown::<S>::new()
        .key(format!("{node_key}:md"))
        .on_link(move |s, a, raw| {
            let ev = match safe_open_url(raw) {
                Ok(url) => GenUiActionEvent::OpenUrl { url },
                Err(_) => GenUiActionEvent::BlockedUrl {
                    raw_url: raw.to_string(),
                },
            };
            if let Some(w) = &disp.write
                && let Some(sess) = w(s)
            {
                sess.record_event(ev.clone());
            }
            disp.emit_events(s, a, vec![ev]);
        });
    md.set(&src);
    col().key(node_key).w_full().child(md.view(ctx.cx))
}

fn render_code_block<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let code = prop_str(props, "code");
    let lang = prop_str(props, "language");
    let line_nums = prop_bool(props, "line_numbers", true);
    let mut blk = CodeBlock::new(node_key, lang, code).line_numbers(line_nums);
    if let Some(ttl) = prop_opt_str(props, "title") {
        blk = blk.filename(ttl);
    }
    blk.build(ctx.cx)
}

fn render_callout<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let ttl = prop_str(props, "title");
    let desc = prop_str(props, "description");
    let tone = prop_tone(props, "tone");
    let ink = tone_ink(t, tone);
    let default_ic = match tone {
        Tone::Success => Builtin::CircleCheck,
        Tone::Warning => Builtin::CircleAlert,
        Tone::Danger => Builtin::CircleAlert,
        _ => Builtin::Info,
    };
    let ic = resolve_icon_glyph(&prop_str(props, "icon"), default_ic);

    card_frame(t, CardStyle::Tone(tone), row())
        .key(node_key)
        .w_full()
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .gap(t.spacing.s2)
        .align(Align::Start)
        .child(icon(ic).size(15.0).color(ink).el().shrink(0.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(t.spacing.s1 * 0.5)
                .child(
                    text(ttl)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(ink)
                        .wrap(true),
                )
                .child(text(desc).font_size(t.text.xs.size).color(ink).wrap(true)),
        )
}

fn render_text_callout<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let body = prop_str(props, "content");
    let tone = prop_tone(props, "tone");
    let ink = tone_ink(t, tone);
    card_frame(t, CardStyle::Tone(tone), row())
        .key(node_key)
        .w_full()
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(
            text(body)
                .font_size(t.text.xs.size)
                .color(ink)
                .wrap(true)
                .grow(1.0)
                .min_w(0.0),
        )
}

fn render_metric_indicator<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let lbl = prop_str(props, "label");
    let val = prop_str(props, "value");
    let delta = prop_opt_str(props, "delta");
    let trend = prop_str(props, "trend");
    let tone_raw = prop_str(props, "tone");
    let delta_tone = if !tone_raw.is_empty() {
        parse_tone(&tone_raw)
    } else {
        match trend.to_ascii_lowercase().as_str() {
            "up" => Tone::Success,
            "down" => Tone::Danger,
            _ => Tone::Neutral,
        }
    };
    let trend_icon = match trend.to_ascii_lowercase().as_str() {
        "up" => Some(Builtin::ArrowUp),
        "down" => Some(Builtin::ArrowDown),
        "flat" => Some(Builtin::Minus),
        _ => None,
    };

    let mut tile = card_frame(t, CardStyle::Sunken, row())
        .key(node_key)
        .min_w(t.spacing.s8 * 2.1875)
        .grow(1.0)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(t.spacing.s1 * 0.5)
                .child(text(lbl).font_size(t.text.xs.size).color(c.text_muted))
                .child(
                    text(val)
                        .family(Family::Mono)
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.bold)
                        .color(c.text_strong),
                ),
        );

    if let Some(d) = delta {
        let mut tag = Tag::new(d).tone(delta_tone).size(TagSize::Small);
        if let Some(ic) = trend_icon {
            tag = tag.icon(ic);
        }
        tile = tile.child(tag.build(ctx.cx));
    }
    tile
}

fn render_tag<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let lbl = prop_str(props, "label");
    let tone = prop_tone(props, "tone");
    let mut tag = Tag::new(lbl).key(node_key).tone(tone);
    if let Some(ic) = prop_opt_str(props, "icon").and_then(|n| resolve_builtin(&n)) {
        tag = tag.icon(ic);
    }
    tag.build(ctx.cx)
}

fn render_tag_block<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let wrap_on = prop_bool(props, "wrap", true);
    let mut strip = if wrap_on {
        wrap_row().w_full().gap(t.spacing.s1)
    } else {
        row().w_full().gap(t.spacing.s1)
    }
    .key(node_key);

    if let Some(nodes) = props.get("tags").and_then(PropValue::as_node_list) {
        for (i, n) in nodes.iter().enumerate() {
            let tk = format!("{node_key}:t{i}");
            strip = strip.child(ctx.render_node(n, &tk, depth + 1));
        }
    } else if let Some(Value::Array(arr)) = prop_val(props, "tags") {
        for (i, v) in arr.iter().enumerate() {
            strip = strip.child(
                Tag::new(v.to_display_string())
                    .key(format!("{node_key}:s{i}"))
                    .build(ctx.cx),
            );
        }
    }
    strip
}

struct ParsedOpt {
    val: String,
    lbl: String,
    disabled: bool,
    desc: Option<String>,
    badge: Option<String>,
}

fn parse_options(props: &BTreeMap<String, PropValue>, key: &str) -> Vec<ParsedOpt> {
    let mut out = Vec::new();
    if let Some(nodes) = props.get(key).and_then(PropValue::as_node_list) {
        for n in nodes {
            if let UiNodeKind::Component { props: ip, .. } = &n.kind {
                let val = prop_str(ip, "value");
                let lbl = prop_opt_str(ip, "label")
                    .or_else(|| prop_opt_str(ip, "title"))
                    .unwrap_or_else(|| val.clone());
                out.push(ParsedOpt {
                    val,
                    lbl,
                    disabled: prop_bool(ip, "disabled", false),
                    desc: prop_opt_str(ip, "description"),
                    badge: prop_opt_str(ip, "badge"),
                });
            }
        }
    } else if let Some(Value::Array(arr)) = prop_val(props, key) {
        for v in arr {
            match v {
                Value::String(s) => out.push(ParsedOpt {
                    val: s.clone(),
                    lbl: s.clone(),
                    disabled: false,
                    desc: None,
                    badge: None,
                }),
                Value::Object(map) => {
                    let val = map
                        .get("value")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let lbl = map
                        .get("label")
                        .or_else(|| map.get("title"))
                        .and_then(Value::as_str)
                        .unwrap_or(&val)
                        .to_string();
                    let disabled = map
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let desc = map
                        .get("description")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let badge = map.get("badge").and_then(Value::as_str).map(str::to_string);
                    out.push(ParsedOpt {
                        val,
                        lbl,
                        disabled,
                        desc,
                        badge,
                    });
                }
                other => {
                    let s = other.to_display_string();
                    out.push(ParsedOpt {
                        val: s.clone(),
                        lbl: s,
                        disabled: false,
                        desc: None,
                        badge: None,
                    });
                }
            }
        }
    }
    out
}

fn render_chips<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let opts = parse_options(props, "options");
    let multiple = prop_bool(props, "multiple", false);
    let bind_path = prop_binding_path(props, "selected");
    let on_change = prop_action(props, "on_change").cloned();
    let cur_val = prop_val(props, "selected").cloned().unwrap_or(Value::Null);

    let is_selected = |val: &str| -> bool {
        match &cur_val {
            Value::String(s) => s == val,
            Value::Array(arr) => arr.iter().any(|x| x.as_str() == Some(val)),
            _ => false,
        }
    };

    let mut strip = wrap_row().key(node_key).w_full().gap(t.spacing.s1);
    for (i, opt) in opts.into_iter().enumerate() {
        let active = is_selected(&opt.val);
        let mut btn = Button::new(format!("{node_key}:ch:{i}"), opt.lbl)
            .size(ButtonSize::XSmall)
            .variant(if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            });
        let disp = ctx.dispatcher();
        let bp = bind_path.clone();
        let act = on_change.clone();
        let val = opt.val;
        let snapshot = cur_val.clone();
        btn = btn.on_press(move |s, a| {
            if let (Some(w), Some(path)) = (&disp.write, &bp)
                && let Some(sess) = w(s)
            {
                let next = if multiple {
                    let mut arr = match &snapshot {
                        Value::Array(a) => a.clone(),
                        Value::String(prev) if !prev.is_empty() => {
                            vec![Value::String(prev.clone())]
                        }
                        _ => Vec::new(),
                    };
                    if let Some(pos) = arr.iter().position(|x| x.as_str() == Some(val.as_str())) {
                        arr.remove(pos);
                    } else {
                        arr.push(Value::String(val.clone()));
                    }
                    Value::Array(arr)
                } else {
                    Value::String(val.clone())
                };
                sess.set_state(path, next);
            }
            if let Some(action) = &act {
                disp.dispatch_action(s, a, action);
            }
        });
        strip = strip.child(btn.build(ctx.cx));
    }
    strip
}

fn render_chip_item_standalone<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let lbl = prop_opt_str(props, "label").unwrap_or_else(|| prop_str(props, "value"));
    Tag::new(lbl).key(node_key).build(ctx.cx)
}

fn render_icon<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let name = prop_str(props, "name");
    let px = match prop_str(props, "size").to_ascii_lowercase().as_str() {
        "xs" => 12.0,
        "sm" => 14.0,
        "lg" => 24.0,
        _ => 18.0,
    };
    let tone_raw = prop_str(props, "tone");
    let colr = if tone_raw.is_empty() || tone_raw.eq_ignore_ascii_case("neutral") {
        t.colors.text_body
    } else {
        tone_color(t, parse_tone(&tone_raw))
    };
    icon(resolve_icon_glyph(&name, Builtin::Sparkle))
        .key(node_key)
        .size(px)
        .color(colr)
        .el()
}

fn build_icon_row<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let ic_name = prop_str(props, "icon");
    let body = prop_str(props, "text");
    let tone_raw = prop_str(props, "tone");
    let (ic_px, font_px) = match prop_str(props, "size").to_ascii_lowercase().as_str() {
        "xs" => (12.0, t.text.xs.size),
        "sm" => (14.0, t.text.sm.size),
        _ => (16.0, t.text.md.size),
    };
    let colr = if tone_raw.is_empty() || tone_raw.eq_ignore_ascii_case("neutral") {
        t.colors.text_body
    } else {
        tone_ink(t, parse_tone(&tone_raw))
    };

    row()
        .key(node_key)
        .align(Align::Center)
        .gap(t.spacing.s1)
        .child(
            icon(resolve_icon_glyph(&ic_name, Builtin::Info))
                .size(ic_px)
                .color(colr)
                .el(),
        )
        .child(text(body).font_size(font_px).color(colr).wrap(true))
}

fn render_image_frame<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    alt: &str,
    height: f32,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    card_frame(t, CardStyle::Sunken, col())
        .key(node_key)
        .role(Role::Image)
        .label(alt.to_string())
        .w_full()
        .min_h(height)
        .pad(t.spacing.s3)
        .align(Align::Center)
        .justify(Justify::Center)
        .gap(t.spacing.s1)
        .child(icon(Builtin::Image).size(20.0).color(c.text_muted).el())
        .child(
            text(alt.to_string())
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .text_align(TextAlign::Center)
                .wrap(true),
        )
}

fn render_image<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let alt = prop_str(props, "alt");
    render_image_frame(ctx, &alt, 96.0, node_key)
}

fn render_image_block<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let alt = prop_str(props, "alt");
    let mut out = col()
        .key(node_key)
        .w_full()
        .gap(t.spacing.s1)
        .child(render_image_frame(
            ctx,
            &alt,
            112.0,
            &format!("{node_key}:img"),
        ));
    if let Some(cap) = prop_opt_str(props, "caption") {
        out = out.child(
            text(cap)
                .font_size(t.text.xs.size)
                .color(t.colors.text_muted)
                .wrap(true),
        );
    }
    out
}

fn render_image_gallery<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let mut grid = wrap_row().key(node_key).w_full().gap(t.spacing.s2);
    for (i, img) in prop_nodes(props, "images").iter().enumerate() {
        let ik = format!("{node_key}:g{i}");
        grid = grid.child(
            col()
                .min_w(t.spacing.s8 * 2.1875)
                .grow(1.0)
                .child(ctx.render_node(img, &ik, depth + 1)),
        );
    }
    grid
}

fn build_media_card<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    large: bool,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let sub = if large {
        prop_str(props, "description")
    } else {
        prop_str(props, "subtitle")
    };
    let alt = prop_opt_str(props, "alt").unwrap_or_else(|| ttl.clone());

    let mut card = if large {
        card_frame(t, CardStyle::Panel, col())
            .key(node_key)
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .child(render_image_frame(
                ctx,
                &alt,
                112.0,
                &format!("{node_key}:img"),
            ))
            .child(
                text(ttl.clone())
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text(sub)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(true),
            )
    } else {
        card_frame(t, CardStyle::Panel, row())
            .key(node_key)
            .w_full()
            .pad(t.spacing.s2)
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(col().w(t.spacing.s8).shrink(0.0).child(render_image_frame(
                ctx,
                &alt,
                52.0,
                &format!("{node_key}:img"),
            )))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(t.spacing.s1 * 0.5)
                    .child(
                        text(ttl.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(sub)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .wrap(true),
                    ),
            )
    };

    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        card = pressable(t, card, false)
            .press(t, Press::Card)
            .role(Role::Button)
            .label(ttl)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| disp.dispatch_action(s, a, &act));
    }
    card
}

// ---------------------------------------------------------------------------
// 6.3 Lists, Steps & Tables
// ---------------------------------------------------------------------------

fn render_list_block<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let variant = prop_str(props, "variant").to_ascii_lowercase();
    let divided = variant != "plain";
    let items = prop_nodes(props, "items");

    let mut list_col = col().w_full().gap(if divided { 0.0 } else { t.spacing.s1 });
    for (i, item) in items.iter().enumerate() {
        if divided && i > 0 {
            list_col = list_col.child(Divider::horizontal().build(ctx.cx));
        }
        let ik = format!("{node_key}:i{i}");
        list_col = list_col.child(ctx.render_node(item, &ik, depth + 1));
    }

    let container = if variant == "card" || variant == "divided" {
        card_frame(t, CardStyle::Panel, list_col).pad_xy(t.spacing.s3, t.spacing.s1)
    } else {
        list_col
    };

    let mut out = col().key(node_key).w_full().gap(t.spacing.s2);
    if let Some(ttl) = prop_opt_str(props, "title") {
        out = out.child(
            text(ttl)
                .role(Role::Heading)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        );
    }
    out.child(container)
}

fn render_list_item<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let ttl = prop_str(props, "title");
    let sub = prop_opt_str(props, "subtitle");
    let ic = prop_opt_str(props, "icon");

    let mut r = row()
        .key(node_key)
        .w_full()
        .pad_xy(0.0, t.spacing.s2)
        .align(Align::Center)
        .gap(t.spacing.s2);

    if let Some(name) = ic {
        r = r.child(
            icon(resolve_icon_glyph(&name, Builtin::Circle))
                .size(14.0)
                .color(c.text_muted)
                .el()
                .shrink(0.0),
        );
    }

    let mut text_col = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.25).child(
        text(ttl.clone())
            .font_size(t.text.sm.size)
            .color(c.text_strong)
            .wrap(true),
    );
    if let Some(s) = sub {
        text_col = text_col.child(
            text(s)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }
    r = r.child(text_col);

    if let Some(tr_node) = prop_node(props, "trailing") {
        let tk = format!("{node_key}:tr");
        r = r.child(ctx.render_node(tr_node, &tk, depth + 1));
    } else if let Some(tr_str) = prop_opt_str(props, "trailing") {
        r = r.child(
            text(tr_str)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        );
    }

    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        r = pressable(t, r, false)
            .press(t, Press::Card)
            .role(Role::Button)
            .label(ttl)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| disp.dispatch_action(s, a, &act));
    }
    r
}

fn render_entity_list<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let empty_txt = prop_opt_str(props, "empty_text").unwrap_or_else(|| ctx.labels.empty.clone());

    let mut rows = col().w_full();
    let mut count = 0usize;
    if let Some(nodes) = props.get("items").and_then(PropValue::as_node_list) {
        for (i, n) in nodes.iter().enumerate() {
            if i > 0 {
                rows = rows.child(Divider::horizontal().build(ctx.cx));
            }
            let ek = format!("{node_key}:e{i}");
            rows = rows.child(ctx.render_node(n, &ek, depth + 1));
            count += 1;
        }
    } else if let Some(Value::Array(arr)) = prop_val(props, "items") {
        for (i, item) in arr.iter().enumerate() {
            if i > 0 {
                rows = rows.child(Divider::horizontal().build(ctx.cx));
            }
            let ttl = item.get_field("title").to_display_string();
            let sub = item.get_field("subtitle").as_str().map(str::to_string);
            let badge = item.get_field("badge").as_str().map(str::to_string);
            let meta = item.get_field("meta").as_str().map(str::to_string);
            rows = rows.child(render_entity_row(
                ctx,
                &format!("{node_key}:e{i}"),
                ttl,
                sub,
                badge,
                meta,
            ));
            count += 1;
        }
    }

    if count == 0 {
        rows = rows.child(
            text(empty_txt)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .pad_xy(0.0, t.spacing.s2),
        );
    }

    let mut out = col().key(node_key).w_full().gap(t.spacing.s2);
    if let Some(ttl) = prop_opt_str(props, "title") {
        out = out.child(
            text(ttl)
                .role(Role::Heading)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
    }
    out.child(card_frame(t, CardStyle::Panel, rows).pad_xy(t.spacing.s3, t.spacing.s1))
}

fn render_entity_item<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    render_entity_row(
        ctx,
        node_key,
        prop_str(props, "title"),
        prop_opt_str(props, "subtitle"),
        prop_opt_str(props, "badge"),
        prop_opt_str(props, "meta"),
    )
}

fn render_entity_row<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    node_key: &str,
    ttl: String,
    sub: Option<String>,
    badge: Option<String>,
    meta: Option<String>,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let initial: String = ttl.chars().take(1).collect();
    let avatar = el()
        .size(
            t.spacing.s5 + t.spacing.s1 * 0.5,
            t.spacing.s5 + t.spacing.s1 * 0.5,
        )
        .radius(t.radii.pill)
        .fill(c.sunken)
        .border(1.0, c.line)
        .align(Align::Center)
        .justify(Justify::Center)
        .shrink(0.0)
        .child(
            text(initial)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );

    let mut body = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.25).child(
        text(ttl)
            .font_size(t.text.sm.size)
            .weight(t.text.weight.medium)
            .color(c.text_strong),
    );
    if let Some(s) = sub {
        body = body.child(
            text(s)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }

    let mut r = row()
        .key(node_key)
        .w_full()
        .pad_xy(0.0, t.spacing.s2)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(avatar)
        .child(body);
    if let Some(b) = badge {
        r = r.child(Tag::new(b).size(TagSize::Small).build(ctx.cx));
    }
    if let Some(m) = meta {
        r = r.child(
            text(m)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        );
    }
    r
}

fn render_steps<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let active_num = prop_f64(props, "active").map(|n| n.max(0.0) as usize);
    let horizontal = prop_str(props, "orientation").eq_ignore_ascii_case("horizontal");

    let mut entries: Vec<(String, Option<String>, String)> = Vec::new();
    if let Some(nodes) = props.get("steps").and_then(PropValue::as_node_list) {
        for n in nodes {
            if let UiNodeKind::Component { props: ip, .. } = &n.kind {
                entries.push((
                    prop_str(ip, "title"),
                    prop_opt_str(ip, "description"),
                    prop_str(ip, "status"),
                ));
            }
        }
    } else if let Some(Value::Array(arr)) = prop_val(props, "steps") {
        for v in arr {
            entries.push((
                v.get_field("title").to_display_string(),
                v.get_field("description").as_str().map(str::to_string),
                v.get_field("status").as_str().unwrap_or("").to_string(),
            ));
        }
    }

    let mut container = if horizontal {
        wrap_row().w_full().gap(t.spacing.s3)
    } else {
        col().w_full().gap(t.spacing.s2)
    }
    .key(node_key);

    for (i, (ttl, desc, raw_status)) in entries.into_iter().enumerate() {
        let status = if !raw_status.is_empty() {
            raw_status
        } else if let Some(act) = active_num {
            if i < act {
                "done".to_string()
            } else if i == act {
                "active".to_string()
            } else {
                "pending".to_string()
            }
        } else {
            "pending".to_string()
        };
        container = container.child(render_step_row(
            ctx,
            &format!("{node_key}:st{i}"),
            i + 1,
            ttl,
            desc,
            &status,
        ));
    }
    container
}

fn render_step_entry_standalone<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    render_step_row(
        ctx,
        node_key,
        1,
        prop_str(props, "title"),
        prop_opt_str(props, "description"),
        &prop_str(props, "status"),
    )
}

fn render_step_row<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    node_key: &str,
    index: usize,
    ttl: String,
    desc: Option<String>,
    status: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let (tone, glyph) = match status.to_ascii_lowercase().as_str() {
        "done" => (Tone::Success, Some(Builtin::Check)),
        "active" => (Tone::Accent, None),
        "error" => (Tone::Danger, Some(Builtin::Close)),
        _ => (Tone::Neutral, None),
    };
    let badge_fill = match tone {
        Tone::Neutral => c.sunken,
        _ => tone_color(t, tone).with_alpha(if t.scheme.is_dark() { 0.22 } else { 0.14 }),
    };
    let badge_ink = match tone {
        Tone::Neutral => c.text_muted,
        _ => tone_ink(t, tone),
    };
    let marker = el()
        .size(
            t.spacing.s5 - t.spacing.s1 * 0.5,
            t.spacing.s5 - t.spacing.s1 * 0.5,
        )
        .radius(t.radii.pill)
        .fill(badge_fill)
        .border(1.0, badge_ink.with_alpha(0.45))
        .align(Align::Center)
        .justify(Justify::Center)
        .shrink(0.0)
        .child(if let Some(g) = glyph {
            icon(g).size(12.0).color(badge_ink).el()
        } else {
            text(format!("{index}"))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(badge_ink)
        });

    let mut body = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.25).child(
        text(ttl)
            .font_size(t.text.sm.size)
            .weight(t.text.weight.medium)
            .color(c.text_strong),
    );
    if let Some(d) = desc {
        body = body.child(
            text(d)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }

    row()
        .key(node_key)
        .align(Align::Start)
        .gap(t.spacing.s2)
        .child(marker)
        .child(body)
}

struct TableColumnSpec {
    key: String,
    lbl: String,
    align: TextAlign,
}

fn parse_columns(props: &BTreeMap<String, PropValue>) -> Vec<TableColumnSpec> {
    let parse_align = |s: &str| match s.to_ascii_lowercase().as_str() {
        "center" => TextAlign::Center,
        "end" => TextAlign::End,
        _ => TextAlign::Start,
    };
    let mut out = Vec::new();
    if let Some(nodes) = props.get("columns").and_then(PropValue::as_node_list) {
        for n in nodes {
            if let UiNodeKind::Component { props: ip, .. } = &n.kind {
                let k = prop_str(ip, "key");
                let lbl = prop_opt_str(ip, "label").unwrap_or_else(|| k.clone());
                let al = parse_align(&prop_str(ip, "align"));
                out.push(TableColumnSpec {
                    key: k,
                    lbl,
                    align: al,
                });
            }
        }
    } else if let Some(Value::Array(arr)) = prop_val(props, "columns") {
        for v in arr {
            match v {
                Value::String(s) => out.push(TableColumnSpec {
                    key: s.clone(),
                    lbl: s.clone(),
                    align: TextAlign::Start,
                }),
                Value::Object(m) => {
                    let k = m
                        .get("key")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let lbl = m
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or(&k)
                        .to_string();
                    let al = parse_align(m.get("align").and_then(Value::as_str).unwrap_or(""));
                    out.push(TableColumnSpec {
                        key: k,
                        lbl,
                        align: al,
                    });
                }
                _ => {}
            }
        }
    }
    out
}

fn render_table<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let cols = parse_columns(props);
    let sortable = prop_bool(props, "sortable", false);
    let sort_state = if sortable {
        ctx.session.table_sort_state(node_key)
    } else {
        None
    };

    let mut rows_data: Vec<Vec<Value>> = Vec::new();
    if let Some(Value::Array(raw_rows)) = prop_val(props, "rows") {
        for r in raw_rows {
            match r {
                Value::Object(_) => {
                    let cells = cols
                        .iter()
                        .map(|col_spec| r.get_field(&col_spec.key))
                        .collect();
                    rows_data.push(cells);
                }
                Value::Array(arr) => {
                    let cells = (0..cols.len())
                        .map(|i| arr.get(i).cloned().unwrap_or(Value::Null))
                        .collect();
                    rows_data.push(cells);
                }
                _ => {}
            }
        }
    }

    if let Some((col_idx, asc)) = sort_state
        && col_idx < cols.len()
    {
        rows_data.sort_by(|a, b| {
            let ord = a[col_idx].total_cmp(&b[col_idx]);
            if asc { ord } else { ord.reverse() }
        });
    }

    let mut header = row()
        .w_full()
        .fill(c.sunken)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .gap(t.spacing.s2)
        .align(Align::Center);
    for (ci, col_spec) in cols.iter().enumerate() {
        let marker = match sort_state {
            Some((idx, true)) if idx == ci => " ▴",
            Some((idx, false)) if idx == ci => " ▾",
            _ => "",
        };
        let mut cell = text(format!("{}{marker}", col_spec.lbl))
            .font_size(t.text.xs.size)
            .weight(t.text.weight.semibold)
            .color(c.text_muted)
            .text_align(col_spec.align)
            .grow(1.0)
            .min_w(0.0);
        if sortable && let Some(w) = ctx.write.clone() {
            let tk = node_key.to_string();
            cell = cell
                .key(format!("{node_key}:th:{ci}"))
                .role(Role::Button)
                .cursor(Cursor::Pointer)
                .on_press_with(move |s, _| {
                    if let Some(sess) = w(s) {
                        sess.toggle_table_sort(&tk, ci);
                    }
                });
        }
        header = header.child(cell);
    }

    let mut tbl = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .clip()
        .child(header);

    if rows_data.is_empty() {
        tbl = tbl.child(Divider::horizontal().build(ctx.cx)).child(
            text(ctx.labels.empty.clone())
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .pad_xy(t.spacing.s3, t.spacing.s3),
        );
    } else {
        for cells in rows_data {
            let mut r = row()
                .w_full()
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .gap(t.spacing.s2)
                .align(Align::Center);
            for (ci, val) in cells.into_iter().enumerate() {
                let al = cols.get(ci).map(|cs| cs.align).unwrap_or(TextAlign::Start);
                r = r.child(
                    text(val.to_display_string())
                        .font_size(t.text.xs.size)
                        .color(c.text_body)
                        .text_align(al)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(true),
                );
            }
            tbl = tbl.child(Divider::horizontal().build(ctx.cx)).child(r);
        }
    }

    if let Some(cap) = prop_opt_str(props, "caption") {
        col()
            .w_full()
            .gap(t.spacing.s1)
            .child(text(cap).font_size(t.text.xs.size).color(c.text_muted))
            .child(tbl)
    } else {
        tbl
    }
}

fn render_table_col_standalone<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let lbl = prop_opt_str(props, "label").unwrap_or_else(|| prop_str(props, "key"));
    Tag::new(lbl)
        .key(node_key)
        .size(TagSize::Small)
        .build(ctx.cx)
}

fn render_editable_table<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let cols = parse_columns(props);
    let rows_path = prop_binding_path(props, "rows");
    let on_change = prop_action(props, "on_change").cloned();
    let raw_rows: Vec<Value> = prop_val(props, "rows")
        .and_then(Value::as_array)
        .map(|a| a.to_vec())
        .unwrap_or_default();

    let mut header = row()
        .w_full()
        .fill(c.sunken)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .gap(t.spacing.s2);
    for col_spec in &cols {
        header = header.child(
            text(col_spec.lbl.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted)
                .grow(1.0)
                .min_w(0.0),
        );
    }

    let mut tbl = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .w_full()
        .clip()
        .child(header);

    for (ri, r_val) in raw_rows.iter().enumerate() {
        let mut r = row()
            .w_full()
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .gap(t.spacing.s2)
            .align(Align::Center);
        for (ci, col_spec) in cols.iter().enumerate() {
            let cur = r_val.get_field(&col_spec.key).to_display_string();
            let disp = ctx.dispatcher();
            let rp = rows_path.clone();
            let col_key = col_spec.key.clone();
            let act = on_change.clone();
            let mut cell =
                TextInput::new(format!("{node_key}:r{ri}:c{ci}"), col_spec.lbl.clone(), cur);
            cell = cell.on_change(move |s, a, next| {
                if let (Some(w), Some(base_path)) = (&disp.write, &rp)
                    && let Some(sess) = w(s)
                {
                    let mut segs = base_path.segments.clone();
                    segs.push(ri.to_string());
                    segs.push(col_key.clone());
                    let cell_path = StatePath::with_segments(base_path.root.clone(), segs);
                    sess.set_state(&cell_path, Value::String(next));
                }
                if let Some(action) = &act {
                    disp.dispatch_action(s, a, action);
                }
            });
            r = r.child(col().grow(1.0).min_w(0.0).child(cell.build(ctx.cx)));
        }
        tbl = tbl.child(Divider::horizontal().build(ctx.cx)).child(r);
    }
    tbl
}

// ---------------------------------------------------------------------------
// 6.4 Interactive Forms & Actions
// ---------------------------------------------------------------------------

fn collect_form_fields(
    nodes: &[UiNode],
    depth: usize,
    rules_out: &mut BTreeMap<String, FieldRules>,
    paths_out: &mut BTreeMap<String, Option<StatePath>>,
) {
    if depth > MAX_RENDER_DEPTH {
        return;
    }
    for node in nodes {
        let UiNodeKind::Component { name, props, .. } = &node.kind else {
            continue;
        };
        if let Some(kind) = resolve_kit_component(name) {
            match kind {
                KitComponent::Input
                | KitComponent::TextArea
                | KitComponent::Select
                | KitComponent::DatePicker
                | KitComponent::Slider
                | KitComponent::CheckBoxGroup
                | KitComponent::RadioGroup
                | KitComponent::SwitchGroup
                | KitComponent::OptionCards => {
                    let fname = prop_str(props, "name");
                    if !fname.is_empty() {
                        let bpath = prop_binding_path(props, "value");
                        paths_out.insert(fname.clone(), bpath);
                        if let Some(rval) = prop_val(props, "rules") {
                            let parsed = FieldRules::from_value(rval);
                            if !parsed.rules.is_empty() {
                                rules_out.insert(fname, parsed);
                            }
                        }
                    }
                }
                KitComponent::FormControl => {
                    if let Some(inp) = prop_node(props, "input") {
                        collect_form_fields(
                            std::slice::from_ref(inp),
                            depth + 1,
                            rules_out,
                            paths_out,
                        );
                    }
                }
                _ => {
                    for pv in props.values() {
                        match pv {
                            PropValue::Node(ch) => collect_form_fields(
                                std::slice::from_ref(ch),
                                depth + 1,
                                rules_out,
                                paths_out,
                            ),
                            PropValue::NodeList(list) => {
                                collect_form_fields(list, depth + 1, rules_out, paths_out)
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

fn render_form<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    _node: &UiNode,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let form_name = prop_str(props, "name");
    let fields = prop_nodes(props, "fields");
    let submit_lbl =
        prop_opt_str(props, "submit_label").unwrap_or_else(|| ctx.labels.submit.clone());
    let reset_lbl = prop_opt_str(props, "reset_label");
    let on_submit = prop_action(props, "on_submit").cloned();

    let mut field_rules = BTreeMap::new();
    let mut field_paths = BTreeMap::new();
    collect_form_fields(fields, depth + 1, &mut field_rules, &mut field_paths);

    let mut body = col()
        .key(field_key(&ctx.key_prefix, "form", &form_name, node_key))
        .w_full()
        .gap(t.spacing.s3);

    for (i, f) in fields.iter().enumerate() {
        let fk = format!("{node_key}:f{i}");
        body = body.child(ctx.render_node(f, &fk, depth + 1));
    }

    let disp = ctx.dispatcher();
    let submit_key = field_key(
        &ctx.key_prefix,
        "submit",
        &form_name,
        &format!("{node_key}:sub"),
    );
    let fn_submit = form_name.clone();
    let rules_submit = field_rules;
    let paths_submit = field_paths.clone();
    let submit_btn = Button::new(submit_key, submit_lbl)
        .variant(ButtonVariant::Primary)
        .size(ButtonSize::Small)
        .on_press(move |s, a| {
            let Some(w) = &disp.write else {
                return;
            };
            let events = {
                let Some(sess) = w(s) else {
                    return;
                };
                sess.validate_and_submit_form(
                    &fn_submit,
                    &rules_submit,
                    &paths_submit,
                    on_submit.as_ref(),
                )
            };
            disp.emit_events(s, a, events);
        })
        .build(ctx.cx);

    let mut actions = row().w_full().gap(t.spacing.s2).child(submit_btn);
    if let Some(rlbl) = reset_lbl.or_else(|| {
        if ctx.labels.reset.is_empty() {
            None
        } else {
            Some(ctx.labels.reset.clone())
        }
    }) {
        let disp_r = ctx.dispatcher();
        let reset_key = field_key(
            &ctx.key_prefix,
            "reset",
            &form_name,
            &format!("{node_key}:rst"),
        );
        actions = actions.child(
            Button::new(reset_key, rlbl)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .on_press(move |s, a| {
                    if let Some(w) = &disp_r.write
                        && let Some(sess) = w(s)
                    {
                        sess.reset_form_fields(&field_paths);
                    }
                    disp_r.emit_events(s, a, vec![GenUiActionEvent::StateReset]);
                })
                .build(ctx.cx),
        );
    }

    body.child(actions)
}

fn render_form_control<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let lbl = prop_str(props, "label");
    let req = prop_bool(props, "required", false);

    let mut lbl_row = row().align(Align::Center).gap(t.spacing.s1 * 0.75).child(
        text(lbl)
            .font_size(t.text.xs.size)
            .weight(t.text.weight.medium)
            .color(c.text_strong),
    );
    if req {
        lbl_row = lbl_row.child(
            text("*")
                .font_size(t.text.xs.size)
                .color(tone_ink(t, Tone::Danger)),
        );
    }

    let mut out = col()
        .key(node_key)
        .w_full()
        .gap(t.spacing.s1)
        .child(lbl_row);
    if let Some(inp) = prop_node(props, "input") {
        let ik = format!("{node_key}:in");
        out = out.child(ctx.render_node(inp, &ik, depth + 1));
    }
    if let Some(h) = prop_opt_str(props, "hint") {
        out = out.child(
            text(h)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(true),
        );
    }
    out
}

fn render_input<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    is_date: bool,
) -> El<S> {
    let t = ctx.cx.theme();
    let fname = prop_str(props, "name");
    let ph = prop_str(props, "placeholder");
    let input_type = prop_str(props, "input_type");
    let bpath = prop_binding_path(props, "value");

    let cur_val = if bpath.is_some() {
        prop_str(props, "value")
    } else {
        ctx.session
            .read_field_value(&fname, bpath.as_ref())
            .to_display_string()
    };
    let has_err = !fname.is_empty() && ctx.session.validation_errors().contains_key(&fname);
    let key = field_key(
        &ctx.key_prefix,
        if is_date { "date" } else { "input" },
        &fname,
        node_key,
    );

    let disp = ctx.dispatcher();
    let fn_write = fname.clone();
    let bp_write = bpath;
    let is_num = input_type.eq_ignore_ascii_case("number");

    let mut ti = TextInput::new(key.clone(), fname.clone(), cur_val)
        .placeholder(ph)
        .invalid(has_err)
        .password(input_type.eq_ignore_ascii_case("password"))
        .on_change(move |s, a, next| {
            let val = if is_num {
                next.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map(Value::Number)
                    .unwrap_or_else(|| Value::String(next))
            } else {
                Value::String(next)
            };
            if let Some(w) = &disp.write
                && let Some(sess) = w(s)
                && let Some(ev) = sess.write_field_value(&fn_write, bp_write.as_ref(), val)
            {
                disp.emit_events(s, a, vec![ev]);
            }
        });
    if is_date {
        ti = ti.leading_icon(Builtin::Calendar);
    }

    let mut out = col().w_full().gap(t.spacing.s1).child(ti.build(ctx.cx));
    if let Some(err_el) = render_field_error(ctx, &fname, &key) {
        out = out.child(err_el);
    }
    out
}

fn render_textarea<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let fname = prop_str(props, "name");
    let ph = prop_str(props, "placeholder");
    let rows = prop_f64(props, "rows").unwrap_or(3.0).clamp(2.0, 12.0) as f32;
    let bpath = prop_binding_path(props, "value");
    let cur_val = if bpath.is_some() {
        prop_str(props, "value")
    } else {
        ctx.session
            .read_field_value(&fname, bpath.as_ref())
            .to_display_string()
    };
    let has_err = !fname.is_empty() && ctx.session.validation_errors().contains_key(&fname);
    let key = field_key(&ctx.key_prefix, "textarea", &fname, node_key);

    let disp = ctx.dispatcher();
    let fn_write = fname.clone();
    let ta = Textarea::new(key.clone(), fname.clone(), cur_val)
        .placeholder(ph)
        .min_height(rows * 22.0 + 18.0)
        .invalid(has_err)
        .on_change(move |s, a, next| {
            if let Some(w) = &disp.write
                && let Some(sess) = w(s)
                && let Some(ev) =
                    sess.write_field_value(&fn_write, bpath.as_ref(), Value::String(next))
            {
                disp.emit_events(s, a, vec![ev]);
            }
        });

    let mut out = col().w_full().gap(t.spacing.s1).child(ta.build(ctx.cx));
    if let Some(err_el) = render_field_error(ctx, &fname, &key) {
        out = out.child(err_el);
    }
    out
}

fn render_select<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let fname = prop_str(props, "name");
    let ph = prop_str(props, "placeholder");
    let opts = parse_options(props, "options");
    let bpath = prop_binding_path(props, "value");
    let cur_str = if bpath.is_some() {
        prop_str(props, "value")
    } else {
        ctx.session
            .read_field_value(&fname, bpath.as_ref())
            .to_display_string()
    };
    let selected_idx = opts.iter().position(|o| o.val == cur_str);
    let key = field_key(&ctx.key_prefix, "select", &fname, node_key);
    let is_open = ctx.session.select_is_open(&key);

    let mut sel = Select::new(key.clone(), ph)
        .selected(selected_idx)
        .open(is_open);
    let vals: Vec<String> = opts.iter().map(|o| o.val.clone()).collect();
    for o in opts {
        if o.disabled {
            sel = sel.disabled_option(o.lbl);
        } else {
            sel = sel.option(o.lbl);
        }
    }

    if let Some(w) = ctx.write.clone() {
        let sk = key.clone();
        sel = sel.on_open(move |s, open| {
            if let Some(sess) = w(s) {
                sess.set_select_open(&sk, open);
            }
        });
    }
    if let Some(w) = ctx.write.clone() {
        let sk = key.clone();
        let fn_write = fname.clone();
        let bp = bpath;
        sel = sel.on_choose(move |s, idx| {
            if let Some(sess) = w(s) {
                sess.set_select_open(&sk, false);
                if let Some(chosen) = vals.get(idx) {
                    let _ = sess.write_field_value(
                        &fn_write,
                        bp.as_ref(),
                        Value::String(chosen.clone()),
                    );
                }
            }
        });
    }

    let mut out = col().w_full().gap(t.spacing.s1).child(sel.build(ctx.cx));
    if let Some(err_el) = render_field_error(ctx, &fname, &key) {
        out = out.child(err_el);
    }
    out
}

fn render_select_opt_standalone<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let lbl = prop_opt_str(props, "label").unwrap_or_else(|| prop_str(props, "value"));
    Tag::new(lbl)
        .key(node_key)
        .size(TagSize::Small)
        .build(ctx.cx)
}

fn render_slider<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let fname = prop_str(props, "name");
    let min = prop_f64(props, "min").unwrap_or(0.0);
    let max = prop_f64(props, "max")
        .unwrap_or(100.0)
        .max(min + f64::EPSILON);
    let step = prop_f64(props, "step").unwrap_or(1.0).max(1e-6);
    let lbl = prop_opt_str(props, "label").unwrap_or_else(|| fname.clone());
    let bpath = prop_binding_path(props, "value");
    let cur = if bpath.is_some() {
        prop_f64(props, "value").unwrap_or(min)
    } else {
        ctx.session
            .read_field_value(&fname, bpath.as_ref())
            .as_f64()
            .unwrap_or(min)
    }
    .clamp(min, max);
    let key = field_key(&ctx.key_prefix, "slider", &fname, node_key);
    let disp = ctx.dispatcher();
    let fn_write = fname;

    Slider::new(key, lbl)
        .range(min, max)
        .step(step)
        .value(cur)
        .on_event(move |s, a, ev| {
            let next = match ev {
                SliderEvent::Drag(v) | SliderEvent::Step(v) => Some(v),
                _ => None,
            };
            if let (Some(v), Some(w)) = (next, &disp.write)
                && let Some(sess) = w(s)
                && let Some(act_ev) =
                    sess.write_field_value(&fn_write, bpath.as_ref(), Value::Number(v))
            {
                disp.emit_events(s, a, vec![act_ev]);
            }
        })
        .build(ctx.cx)
}

fn render_checkbox_group<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let fname = prop_str(props, "name");
    let opts = parse_options(props, "options");
    let bpath = prop_binding_path(props, "value");
    let cur_arr: Vec<String> = {
        let raw = if bpath.is_some() {
            prop_val(props, "value").cloned().unwrap_or(Value::Null)
        } else {
            ctx.session.read_field_value(&fname, bpath.as_ref())
        };
        raw.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let key = field_key(&ctx.key_prefix, "checkgroup", &fname, node_key);
    let has_err = !fname.is_empty() && ctx.session.validation_errors().contains_key(&fname);

    let mut out = col().key(key.clone()).w_full().gap(t.spacing.s2);
    for (i, opt) in opts.into_iter().enumerate() {
        let checked = cur_arr.contains(&opt.val);
        let disp = ctx.dispatcher();
        let fn_write = fname.clone();
        let bp = bpath.clone();
        let snapshot = cur_arr.clone();
        let val = opt.val;
        out = out.child(
            Checkbox::new(format!("{key}:{i}"), opt.lbl)
                .state(if checked { Check::On } else { Check::Off })
                .disabled(opt.disabled)
                .invalid(has_err)
                .on_change(move |s, a, state| {
                    let mut next_vec = snapshot.clone();
                    if state.is_on() {
                        if !next_vec.contains(&val) {
                            next_vec.push(val.clone());
                        }
                    } else {
                        next_vec.retain(|x| x != &val);
                    }
                    let next = Value::Array(next_vec.into_iter().map(Value::String).collect());
                    if let Some(w) = &disp.write
                        && let Some(sess) = w(s)
                        && let Some(ev) = sess.write_field_value(&fn_write, bp.as_ref(), next)
                    {
                        disp.emit_events(s, a, vec![ev]);
                    }
                })
                .build(ctx.cx),
        );
    }
    if let Some(err_el) = render_field_error(ctx, &fname, &key) {
        out = out.child(err_el);
    }
    out
}

fn render_radio_group<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let fname = prop_str(props, "name");
    let opts = parse_options(props, "options");
    let bpath = prop_binding_path(props, "value");
    let cur_str = if bpath.is_some() {
        prop_str(props, "value")
    } else {
        ctx.session
            .read_field_value(&fname, bpath.as_ref())
            .to_display_string()
    };
    let key = field_key(&ctx.key_prefix, "radiogroup", &fname, node_key);
    let has_err = !fname.is_empty() && ctx.session.validation_errors().contains_key(&fname);
    let total = opts.len();

    let mut out = col()
        .key(key.clone())
        .role(Role::RadioGroup)
        .w_full()
        .gap(t.spacing.s2);
    for (i, opt) in opts.into_iter().enumerate() {
        let checked = opt.val == cur_str;
        let disp = ctx.dispatcher();
        let fn_write = fname.clone();
        let bp = bpath.clone();
        let val = opt.val;
        out = out.child(
            RadioButton::new(format!("{key}:{i}"), opt.lbl)
                .checked(checked)
                .disabled(opt.disabled)
                .invalid(has_err)
                .position(i, total)
                .on_change(move |s, a, on| {
                    if on
                        && let Some(w) = &disp.write
                        && let Some(sess) = w(s)
                        && let Some(ev) = sess.write_field_value(
                            &fn_write,
                            bp.as_ref(),
                            Value::String(val.clone()),
                        )
                    {
                        disp.emit_events(s, a, vec![ev]);
                    }
                })
                .build(ctx.cx),
        );
    }
    if let Some(err_el) = render_field_error(ctx, &fname, &key) {
        out = out.child(err_el);
    }
    out
}

fn render_switch_group<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let fname = prop_str(props, "name");
    let opts = parse_options(props, "options");
    let bpath = prop_binding_path(props, "value");
    let cur_val = if bpath.is_some() {
        prop_val(props, "value").cloned().unwrap_or(Value::Null)
    } else {
        ctx.session.read_field_value(&fname, bpath.as_ref())
    };
    let key = field_key(&ctx.key_prefix, "switchgroup", &fname, node_key);

    let mut out = col().key(key.clone()).w_full().gap(t.spacing.s2);
    for (i, opt) in opts.into_iter().enumerate() {
        let is_on = match &cur_val {
            Value::Object(map) => map.get(&opt.val).and_then(Value::as_bool).unwrap_or(false),
            Value::Array(arr) => arr.iter().any(|x| x.as_str() == Some(opt.val.as_str())),
            _ => false,
        };
        let disp = ctx.dispatcher();
        let fn_write = fname.clone();
        let bp = bpath.clone();
        let snapshot = cur_val.clone();
        let val = opt.val;
        out = out.child(
            Switch::new(format!("{key}:{i}"), opt.lbl)
                .size(SwitchSize::Small)
                .on(is_on)
                .disabled(opt.disabled)
                .on_change(move |s, a, next_on| {
                    let next = match &snapshot {
                        Value::Array(arr) => {
                            let mut items = arr.clone();
                            if next_on {
                                if !items.iter().any(|x| x.as_str() == Some(val.as_str())) {
                                    items.push(Value::String(val.clone()));
                                }
                            } else {
                                items.retain(|x| x.as_str() != Some(val.as_str()));
                            }
                            Value::Array(items)
                        }
                        Value::Object(map) => {
                            let mut m = map.clone();
                            m.insert(val.clone(), Value::Bool(next_on));
                            Value::Object(m)
                        }
                        _ => {
                            let mut m = BTreeMap::new();
                            m.insert(val.clone(), Value::Bool(next_on));
                            Value::Object(m)
                        }
                    };
                    if let Some(w) = &disp.write
                        && let Some(sess) = w(s)
                        && let Some(ev) = sess.write_field_value(&fn_write, bp.as_ref(), next)
                    {
                        disp.emit_events(s, a, vec![ev]);
                    }
                })
                .build(ctx.cx),
        );
    }
    out
}

fn render_option_cards<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let c = &t.colors;
    let fname = prop_str(props, "name");
    let opts = parse_options(props, "options");
    let multiple = prop_bool(props, "multiple", false);
    let bpath = prop_binding_path(props, "value");
    let cur_val = if bpath.is_some() {
        prop_val(props, "value").cloned().unwrap_or(Value::Null)
    } else {
        ctx.session.read_field_value(&fname, bpath.as_ref())
    };
    let key = field_key(&ctx.key_prefix, "optcards", &fname, node_key);

    let mut grid = wrap_row().key(key.clone()).w_full().gap(t.spacing.s2);
    for (i, opt) in opts.into_iter().enumerate() {
        let active = match &cur_val {
            Value::String(s) => s == &opt.val,
            Value::Array(arr) => arr.iter().any(|x| x.as_str() == Some(opt.val.as_str())),
            _ => false,
        };
        let mut head = row().w_full().align(Align::Center).gap(t.spacing.s2).child(
            text(opt.lbl.clone())
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
                .grow(1.0),
        );
        if let Some(b) = opt.badge {
            head = head.child(
                Tag::new(b)
                    .tone(if active { Tone::Accent } else { Tone::Neutral })
                    .size(TagSize::Small)
                    .build(ctx.cx),
            );
        }
        let mut card = card_frame(t, CardStyle::Panel, col())
            .key(format!("{key}:{i}"))
            .min_w(t.spacing.s8 * 2.5)
            .grow(1.0)
            .pad(t.spacing.s3)
            .gap(t.spacing.s1)
            .border(1.0, if active { c.accent } else { c.line })
            .child(head);
        if let Some(d) = opt.desc {
            card = card.child(
                text(d)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(true),
            );
        }

        let disp = ctx.dispatcher();
        let fn_write = fname.clone();
        let bp = bpath.clone();
        let snapshot = cur_val.clone();
        let val = opt.val;
        card = pressable(t, card, false)
            .press(t, Press::Card)
            .role(Role::Button)
            .label(opt.lbl)
            .selected(active)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| {
                let next = if multiple {
                    let mut arr = match &snapshot {
                        Value::Array(a) => a.clone(),
                        Value::String(p) if !p.is_empty() => vec![Value::String(p.clone())],
                        _ => Vec::new(),
                    };
                    if let Some(pos) = arr.iter().position(|x| x.as_str() == Some(val.as_str())) {
                        arr.remove(pos);
                    } else {
                        arr.push(Value::String(val.clone()));
                    }
                    Value::Array(arr)
                } else {
                    Value::String(val.clone())
                };
                if let Some(w) = &disp.write
                    && let Some(sess) = w(s)
                    && let Some(ev) = sess.write_field_value(&fn_write, bp.as_ref(), next)
                {
                    disp.emit_events(s, a, vec![ev]);
                }
            });
        grid = grid.child(card);
    }
    grid
}

fn render_option_card_standalone<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let t = ctx.cx.theme();
    let ttl = prop_str(props, "title");
    let mut card = card_frame(t, CardStyle::Panel, col())
        .key(node_key)
        .pad(t.spacing.s3)
        .gap(t.spacing.s1)
        .child(
            text(ttl)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        );
    if let Some(d) = prop_opt_str(props, "description") {
        card = card.child(
            text(d)
                .font_size(t.text.xs.size)
                .color(t.colors.text_muted)
                .wrap(true),
        );
    }
    card
}

fn render_button<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let lbl = prop_str(props, "label");
    let variant_raw = prop_str(props, "variant").to_ascii_lowercase();
    let disabled = prop_bool(props, "disabled", false);
    let mut btn = Button::new(node_key, lbl)
        .size(ButtonSize::Small)
        .disabled(disabled);
    btn = match variant_raw.as_str() {
        "secondary" => btn.variant(ButtonVariant::Secondary),
        "ghost" => btn.variant(ButtonVariant::Ghost),
        "danger" => btn.variant(ButtonVariant::Primary).tone(Tone::Danger),
        _ => btn.variant(ButtonVariant::Primary),
    };
    if let Some(ic) = prop_opt_str(props, "icon").and_then(|n| resolve_builtin(&n)) {
        btn = btn.icon(ic);
    }
    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        btn = btn.on_press(move |s, a| disp.dispatch_action(s, a, &act));
    }
    btn.build(ctx.cx)
}

fn render_icon_button<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let ic = resolve_icon_glyph(&prop_str(props, "icon"), Builtin::Sparkle);
    let lbl = prop_str(props, "label");
    let variant = match prop_str(props, "variant").to_ascii_lowercase().as_str() {
        "primary" => ButtonVariant::Primary,
        "secondary" => ButtonVariant::Secondary,
        _ => ButtonVariant::Ghost,
    };
    let mut btn = IconButton::new(node_key, lbl, ic)
        .variant(variant)
        .size(ButtonSize::Small);
    if let Some(act) = prop_action(props, "action").cloned() {
        let disp = ctx.dispatcher();
        btn = btn.on_press(move |s, a| disp.dispatch_action(s, a, &act));
    }
    btn.build(ctx.cx)
}

fn render_buttons<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let justify = match prop_str(props, "align").to_ascii_lowercase().as_str() {
        "end" => Justify::End,
        "stretch" => Justify::SpaceBetween,
        _ => Justify::Start,
    };
    let mut bar = wrap_row()
        .key(node_key)
        .w_full()
        .justify(justify)
        .gap(t.spacing.s2);
    for (i, b) in prop_nodes(props, "buttons").iter().enumerate() {
        let bk = format!("{node_key}:b{i}");
        bar = bar.child(ctx.render_node(b, &bk, depth + 1));
    }
    bar
}

fn render_follow_up_block<S: 'static>(
    ctx: &mut RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
    depth: usize,
) -> El<S> {
    let t = ctx.cx.theme();
    let mut strip = wrap_row().w_full().gap(t.spacing.s1);
    for (i, it) in prop_nodes(props, "items").iter().enumerate() {
        let fk = format!("{node_key}:fu{i}");
        strip = strip.child(ctx.render_node(it, &fk, depth + 1));
    }
    let mut out = col().key(node_key).w_full().gap(t.spacing.s1);
    if let Some(ttl) = prop_opt_str(props, "title") {
        out = out.child(
            text(ttl)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(t.colors.text_muted),
        );
    }
    out.child(strip)
}

fn render_follow_up_item<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let lbl = prop_str(props, "label");
    let prompt = prop_opt_str(props, "prompt").unwrap_or_else(|| lbl.clone());
    let disp = ctx.dispatcher();
    let mut btn = Button::new(node_key, lbl)
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::XSmall)
        .on_press(move |s, a| {
            let act = ActionSpec::ToAssistant {
                message: prompt.clone(),
                context: None,
            };
            disp.dispatch_action(s, a, &act);
        });
    if let Some(ic) = prop_opt_str(props, "icon").and_then(|n| resolve_builtin(&n)) {
        btn = btn.icon(ic);
    }
    btn.build(ctx.cx)
}

// ---------------------------------------------------------------------------
// 6.5 Read-Only Chart Adapters (zero changes to existing chart modules!)
// ---------------------------------------------------------------------------

fn render_bar_chart<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let ttl = prop_str(props, "title");
    let x_key = prop_opt_str(props, "x_key").unwrap_or_else(|| "label".to_string());
    let y_key = prop_opt_str(props, "y_key").unwrap_or_else(|| "value".to_string());

    let mut points = Vec::new();
    if let Some(Value::Array(rows)) = prop_val(props, "data") {
        for r in rows {
            let lbl = match r.get_field(&x_key) {
                Value::Null => {
                    let alt = r.get_field("x");
                    if matches!(alt, Value::Null) {
                        r.get_field("name").to_display_string()
                    } else {
                        alt.to_display_string()
                    }
                }
                v => v.to_display_string(),
            };
            let val = r
                .get_field(&y_key)
                .as_f64()
                .or_else(|| r.get_field("y").as_f64())
                .unwrap_or(0.0);
            points.push(BarPoint::new(lbl, val));
        }
    }

    BarChart::new(node_key, ttl.clone(), points)
        .title(ttl)
        .height(160.0)
        .build(ctx.cx)
}

fn render_line_chart<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let ttl = prop_str(props, "title");
    let mut parsed = Vec::new();
    if let Some(Value::Array(series_arr)) = prop_val(props, "series") {
        for (i, item) in series_arr.iter().enumerate() {
            let name = item
                .get_field("name")
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("{i}"));
            let vals: Vec<f64> = item
                .get_field("values")
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_f64)
                        .filter(|n| n.is_finite())
                        .collect()
                })
                .unwrap_or_default();
            parsed.push(LineSeries::new(name, vals));
        }
    }

    LineChart::new(node_key, ttl.clone(), parsed)
        .title(ttl)
        .height(160.0)
        .build(ctx.cx)
}

fn render_pie_chart<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let ttl = prop_str(props, "title");
    let donut = prop_bool(props, "donut", true);
    let tones = [
        Tone::Accent,
        Tone::Success,
        Tone::Warning,
        Tone::Danger,
        Tone::Neutral,
    ];
    let mut slices = Vec::new();
    if let Some(Value::Array(arr)) = prop_val(props, "slices") {
        for (i, item) in arr.iter().enumerate() {
            let lbl = item.get_field("label").to_display_string();
            let val = item.get_field("value").as_f64().unwrap_or(0.0);
            let tone = item
                .get_field("tone")
                .as_str()
                .map(parse_tone)
                .unwrap_or(tones[i % tones.len()]);
            slices.push(PieSlice::new(lbl, val, tone));
        }
    }

    let ring = if donut { (55.0, 100.0) } else { (0.0, 100.0) };
    PieChart::new(node_key, ttl.clone(), slices)
        .title(ttl)
        .ring(ring.0, ring.1)
        .size(150.0)
        .build(ctx.cx)
}

fn render_radar_chart<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let ttl = prop_str(props, "title");
    let axes: Vec<String> = prop_val(props, "axes")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(Value::to_display_string).collect())
        .unwrap_or_default();
    let tones = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger];
    let mut series = Vec::new();
    if let Some(Value::Array(arr)) = prop_val(props, "series") {
        for (i, item) in arr.iter().enumerate() {
            let name = item
                .get_field("name")
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("{i}"));
            let vals: Vec<f64> = item
                .get_field("values")
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_f64)
                        .filter(|n| n.is_finite())
                        .collect()
                })
                .unwrap_or_default();
            let tone = item
                .get_field("tone")
                .as_str()
                .map(parse_tone)
                .unwrap_or(tones[i % tones.len()]);
            series.push(RadarSeries::new(name, vals, tone));
        }
    }

    RadarChart::new(node_key, ttl.clone(), axes, series)
        .title(ttl)
        .size(180.0)
        .build(ctx.cx)
}

fn render_heatmap<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let ttl = prop_str(props, "title");
    let row_labels: Vec<String> = prop_val(props, "rows")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(Value::to_display_string).collect())
        .unwrap_or_default();
    let col_labels: Vec<String> = prop_val(props, "cols")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(Value::to_display_string).collect())
        .unwrap_or_default();
    let mut rows = Vec::new();
    if let Some(Value::Array(matrix)) = prop_val(props, "values") {
        for (ri, r_val) in matrix.iter().enumerate() {
            let r_lbl = row_labels
                .get(ri)
                .cloned()
                .unwrap_or_else(|| format!("{ri}"));
            let nums: Vec<f64> = r_val
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_f64)
                        .filter(|n| n.is_finite())
                        .collect()
                })
                .unwrap_or_default();
            rows.push(HeatmapRow::new(r_lbl, nums));
        }
    }

    Heatmap::new(node_key, ttl.clone(), col_labels, rows)
        .title(ttl)
        .build(ctx.cx)
}

fn render_sparkline<S: 'static>(
    ctx: &RenderCtx<'_, '_, S>,
    props: &BTreeMap<String, PropValue>,
    node_key: &str,
) -> El<S> {
    let nums: Vec<f64> = prop_val(props, "values")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_f64)
                .filter(|n| n.is_finite())
                .collect()
        })
        .unwrap_or_default();
    let tone = prop_tone(props, "tone");
    Sparkline::new(node_key, ctx.labels.region.clone(), nums)
        .tone(tone)
        .build(ctx.cx)
}
