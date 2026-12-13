//! Interactive documentation page for [`GenUiView`], [`GenUiSession`], [`GenUiLabels`], and
//! streaming [`GenUiRenderer`] mode.

use weft::{Cx, El, wrap_row};
use weft_genui::ValidationErrorKind;
use weft_kit::{
    Button, ButtonSize, ButtonVariant, GenUiActionEvent, GenUiLabels, GenUiRenderer, GenUiSession,
    GenUiView,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout, stack};

/// Streaming DSL chunks pushed incrementally into the studio [`GenUiSession`].
const STREAM_CHUNKS: &[&str] = &[
    "$env = \"staging\"\n$email = \"\"\nroot = Stack([hdr_card, form_card, chart_card], \"vertical\", \"md\")\nhdr_card = Card([hdr, kpis, env_bar], \"elevated\", \"md\")\nhdr = CardHeader(\"Release Readiness\", \"Live streamed native Weft surface\", $env)\nkpis = Stack([k1, k2], \"horizontal\", \"sm\", \"stretch\", true)\nk1 = MetricIndicator(\"Throughput\", \"14.8k/s\", \"+12%\", \"up\", \"success\")\nk2 = MetricIndicator(\"p99 Latency\", \"2.4 ms\", \"-18%\", \"down\", \"success\")\nenv_bar = Buttons([btn_prod, btn_ping])\nbtn_prod = Button(\"Promote to prod\", @Set($env, \"production\"), \"secondary\")\nbtn_ping = Button(\"Ask assistant\", @ToAssistant(@Concat(\"Audit \", $env, \" release\")), \"primary\")\n",
    "form_card = Card([f_hdr, deploy_form], \"default\", \"md\")\nf_hdr = CardHeader(\"Approval Form\", \"Two-way reactive bindings with bounded validation\")\ndeploy_form = Form(\"approve\", [fc_email], \"Approve release\", @ToAssistant(@Concat(\"Approved by \", $email)), \"Reset\")\nfc_email = FormControl(\"Reviewer email\", in_email, \"Validated before @ToAssistant dispatches\", true)\nin_email = Input(\"email\", \"ops@example.com\", \"email\", { required: true, email: true }, $email)\n",
    "chart_card = Card([ch_hdr, bar, heat], \"default\", \"md\")\nch_hdr = CardHeader(\"Latency & Load\", \"Read-only chart adapters bound to existing kit charts\")\nbar = BarChart(\"Requests by Region\", [{ label: \"US-W\", value: 84 }, { label: \"EU-C\", value: 62 }, { label: \"AP-S\", value: 49 }], \"label\", \"value\")\nheat = Heatmap(\"Cluster Heat\", [\"API\", \"Edge\"], [\"00h\", \"06h\", \"12h\", \"18h\"], [[12, 28, 64, 42], [8, 19, 51, 37]])\n",
];

/// Complete conversational turn card using [`weft_kit::chat_kit_library`].
const CHAT_DSL: &str = r#"root = Card([hdr, ov, spark, follow], "elevated", "md")
hdr = CardHeader("Deployment Summary", "Rendered inline via chat_kit_library()", "Ready")
ov = OverviewCardBlock("Rollout Metrics", [m1, m2], "Zero regressions detected across canary regions.")
m1 = MetricIndicator("Error Rate", "0.01%", "-0.04%", "up", "success")
m2 = MetricIndicator("Active Nodes", "48", "+6", "up", "info")
spark = Sparkline([18, 24, 21, 29, 34, 31, 40, 44], "success")
follow = FollowUpBlock([fu1, fu2], "Suggested follow-ups")
fu1 = FollowUpItem("Compare canary vs baseline", "Compare canary latency against baseline")
fu2 = FollowUpItem("Export rollout report", "Export rollout report as Markdown")"#;

/// Localized English labels passed by the gallery app to [`GenUiView`] and [`GenUiRenderer`].
pub fn demo_labels() -> GenUiLabels {
    GenUiLabels::new()
        .region("Generative UI surface")
        .submit("Submit")
        .reset("Reset")
        .close("Close")
        .carousel("Previous", "Next")
        .loading("Streaming component")
        .empty("No items")
        .studio_headings(
            "Streaming DSL",
            "Live Native Preview",
            "Action Log",
            "No actions dispatched yet.",
        )
        .on_format_token_savings(|dsl, json, pct| format!("{dsl} tok vs {json} JSON (-{pct}%)"))
        .on_format_unknown_component(|name| format!("Unsupported component: {name}"))
        .on_format_error(|reason| format!("Render note: {reason}"))
        .on_format_validation_error(|kind| match kind {
            ValidationErrorKind::Required => "This field is required.".to_string(),
            ValidationErrorKind::InvalidEmail => "Enter a valid email address.".to_string(),
            ValidationErrorKind::InvalidUrl => "Enter an http:// or https:// URL.".to_string(),
            ValidationErrorKind::NotANumber => "Enter a valid number.".to_string(),
            ValidationErrorKind::BelowMin { min, .. } => format!("Must be at least {min}."),
            ValidationErrorKind::AboveMax { max, .. } => format!("Must be at most {max}."),
            ValidationErrorKind::TooShort { min_len, .. } => {
                format!("Must be at least {min_len} characters.")
            }
            ValidationErrorKind::TooLong { max_len, .. } => {
                format!("Must be at most {max_len} characters.")
            }
            ValidationErrorKind::PatternMismatch { .. } => {
                "Value does not match the required pattern.".to_string()
            }
            ValidationErrorKind::InvalidPattern { .. } => "Invalid validation pattern.".to_string(),
            ValidationErrorKind::InputTooLong { max_chars } => {
                format!("Input exceeds {max_chars} characters.")
            }
        })
        .on_format_action_event(|ev| match ev {
            GenUiActionEvent::ToAssistant { message, .. } => format!("@ToAssistant: {message}"),
            GenUiActionEvent::OpenUrl { url } => format!("@OpenUrl: {url}"),
            GenUiActionEvent::BlockedUrl { raw_url } => format!("Blocked URL: {raw_url}"),
            GenUiActionEvent::ToolCall { tool, .. } => format!("@CallTool: {tool}"),
            GenUiActionEvent::StateChanged { path } => format!("@Set {path}"),
            GenUiActionEvent::StateReset => "@Reset".to_string(),
            GenUiActionEvent::QueryRefreshed { name } => format!("@Refresh {name}"),
            GenUiActionEvent::FormSubmitted { form, .. } => format!("Form submitted: {form}"),
            GenUiActionEvent::FormValidationFailed { form, error_count } => {
                format!("Form {form}: {error_count} error(s)")
            }
        })
}

/// Interactive demo state kept by the `genui-view` gallery page.
pub struct GenUiPageState {
    pub session: GenUiSession,
    pub chunk_idx: usize,
    pub status: String,
    pub chat_session: GenUiSession,
    pub chat_note: String,
}

impl Default for GenUiPageState {
    fn default() -> Self {
        let mut session = GenUiSession::new();
        session.push_str(STREAM_CHUNKS[0]);

        let mut chat_session = GenUiSession::chat();
        chat_session.push_str(CHAT_DSL);
        chat_session.finish();

        Self {
            session,
            chunk_idx: 1,
            status: "Chunk 1/3 streamed".into(),
            chat_session,
            chat_note: "Click a follow-up chip".into(),
        }
    }
}

fn gs(s: &mut App) -> &mut GenUiPageState {
    &mut st(s).genui
}

pub fn genui_view(s: &App, cx: &Cx) -> El<App> {
    let g = &s.modules_blocks.modules_b.genui;
    let labels = demo_labels();
    let has_more = g.chunk_idx < STREAM_CHUNKS.len();

    let controls = wrap_row()
        .w_full()
        .gap(8.0)
        .child(
            Button::new("gv-push", "Stream next chunk")
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Primary)
                .disabled(!has_more)
                .on_press(|s: &mut App, _| {
                    let st = gs(s);
                    if st.chunk_idx < STREAM_CHUNKS.len() {
                        let chunk = STREAM_CHUNKS[st.chunk_idx];
                        st.session.push_str(chunk);
                        st.chunk_idx += 1;
                        if st.chunk_idx == STREAM_CHUNKS.len() {
                            st.session.finish();
                        }
                        st.status =
                            format!("Chunk {}/{} streamed", st.chunk_idx, STREAM_CHUNKS.len());
                    }
                })
                .build(cx),
        )
        .child(
            Button::new("gv-reset", "Reset stream")
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Secondary)
                .on_press(|s: &mut App, _| {
                    let st = gs(s);
                    st.session.reset();
                    st.session.push_str(STREAM_CHUNKS[0]);
                    st.chunk_idx = 1;
                    st.status = "Chunk 1/3 streamed".into();
                })
                .build(cx),
        );

    let studio = GenUiRenderer::new("gv-studio", "", 0)
        .streaming(&g.session, &labels)
        .bind_session(|s: &mut App| &mut gs(s).session)
        .on_to_assistant(|s: &mut App, _, msg, _, _| {
            gs(s).status = format!("ToAssistant: {msg}");
        })
        .on_genui_event(|s: &mut App, _, ev| match ev {
            GenUiActionEvent::FormValidationFailed { error_count, .. } => {
                gs(s).status = format!("Validation failed ({error_count})");
            }
            GenUiActionEvent::StateChanged { path } => {
                let val = gs(s).session.store().get(&path).to_display_string();
                gs(s).status = format!("{path} = {val}");
            }
            GenUiActionEvent::StateReset => {
                gs(s).status = "State reset".into();
            }
            _ => {}
        })
        .build(cx);

    let chat_card = GenUiView::new("gv-chat", &g.chat_session, labels)
        .bind(|s: &mut App| &mut gs(s).chat_session)
        .on_to_assistant(|s: &mut App, _, msg, _, _| {
            gs(s).chat_note = format!("Follow-up: {msg}");
        })
        .build(cx);

    DocPage::of("genui-view")
        .example(
            Example::new(
                "genui-view-streaming",
                "Streaming studio, reactive bindings, validation, and charts",
                stack(
                    cx,
                    [
                        controls,
                        studio,
                        readout(cx, "gv-status", g.status.as_str()),
                    ],
                ),
            )
            .description(
                "Stream compact DSL chunks incrementally into a GenUiSession, mutate reactive \
                 $state bindings, validate form fields with localized GenUiLabels copy, and \
                 dispatch guarded actions.",
            )
            .code(
                r#"let mut session = GenUiSession::new();
session.push_str(dsl_chunk);
GenUiView::new("genui", &session, labels)
    .bind(|s: &mut App| &mut s.session)
    .on_to_assistant(|s, _, msg, _, _| s.last_msg = msg)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "genui-view-chat",
                "Conversational chat library card",
                stack(
                    cx,
                    [chat_card, readout(cx, "gv-chat-note", g.chat_note.as_str())],
                ),
            )
            .description(
                "A chat_kit_library() response card combining OverviewCardBlock, Sparkline, and \
                 interactive FollowUpBlock chips.",
            ),
        )
        .build(s, cx)
}
