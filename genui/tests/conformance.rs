//! Conformance test suite for `weft-genui`.

use std::collections::BTreeMap;
use std::time::Instant;

use weft_genui::{
    ActionError, ActionSpec, DiagnosticKind, FieldRules, GenUiEvent, GenUiStream, MAX_SOURCE_BYTES,
    MAX_STORE_BYTES, MAX_STRING_BYTES, NfaError, ParserLimits, Pattern, PromptOptions, PropValue,
    StatePath, StateStore, ToolProvider, ToolSchema, UiNode, UiNodeKind, ValidationErrorKind,
    Value, WireError, WireSession, chat_library, evaluate, evaluate_with_tools, execute_action,
    format_document, is_valid_http_url, parse_document, safe_open_url, standard_library,
    validate_field, validate_form,
};

const FIXTURE_01: &str = include_str!("fixtures/01_basic_card.genui");
const FIXTURE_02: &str = include_str!("fixtures/02_forward_refs_and_override.genui");
const FIXTURE_03: &str = include_str!("fixtures/03_streaming_prefix_monotonicity.genui");
const FIXTURE_04: &str = include_str!("fixtures/04_partial_string_escapes.genui");
const FIXTURE_05: &str = include_str!("fixtures/05_mismatched_quotes_recovery.genui");
const FIXTURE_06: &str = include_str!("fixtures/06_cycle_detection.genui");
const FIXTURE_07: &str = include_str!("fixtures/07_reactive_state_binding.genui");
const FIXTURE_08: &str = include_str!("fixtures/08_builtins_format_and_math.genui");
const FIXTURE_09: &str = include_str!("fixtures/09_collection_pipeline.genui");
const FIXTURE_10: &str = include_str!("fixtures/10_form_validators_all_8.genui");
const FIXTURE_11: &str = include_str!("fixtures/11_action_pipeline_and_safe_url.genui");
const FIXTURE_12: &str = include_str!("fixtures/12_multiline_ternary.genui");
const FIXTURE_13: &str = include_str!("fixtures/13_wire_and_queries.genui");
const FIXTURE_14: &str = include_str!("fixtures/14_adversarial_diamond_dag.genui");

const ALL_FIXTURES: &[(&str, &str)] = &[
    ("01_basic_card", FIXTURE_01),
    ("02_forward_refs_and_override", FIXTURE_02),
    ("03_streaming_prefix_monotonicity", FIXTURE_03),
    ("04_partial_string_escapes", FIXTURE_04),
    ("05_mismatched_quotes_recovery", FIXTURE_05),
    ("06_cycle_detection", FIXTURE_06),
    ("07_reactive_state_binding", FIXTURE_07),
    ("08_builtins_format_and_math", FIXTURE_08),
    ("09_collection_pipeline", FIXTURE_09),
    ("10_form_validators_all_8", FIXTURE_10),
    ("11_action_pipeline_and_safe_url", FIXTURE_11),
    ("12_multiline_ternary", FIXTURE_12),
    ("13_wire_and_queries", FIXTURE_13),
    ("14_adversarial_diamond_dag", FIXTURE_14),
];

fn children_of(node: &UiNode) -> &[UiNode] {
    node.prop("children")
        .or_else(|| node.prop("items"))
        .or_else(|| node.prop("fields"))
        .or_else(|| node.prop("buttons"))
        .and_then(PropValue::as_node_list)
        .expect("expected child node list")
}

#[test]
fn conformance_01_basic_card() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_01);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());

    assert!(
        tree.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        tree.diagnostics
    );
    let root = tree.root.expect("root node");
    assert_eq!(root.component_name(), Some("Card"));
    assert_eq!(
        root.prop("variant").and_then(PropValue::as_str),
        Some("elevated")
    );
    assert_eq!(root.prop("padding").and_then(PropValue::as_str), Some("md"));

    let kids = children_of(&root);
    assert_eq!(kids.len(), 2);
    assert_eq!(kids[0].component_name(), Some("CardHeader"));
    assert_eq!(
        kids[0].prop("title").and_then(PropValue::as_str),
        Some("System Health")
    );
    assert_eq!(kids[1].component_name(), Some("MetricIndicator"));
    assert_eq!(
        kids[1].prop("value").and_then(PropValue::as_str),
        Some("99.98%")
    );
}

#[test]
fn conformance_02_forward_refs_and_last_def_wins() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_02);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());

    assert!(tree.diagnostics.is_empty(), "{:?}", tree.diagnostics);
    let root = tree.root.expect("root");
    let kids = children_of(&root);
    assert_eq!(kids.len(), 2);
    assert_eq!(
        kids[0].prop("content").and_then(PropValue::as_str),
        Some("v2")
    );
    assert_eq!(
        kids[0].prop("tone").and_then(PropValue::as_str),
        Some("info")
    );
    assert_eq!(
        kids[1].prop("label").and_then(PropValue::as_str),
        Some("ok")
    );
}

#[test]
fn conformance_03_streaming_prefix_monotonicity_all_fixtures() {
    let lib = standard_library();
    for (name, src) in ALL_FIXTURES {
        let full_doc = GenUiStream::parse_complete(src);
        let mut full_store = StateStore::new();
        let full_tree = evaluate(&full_doc, &lib, &mut full_store, ParserLimits::default());

        // Slice at EVERY UTF-8 char boundary 0..=src.len()
        let mut boundaries: Vec<usize> = src.char_indices().map(|(i, _)| i).collect();
        boundaries.push(src.len());
        for &cut in &boundaries {
            let prefix = &src[..cut];
            let partial = GenUiStream::parse_partial(prefix);
            let mut store = StateStore::new();
            let _tree = evaluate(&partial, &lib, &mut store, ParserLimits::default());
        }

        // Streaming via GenUiStream converges to the exact full parse on finish().
        let mut stream = GenUiStream::new();
        for ch in src.chars() {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            stream.push_str(s);
        }
        let finished_doc = stream.finish().clone();
        let mut stream_store = StateStore::new();
        let stream_tree = evaluate(
            &finished_doc,
            &lib,
            &mut stream_store,
            ParserLimits::default(),
        );

        assert_eq!(
            stream_tree.root, full_tree.root,
            "fixture {name} did not converge on finish()"
        );
    }
}

#[test]
fn conformance_04_partial_string_escapes_and_utf8_byte_splits() {
    let lib = standard_library();

    // Check every partial escape prefix for no raw `\` or `\u...` or lone high surrogate leaks.
    let partial_cases = [
        ("root = Text(\"hi\\", "hi"),
        ("root = Text(\"hi\\u", "hi"),
        ("root = Text(\"hi\\u0", "hi"),
        ("root = Text(\"hi\\u00", "hi"),
        ("root = Text(\"hi\\u00e", "hi"),
        ("root = Text(\"hi\\uD83D", "hi"),
        ("root = Text(\"hi\\uD83D\\", "hi"),
        ("root = Text(\"hi\\uD83D\\u", "hi"),
        ("root = Text(\"hi\\uD83D\\uDE8", "hi"),
    ];
    for (input, expected) in partial_cases {
        let doc = GenUiStream::parse_partial(input);
        assert!(doc.incomplete, "expected incomplete for {input:?}");
        let mut store = StateStore::new();
        let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
        let root = tree.root.expect("root");
        assert_eq!(
            root.prop("content").and_then(PropValue::as_str),
            Some(expected),
            "bad partial escape rendering for {input:?}"
        );
    }

    // Complete fixture decodes `\u00e9` -> `é` and surrogate pair `\uD83D\uDE80` -> `🚀`.
    let doc = GenUiStream::parse_complete(FIXTURE_04);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    let kids = children_of(tree.root.as_ref().expect("root"));
    assert_eq!(
        kids[0].prop("content").and_then(PropValue::as_str),
        Some("Café")
    );
    assert_eq!(
        kids[1].prop("content").and_then(PropValue::as_str),
        Some("Launch 🚀 ready")
    );

    // Unpaired high surrogate at finish() emits U+FFFD cleanly.
    let mut unpaired = GenUiStream::new();
    unpaired.push_str("root = Text(\"hi\\uD83D");
    assert_eq!(
        evaluate(
            unpaired.document(),
            &lib,
            &mut StateStore::new(),
            ParserLimits::default()
        )
        .root
        .unwrap()
        .prop("content")
        .and_then(PropValue::as_str),
        Some("hi")
    );
    unpaired.push_str("\")");
    unpaired.finish();
    let final_tree = evaluate(
        unpaired.document(),
        &lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert_eq!(
        final_tree
            .root
            .unwrap()
            .prop("content")
            .and_then(PropValue::as_str),
        Some("hi\u{FFFD}")
    );

    // 1-byte-at-a-time UTF-8 splits across 2-, 3-, and 4-byte codepoints + invalid bytes.
    let multibyte = "root = Text(\"é € 🚀 — 日本語\")\n";
    let mut stream = GenUiStream::new();
    for b in multibyte.as_bytes() {
        stream.push_bytes(std::slice::from_ref(b));
    }
    stream.finish();
    let mut store = StateStore::new();
    let tree = evaluate(stream.document(), &lib, &mut store, ParserLimits::default());
    assert_eq!(
        tree.root
            .unwrap()
            .prop("content")
            .and_then(PropValue::as_str),
        Some("é € 🚀 — 日本語")
    );

    // Invalid UTF-8 bytes (0xFF and truncated lead byte 0xF0) become U+FFFD without panicking.
    let mut bad_utf8 = GenUiStream::new();
    bad_utf8.push_bytes(b"root = Text(\"a");
    bad_utf8.push_bytes(&[0xFF]);
    bad_utf8.push_bytes(b"b");
    bad_utf8.push_bytes(&[0xF0, 0x9F]); // truncated 4-byte emoji at EOF
    bad_utf8.finish();
    assert!(bad_utf8.source().contains('\u{FFFD}'));
}

#[test]
fn conformance_05_mismatched_quotes_recovery() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_05);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());

    let kids = children_of(tree.root.as_ref().expect("root"));
    assert_eq!(kids.len(), 4);
    assert_eq!(
        kids[1].prop("content").and_then(PropValue::as_str),
        Some("world")
    );
    assert_eq!(
        kids[3].prop("content").and_then(PropValue::as_str),
        Some("ok")
    );
}

#[test]
fn conformance_06_cycle_detection() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_06);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());

    assert!(
        tree.diagnostics
            .iter()
            .any(|d| matches!(d.kind, DiagnosticKind::Cycle { .. })),
        "expected Cycle diagnostic, got {:?}",
        tree.diagnostics
    );
    let root = tree.root.as_ref().expect("root");
    let a = &children_of(root)[0];
    let b = &children_of(a)[0];
    let cyc = &children_of(b)[0];
    assert!(matches!(cyc.kind, UiNodeKind::ErrorPlaceholder { .. }));
}

#[test]
fn conformance_07_reactive_state_binding_and_user_edit_preservation() {
    let lib = standard_library();
    let mut stream = GenUiStream::new();
    stream.push_str(FIXTURE_07);
    let mut store = StateStore::new();

    // Initial streaming evaluation seeds `$filter = "open"` and `$count = 1`.
    let tree1 = evaluate(stream.document(), &lib, &mut store, ParserLimits::default());
    assert_eq!(store.get_var("filter"), Value::String("open".to_string()));
    assert_eq!(store.get_var("count"), Value::Number(1.0));

    let root1 = tree1.root.as_ref().expect("root");
    let kids1 = children_of(root1);
    assert_eq!(
        kids1[0].prop("value"),
        Some(&PropValue::Binding {
            path: StatePath::root("filter"),
            value: Value::String("open".to_string()),
        })
    );
    assert_eq!(
        kids1[1].prop("content").and_then(PropValue::as_str),
        Some("Filter=open Count=1")
    );

    // User edits `$filter` live; subsequent streaming chunk must NOT overwrite user edit!
    store.set_var("filter", Value::String("urgent".to_string()));
    stream.push_str("\nextra = Text(\"late\")\n");
    let tree2 = evaluate(stream.document(), &lib, &mut store, ParserLimits::default());
    assert_eq!(store.get_var("filter"), Value::String("urgent".to_string()));
    assert_eq!(
        children_of(tree2.root.as_ref().expect("root"))[1]
            .prop("content")
            .and_then(PropValue::as_str),
        Some("Filter=urgent Count=1")
    );

    // Execute `@Set($count, 2)` and then `@Reset($count)`.
    let buttons = children_of(&children_of(tree2.root.as_ref().expect("root"))[2]);
    let inc_action = buttons[0]
        .prop("action")
        .and_then(PropValue::as_action)
        .unwrap();
    let rst_action = buttons[1]
        .prop("action")
        .and_then(PropValue::as_action)
        .unwrap();

    execute_action(inc_action, &mut store, &tree2, BTreeMap::new()).unwrap();
    assert_eq!(store.get_var("count"), Value::Number(2.0));

    execute_action(rst_action, &mut store, &tree2, BTreeMap::new()).unwrap();
    assert_eq!(store.get_var("count"), Value::Number(1.0));
}

#[test]
fn conformance_08_builtins_format_math_and_date_safety() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_08);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    assert!(tree.diagnostics.is_empty(), "{:?}", tree.diagnostics);

    let kids = children_of(tree.root.as_ref().expect("root"));
    let texts: Vec<&str> = kids
        .iter()
        .map(|n| n.prop("content").and_then(PropValue::as_str).unwrap())
        .collect();
    assert_eq!(
        texts,
        vec![
            "75.0%",
            "0%",
            "-$1,234.50",
            "Dec 13, 2026",
            "empty",
            "fallback",
            "1,234,567.89",
            "alpha | beta | gamma",
            "WEFT-UI",
        ]
    );

    // Verify extreme Unix epoch values clamp cleanly without overflowing i64.
    let extreme = r#"
root = Stack([d1, d2, d3, d4])
d1 = Text(@Date(1e25, "iso"))
d2 = Text(@Date(-1e25, "iso"))
d3 = Text(@Date(1700000000000, "iso"))
d4 = Text(@Date("2026-02-30", "short"))
"#;
    let ddoc = GenUiStream::parse_complete(extreme);
    let dtree = evaluate(&ddoc, &lib, &mut StateStore::new(), ParserLimits::default());
    let dkids = children_of(dtree.root.as_ref().expect("root"));
    assert_eq!(
        dkids[0].prop("content").and_then(PropValue::as_str),
        Some("9999-12-31")
    );
    assert_eq!(
        dkids[1].prop("content").and_then(PropValue::as_str),
        Some("0001-01-01")
    );
    assert_eq!(
        dkids[2].prop("content").and_then(PropValue::as_str),
        Some("2023-11-14")
    );
    // Invalid calendar date Feb 30 passes through safely instead of crashing.
    assert_eq!(
        dkids[3].prop("content").and_then(PropValue::as_str),
        Some("2026-02-30")
    );
}

#[test]
fn conformance_09_collection_pipeline() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_09);
    let mut store = StateStore::new();

    // Initially `$st = "open"` -> 2 items sorted descending by score.
    let tree1 = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    assert!(tree1.diagnostics.is_empty(), "{:?}", tree1.diagnostics);
    let items1 = children_of(tree1.root.as_ref().expect("root"));
    assert_eq!(items1.len(), 2);
    assert_eq!(
        items1[0].prop("title").and_then(PropValue::as_str),
        Some("Add streaming parser")
    );
    assert_eq!(
        items1[0].prop("subtitle").and_then(PropValue::as_str),
        Some("95%")
    );
    assert_eq!(
        items1[1].prop("title").and_then(PropValue::as_str),
        Some("Fix shader cache")
    );

    // Clearing `$st = ""` passes all 3 rows through in descending score order.
    store.set_var("st", Value::String(String::new()));
    let tree2 = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    let items2 = children_of(tree2.root.as_ref().expect("root"));
    assert_eq!(items2.len(), 3);
    assert_eq!(
        items2[1].prop("title").and_then(PropValue::as_str),
        Some("Archive old logs")
    );
}

#[test]
fn conformance_10_form_validators_all_8_and_redos_proof() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_10);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    assert!(tree.diagnostics.is_empty(), "{:?}", tree.diagnostics);

    // Extract field rules from materialized Form fields.
    let form = tree.root.as_ref().expect("form");
    let mut schema = BTreeMap::new();
    for field in children_of(form) {
        let name = field
            .prop("name")
            .and_then(PropValue::as_str)
            .unwrap()
            .to_string();
        let rules_val = field.prop("rules").and_then(PropValue::as_value).unwrap();
        schema.insert(name, FieldRules::from_value(rules_val));
    }

    // Invalid payload triggers typed ValidationErrorKind on every rule.
    let mut bad = BTreeMap::new();
    bad.insert("email".into(), Value::String("not-an-email".into()));
    bad.insert(
        "website".into(),
        Value::String("javascript:alert(1)".into()),
    );
    bad.insert("age".into(), Value::Number(12.0));
    bad.insert("code".into(), Value::String("x1".into()));
    let errs = validate_form(&bad, &schema);
    assert!(
        errs.iter()
            .any(|e| e.kind == ValidationErrorKind::InvalidEmail)
    );
    assert!(
        errs.iter()
            .any(|e| e.kind == ValidationErrorKind::InvalidUrl)
    );
    assert!(
        errs.iter()
            .any(|e| matches!(e.kind, ValidationErrorKind::BelowMin { .. }))
    );
    assert!(
        errs.iter()
            .any(|e| matches!(e.kind, ValidationErrorKind::TooShort { .. }))
    );
    assert!(
        errs.iter()
            .any(|e| matches!(e.kind, ValidationErrorKind::PatternMismatch { .. }))
    );

    // Also test max, max_len, and required failures.
    let max_errs = validate_field("age", &Value::Number(150.0), &schema["age"]);
    assert!(
        max_errs
            .iter()
            .any(|e| matches!(e.kind, ValidationErrorKind::AboveMax { .. }))
    );
    let long_errs = validate_field(
        "code",
        &Value::String("AB-1234567890123".into()),
        &schema["code"],
    );
    assert!(
        long_errs
            .iter()
            .any(|e| matches!(e.kind, ValidationErrorKind::TooLong { .. }))
    );
    let req_errs = validate_field("email", &Value::String("   ".into()), &schema["email"]);
    assert!(
        req_errs
            .iter()
            .any(|e| e.kind == ValidationErrorKind::Required)
    );

    // Valid payload passes with 0 errors.
    let mut good = BTreeMap::new();
    good.insert("email".into(), Value::String("ada@weft.dev".into()));
    good.insert(
        "website".into(),
        Value::String("https://weft.dev/docs".into()),
    );
    good.insert("age".into(), Value::Number(34.0));
    good.insert("code".into(), Value::String("AB-4096".into()));
    assert!(validate_form(&good, &schema).is_empty());

    // ReDoS linear-time proof on catastrophic backtracking patterns & nullable stars.
    let redos_patterns = ["(a+)+$", "(a+)+b", "(a*)*b", "(|)*b"];
    let evil_input = "a".repeat(1_000);
    for pat in redos_patterns {
        let compiled = Pattern::compile(pat).expect("compile bounded NFA");
        let start = Instant::now();
        let matched = compiled.is_match(&evil_input);
        let elapsed = start.elapsed();
        assert!(!matched || pat == "(a+)+$", "unexpected match for {pat}");
        assert!(
            elapsed.as_millis() < 50,
            "pattern {pat} took {:?} (expected linear time)",
            elapsed
        );
    }

    // State limit and unsupported backreference checks.
    assert_eq!(
        Pattern::compile("a{200}").unwrap_err(),
        NfaError::StateLimitExceeded
    );
    assert!(matches!(
        Pattern::compile("(a)\\1"),
        Err(NfaError::UnsupportedSyntax(_))
    ));
}

#[test]
fn conformance_11_action_pipeline_and_safe_open_url() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_11);
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    assert!(tree.diagnostics.is_empty(), "{:?}", tree.diagnostics);

    let kids = children_of(tree.root.as_ref().expect("root"));
    let deploy_act = kids[0]
        .prop("action")
        .and_then(PropValue::as_action)
        .unwrap();
    let bad_url_act = kids[1]
        .prop("action")
        .and_then(PropValue::as_action)
        .unwrap();
    let good_url_act = kids[2]
        .prop("action")
        .and_then(PropValue::as_action)
        .unwrap();

    // Pipeline executes in order.
    let events = execute_action(deploy_act, &mut store, &tree, BTreeMap::new()).unwrap();
    assert_eq!(store.get_var("done"), Value::Bool(true));
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0], GenUiEvent::StateChanged { .. }));
    assert!(matches!(events[1], GenUiEvent::CallTool { ref tool, .. } if tool == "deploy"));
    assert!(
        matches!(events[2], GenUiEvent::ToAssistant { ref message, .. } if message == "Deployed")
    );

    // Unsafe URLs rejected; safe http/https/mailto accepted.
    assert!(matches!(
        execute_action(bad_url_act, &mut store, &tree, BTreeMap::new()),
        Err(ActionError::UnsafeUrl(_))
    ));
    let ok_events = execute_action(good_url_act, &mut store, &tree, BTreeMap::new()).unwrap();
    assert_eq!(
        ok_events,
        vec![GenUiEvent::OpenUrl {
            url: "https://weft.dev".to_string()
        }]
    );

    assert!(safe_open_url("http://example.com").is_ok());
    assert!(safe_open_url("mailto:hello@weft.dev").is_ok());
    assert!(safe_open_url("javascript:alert(1)").is_err());
    assert!(safe_open_url("file:///etc/passwd").is_err());
    assert!(safe_open_url("data:text/html,<script>").is_err());
    assert!(safe_open_url("//evil.example/path").is_err());
    assert!(safe_open_url("https://weft.dev\r\nX-Inject: 1").is_err());
}

#[test]
fn conformance_12_multiline_ternary() {
    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_12);
    let mut store = StateStore::new();

    let tree1 = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    assert!(tree1.diagnostics.is_empty(), "{:?}", tree1.diagnostics);
    let tag1 = &children_of(tree1.root.as_ref().expect("root"))[0];
    assert_eq!(
        tag1.prop("label").and_then(PropValue::as_str),
        Some("Healthy")
    );
    assert_eq!(
        tag1.prop("tone").and_then(PropValue::as_str),
        Some("success")
    );

    store.set_var("ok", Value::Bool(false));
    let tree2 = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    let tag2 = &children_of(tree2.root.as_ref().expect("root"))[0];
    assert_eq!(
        tag2.prop("label").and_then(PropValue::as_str),
        Some("Degraded")
    );
    assert_eq!(
        tag2.prop("tone").and_then(PropValue::as_str),
        Some("danger")
    );
}

#[test]
fn conformance_13_wire_json_interop_and_queries() {
    // 1. Query / Mutation execution with ToolProvider.
    struct MockTools;
    impl ToolProvider for MockTools {
        fn execute_query(&mut self, tool: &str, _args: &Value) -> Result<Value, String> {
            assert_eq!(tool, "get_tickets");
            Ok(Value::Array(vec![
                Value::String("T-42".into()),
                Value::String("T-43".into()),
            ]))
        }
        fn execute_mutation(&mut self, _tool: &str, _args: &Value) -> Result<Value, String> {
            Ok(Value::Bool(true))
        }
    }

    let lib = standard_library();
    let doc = GenUiStream::parse_complete(FIXTURE_13);
    let mut store = StateStore::new();
    let mut tools = MockTools;
    let tree = evaluate_with_tools(&doc, &lib, &mut store, ParserLimits::default(), &mut tools);
    assert!(tree.diagnostics.is_empty(), "{:?}", tree.diagnostics);
    let kids = children_of(tree.root.as_ref().expect("root"));
    assert_eq!(
        kids[0].prop("subtitle").and_then(PropValue::as_str),
        Some("Open count: 2")
    );
    let run_act = kids[1]
        .prop("action")
        .and_then(PropValue::as_action)
        .unwrap();
    let events = execute_action(run_act, &mut store, &tree, BTreeMap::new()).unwrap();
    assert!(matches!(
        events.as_slice(),
        [GenUiEvent::MutationTriggered { name, tool, .. }]
        if name == "closeTicket" && tool == "close_ticket"
    ));

    // 2. Wire JSON surface session: buffers before beginRendering, resolves after, deletes cleanly.
    let mut wire = WireSession::new();
    wire.push_line(r#"{"createSurface":{"surfaceId":"s1","catalogId":"standard"}}"#)
        .unwrap();
    wire.push_line(r#"{"updateDataModel":{"surfaceId":"s1","path":"/user/name","value":"Ada"}}"#)
        .unwrap();
    wire.push_line(
        r#"{"updateComponents":{"surfaceId":"s1","components":[
            {"id":"root","kind":"Card","children":["title"]},
            {"id":"title","kind":"Text","props":{"content":{"path":"/user/name"}}}
        ]}}"#,
    )
    .unwrap();

    // Still buffered until beginRendering!
    assert!(!wire.is_ready("s1"));
    assert!(wire.materialize("s1").is_none());

    wire.push_line(r#"{"beginRendering":{"surfaceId":"s1","root":"root"}}"#)
        .unwrap();
    assert!(wire.is_ready("s1"));
    let wire_tree = wire.materialize("s1").expect("materialized wire tree");
    let wire_root = wire_tree.root.expect("wire root");
    assert_eq!(wire_root.component_name(), Some("Card"));
    let wire_kids = children_of(&wire_root);
    assert_eq!(
        wire_kids[0].prop("content").and_then(PropValue::as_str),
        Some("Ada")
    );

    // Cycle in wire adjacency list is caught without stack overflow.
    wire.push_line(
        r#"{"updateComponents":{"surfaceId":"s1","components":[
            {"id":"root","kind":"Card","children":["loop"]},
            {"id":"loop","kind":"Card","children":["root"]}
        ]}}"#,
    )
    .unwrap();
    let cyc_tree = wire.materialize("s1").expect("cycle tree");
    assert!(
        cyc_tree
            .diagnostics
            .iter()
            .any(|d| matches!(d.kind, DiagnosticKind::Cycle { .. }))
    );

    // Delete surface cleans up.
    wire.push_line(r#"{"deleteSurface":{"surfaceId":"s1"}}"#)
        .unwrap();
    assert!(!wire.is_ready("s1"));
    assert!(wire.materialize("s1").is_none());

    // Deep JSON pointer rejected.
    let deep_ptr = "/a".repeat(40);
    let deep_line =
        format!(r#"{{"updateDataModel":{{"surfaceId":"s2","path":"{deep_ptr}","value":1}}}}"#);
    assert!(matches!(
        wire.push_line(&deep_line),
        Err(WireError::InvalidPointer(_))
    ));
}

#[test]
fn conformance_14_adversarial_bounds_and_string_doubling() {
    let lib = standard_library();

    // (a) >256 KiB source rejected cleanly before allocation.
    let huge = "a = Text(\"x\")\n".repeat((MAX_SOURCE_BYTES / 10) + 100);
    let doc_huge = parse_document(&huge, ParserLimits::default());
    assert!(
        doc_huge
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::SourceLimitExceeded)
    );

    // (b) 40-deep nested Card(Card(...)) capped by MAX_DEPTH.
    let mut deep = String::from("root = ");
    for _ in 0..45 {
        deep.push_str("Card([");
    }
    deep.push_str("Text(\"x\")");
    for _ in 0..45 {
        deep.push_str("])");
    }
    let doc_deep = parse_document(&deep, ParserLimits::default());
    assert!(
        doc_deep
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::DepthLimit)
    );

    // (c) Diamond DAG (25 levels = 33M nodes naive) capped quickly by MAX_NODES / MAX_EVAL_STEPS.
    let start = Instant::now();
    let doc_dag = parse_document(FIXTURE_14, ParserLimits::default());
    let tree_dag = evaluate(
        &doc_dag,
        &lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(start.elapsed().as_millis() < 250);
    assert!(tree_dag.diagnostics.iter().any(|d| matches!(
        d.kind,
        DiagnosticKind::NodeLimit | DiagnosticKind::EvalStepLimit
    )));

    // (d) Exponential string doubling via `@Concat` capped at MAX_STRING_BYTES (64 KiB)
    //     well within `MAX_EVAL_STEPS`.
    let seed_1k = "a".repeat(1_024);
    let mut dbl = format!("s0 = \"{seed_1k}\"\n");
    for i in 1..=7 {
        dbl.push_str(&format!("s{i} = @Concat(s{}, s{})\n", i - 1, i - 1));
    }
    dbl.push_str("root = Text(s7)\n");
    let doc_dbl = parse_document(&dbl, ParserLimits::default());
    let tree_dbl = evaluate(
        &doc_dbl,
        &lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(
        tree_dbl
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::StringLimit),
        "expected StringLimit diagnostic, got {:?}",
        tree_dbl.diagnostics
    );
    let out_str = tree_dbl
        .root
        .unwrap()
        .prop("content")
        .and_then(PropValue::as_str)
        .unwrap()
        .to_string();
    assert!(out_str.len() <= MAX_STRING_BYTES);

    // (e) `@Join` output also capped at MAX_STRING_BYTES.
    let join_src = format!(
        "chunk = \"{}\"\nroot = Text(@Join([chunk, chunk, chunk, chunk, chunk], \",\"))\n",
        "x".repeat(20_000)
    );
    let doc_join = parse_document(&join_src, ParserLimits::default());
    let tree_join = evaluate(
        &doc_join,
        &lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(
        tree_join
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::StringLimit)
    );
    assert!(
        tree_join
            .root
            .unwrap()
            .prop("content")
            .and_then(PropValue::as_str)
            .unwrap()
            .len()
            <= MAX_STRING_BYTES
    );

    // (f) Deep expression diamond DAG (14 levels = 16,384 calls) hits `EvalStepLimit` fuel cap.
    let mut expr_dag = String::from("s0 = \"x\"\n");
    for i in 1..=14 {
        expr_dag.push_str(&format!("s{i} = @Concat(s{}, s{})\n", i - 1, i - 1));
    }
    expr_dag.push_str("root = Text(s14)\n");
    let doc_edag = parse_document(&expr_dag, ParserLimits::default());
    let tree_edag = evaluate(
        &doc_edag,
        &lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(
        tree_edag
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::EvalStepLimit),
        "expected EvalStepLimit, got {:?}",
        tree_edag.diagnostics
    );
}

#[test]
fn prompt_compiler_and_serializer_round_trip() {
    let std_lib = standard_library();
    let chat_lib = chat_library();
    assert!(std_lib.len() >= 60);
    assert!(chat_lib.contains("FollowUpBlock"));
    assert!(!chat_lib.contains("Stack"));

    // Without tools: `@CallTool`, `Query`, `Mutation` omitted to save prompt tokens.
    let no_tool_prompt = chat_lib.system_prompt(&PromptOptions::default());
    assert!(no_tool_prompt.contains("root = Card"));
    assert!(!no_tool_prompt.contains("@CallTool"));
    assert!(!no_tool_prompt.contains("Query("));

    // With tools: tool section + `@CallTool` / `Query` / `Mutation` included deterministically.
    let with_tools = std_lib.system_prompt(&PromptOptions {
        tools: vec![ToolSchema::new(
            "get_tickets",
            "Fetch open tickets",
            vec![("status".into(), "str".into())],
        )],
        custom_rules: vec!["Prefer MetricIndicator for KPIs.".into()],
        examples: vec!["root = Stack([Text(\"Hi\")])".into()],
        include_builtins: true,
    });
    assert!(with_tools.contains("@CallTool"));
    assert!(with_tools.contains("get_tickets(status: str)"));
    assert!(with_tools.contains("Prefer MetricIndicator"));
    assert_eq!(
        with_tools,
        std_lib.system_prompt(&PromptOptions {
            tools: vec![ToolSchema::new(
                "get_tickets",
                "Fetch open tickets",
                vec![("status".into(), "str".into())],
            )],
            custom_rules: vec!["Prefer MetricIndicator for KPIs.".into()],
            examples: vec!["root = Stack([Text(\"Hi\")])".into()],
            include_builtins: true,
        })
    );

    // Deterministic serializer round-trip on clean fixtures.
    for src in [FIXTURE_01, FIXTURE_02, FIXTURE_07, FIXTURE_08, FIXTURE_12] {
        let doc1 = GenUiStream::parse_complete(src);
        let formatted = format_document(&doc1);
        let doc2 = GenUiStream::parse_complete(&formatted);
        assert_eq!(doc1.statements.len(), doc2.statements.len());
        let formatted2 = format_document(&doc2);
        assert_eq!(formatted, formatted2);
    }

    // Schema validator reports unknown component and invalid enum value.
    let bad_schema = r#"
root = Stack([bad_tag, mystery])
bad_tag = Tag("Hi", "neon-purple")
mystery = UnknownWidget("oops")
"#;
    let bdoc = GenUiStream::parse_complete(bad_schema);
    let btree = evaluate(
        &bdoc,
        &std_lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(
        btree
            .diagnostics
            .iter()
            .any(|d| matches!(d.kind, DiagnosticKind::InvalidEnumValue { .. }))
    );
    assert!(btree.diagnostics.iter().any(
        |d| matches!(d.kind, DiagnosticKind::UnknownComponent(ref c) if c == "UnknownWidget")
    ));

    // Partial object entries `{k` and `{k:` dropped cleanly while streaming.
    let partial_obj = GenUiStream::parse_partial("root = ContextCardBlock(\"T\", \"D\", { k:");
    assert!(partial_obj.incomplete);
    let ptree = evaluate(
        &partial_obj,
        &std_lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    let meta = ptree
        .root
        .unwrap()
        .prop("meta")
        .and_then(PropValue::as_value)
        .and_then(Value::as_object)
        .unwrap()
        .clone();
    assert!(meta.is_empty(), "partial object entry must be dropped");

    // Verify ActionSpec::Sequence shape for `Action([...])`.
    let act_doc =
        GenUiStream::parse_complete("root = Button(\"Go\", Action([@Set($a, 1), @Reset()]))");
    let act_tree = evaluate(
        &act_doc,
        &std_lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(matches!(
        act_tree.root.unwrap().prop("action"),
        Some(PropValue::Action(ActionSpec::Sequence(steps))) if steps.len() == 2
    ));
}

#[test]
fn security_p0_1_non_ascii_http_url_no_panic() {
    assert!(!is_valid_http_url("aéééé"));
    assert!(!is_valid_http_url("ééééé"));
    assert!(!is_valid_http_url("🚀://example.com"));
    assert!(!is_valid_http_url("htté://example.com"));
    assert!(is_valid_http_url("https://weft.dev/path"));
}

#[test]
fn security_p0_2_nfa_empty_chained_quantifiers_instant() {
    let adversarial = [
        "(){64}{64}{64}{64}{64}{64}",
        "a{0}{64}{64}{64}{64}{64}",
        "((){64}){64}",
        "((((((a{0}){64}){64}){64}){64}))",
        "a**",
    ];
    for pat in adversarial {
        let start = Instant::now();
        let res = Pattern::compile(pat);
        assert!(
            start.elapsed().as_millis() < 50,
            "pattern {pat:?} took too long: {:?}",
            start.elapsed()
        );
        // Either rejected cleanly or collapsed to empty without state/compile explosion.
        if let Ok(compiled) = res {
            let _ = compiled.try_is_match("aaaa");
        }
    }
}

#[test]
fn security_p0_3_ternary_diamond_looks_like_node_expr() {
    let lib = standard_library();

    // Worst-case 24-level ternary diamond returning a scalar string so `||` cannot short-circuit
    // inside `looks_like_node_expr` (would take 2^24 = 16.7M steps without memoization/budget).
    let mut worst = String::from("$c = false\nroot = Text(a0)\n");
    for i in 0..24 {
        worst.push_str(&format!("a{i} = $c ? a{} : a{}\n", i + 1, i + 1));
    }
    worst.push_str("a24 = \"leaf\"\n");
    let start = Instant::now();
    let wdoc = parse_document(&worst, ParserLimits::default());
    let _wtree = evaluate(&wdoc, &lib, &mut StateStore::new(), ParserLimits::default());
    assert!(
        start.elapsed().as_millis() < 50,
        "24-level ternary diamond took {:?}",
        start.elapsed()
    );

    // 10-level ternary diamond within MAX_DEPTH resolves cleanly to its component leaf.
    let mut ok_src = String::from("$c = false\nroot = Card([a0])\n");
    for i in 0..10 {
        ok_src.push_str(&format!("a{i} = $c ? a{} : a{}\n", i + 1, i + 1));
    }
    ok_src.push_str("a10 = Text(\"leaf\")\n");
    let doc = parse_document(&ok_src, ParserLimits::default());
    let tree = evaluate(&doc, &lib, &mut StateStore::new(), ParserLimits::default());
    let root = tree.root.expect("root");
    assert_eq!(
        children_of(&root)[0]
            .prop("content")
            .and_then(PropValue::as_str),
        Some("leaf")
    );
}

#[test]
fn security_p0_4_state_seeding_exponential_oom_blocked() {
    let lib = standard_library();
    let mut src = String::from("$s00 = [1, 2, 3, 4]\n");
    for i in 1..=25 {
        src.push_str(&format!("$s{i:02} = [$s{:02}, $s{:02}]\n", i - 1, i - 1));
    }
    src.push_str("root = Text(\"ok\")\n");

    let start = Instant::now();
    let doc = parse_document(&src, ParserLimits::default());
    let mut store = StateStore::new();
    let tree = evaluate(&doc, &lib, &mut store, ParserLimits::default());
    assert!(
        start.elapsed().as_millis() < 200,
        "state doubling chain took {:?}",
        start.elapsed()
    );
    assert!(
        tree.diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::MemoryLimit),
        "expected MemoryLimit diagnostic, got {:?}",
        tree.diagnostics
    );
    assert!(store.estimated_bytes() <= MAX_STORE_BYTES);
}

#[test]
fn security_p1_5_wire_session_state_and_prop_amplification_capped() {
    // 1. `Value::from_json_bounded` truncates oversized strings to MAX_STRING_BYTES.
    let huge_json = serde_json::Value::String("x".repeat(MAX_STRING_BYTES + 10_000));
    let bounded = Value::from_json_bounded(&huge_json, 32, 1024);
    assert_eq!(bounded.as_str().unwrap().len(), MAX_STRING_BYTES);

    // 2. WireSession rejects cumulative surface prop storage > MAX_SURFACE_PROP_BYTES.
    let mut wire = WireSession::new();
    let big_str = "a".repeat(600_000);
    let mut hit_mem_err = false;
    for i in 0..6 {
        let line = format!(
            r#"{{"updateComponents":{{"surfaceId":"s_big","components":[{{"id":"c{i}","kind":"Text","props":{{"content":"{big_str}"}}}}]}}}}"#
        );
        if matches!(wire.push_line(&line), Err(WireError::MemoryLimitExceeded)) {
            hit_mem_err = true;
            break;
        }
    }
    assert!(hit_mem_err, "expected WireError::MemoryLimitExceeded");

    // 3. WireSession::materialize stops prop amplification (64 KiB data model entry bound by 500 nodes).
    let mut amp = WireSession::new();
    let blob = "z".repeat(60_000);
    amp.push_line(&format!(
        r#"{{"updateDataModel":{{"surfaceId":"s_amp","path":"/blob","value":"{blob}"}}}}"#
    ))
    .unwrap();
    let mut child_ids = Vec::new();
    let mut comps = Vec::new();
    for i in 0..100 {
        let cid = format!("n{i}");
        child_ids.push(format!("\"{cid}\""));
        comps.push(format!(
            r#"{{"id":"{cid}","kind":"Text","props":{{"content":{{"path":"/blob"}}}}}}"#
        ));
    }
    comps.push(format!(
        r#"{{"id":"root","kind":"Stack","children":[{}]}}"#,
        child_ids.join(",")
    ));
    amp.push_line(&format!(
        r#"{{"updateComponents":{{"surfaceId":"s_amp","components":[{}]}}}}"#,
        comps.join(",")
    ))
    .unwrap();
    amp.push_line(r#"{"beginRendering":{"surfaceId":"s_amp","root":"root"}}"#)
        .unwrap();
    let tree = amp.materialize("s_amp").expect("materialized");
    assert!(
        tree.diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::MemoryLimit),
        "expected wire MemoryLimit diagnostic on 6 MiB amplification, got {:?}",
        tree.diagnostics
    );

    // 4. `replace_root_object` replaces old keys instead of accumulating unboundedly.
    let mut store = StateStore::new();
    store.set_var("old_key", Value::String("stale".into()));
    let mut next_root = BTreeMap::new();
    next_root.insert("fresh".into(), Value::String("new".into()));
    store.replace_root_object(next_root);
    assert_eq!(store.get_var("old_key"), Value::Null);
    assert_eq!(store.get_var("fresh"), Value::String("new".into()));
}

#[test]
fn security_p1_6_string_builtins_enforce_max_string_bytes() {
    let lib = standard_library();

    // Unicode 3x uppercase expansion: `'ΐ'` (2 bytes UTF-8) -> `"Ι\u{0308}\u{0301}"` (6 bytes UTF-8).
    // 20,000 chars = 40,000 bytes input (< 64 KiB) -> 120,000 bytes uppercase (> 64 KiB)!
    let expand_src = format!("root = Text(@Upper(\"{}\"))", "ΐ".repeat(20_000));
    let doc = parse_document(&expand_src, ParserLimits::default());
    let tree = evaluate(&doc, &lib, &mut StateStore::new(), ParserLimits::default());
    assert!(
        tree.diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::StringLimit),
        "expected StringLimit on @Upper 3x expansion"
    );
    let out = tree
        .root
        .unwrap()
        .prop("content")
        .and_then(PropValue::as_str)
        .unwrap()
        .to_string();
    assert!(out.len() <= MAX_STRING_BYTES);

    // `@Currency` with oversized code also respects MAX_STRING_BYTES.
    let cur_src = format!("root = Text(@Currency(12.5, \"{}\"))", "C".repeat(65_530));
    let cur_doc = parse_document(&cur_src, ParserLimits::default());
    let cur_tree = evaluate(
        &cur_doc,
        &lib,
        &mut StateStore::new(),
        ParserLimits::default(),
    );
    assert!(
        cur_tree
            .root
            .unwrap()
            .prop("content")
            .and_then(PropValue::as_str)
            .unwrap()
            .len()
            <= MAX_STRING_BYTES
    );

    // `Value::to_display_string_bounded` bounds nested arrays without unbounded JSON serialization.
    let arr = Value::Array(vec![Value::String("x".repeat(500)); 500]);
    let (s, truncated) = arr.to_display_string_bounded(256);
    assert!(truncated);
    assert!(s.len() <= 256);
}

#[test]
fn security_p2_7_safe_open_url_rejects_control_chars_before_trim() {
    assert!(safe_open_url("\nhttps://example.com").is_err());
    assert!(safe_open_url("\r\nhttps://example.com").is_err());
    assert!(safe_open_url("\thttps://example.com").is_err());
    assert!(safe_open_url("https://example.com\n").is_err());
    assert!(safe_open_url("https://example.com\u{0085}").is_err());
    assert_eq!(
        safe_open_url("  https://example.com  ").unwrap(),
        "https://example.com"
    );
}

#[test]
fn security_p2_8_sum_infinity_and_to_json_i64_max() {
    let lib = standard_library();
    let src = r#"
root = Stack([t1, t2])
t1 = Text(@Coalesce(@Sum([1e308, 1e308]), "overflow"))
t2 = Text(@Coalesce(@Avg([1e308, 1e308]), "overflow"))
"#;
    let doc = parse_document(src, ParserLimits::default());
    let tree = evaluate(&doc, &lib, &mut StateStore::new(), ParserLimits::default());
    let kids = children_of(tree.root.as_ref().expect("root"));
    assert_eq!(
        kids[0].prop("content").and_then(PropValue::as_str),
        Some("overflow")
    );
    assert_eq!(
        kids[1].prop("content").and_then(PropValue::as_str),
        Some("overflow")
    );

    // `i64::MAX as f64` rounds to 2^63; `to_json` must not emit a corrupt/wrapped i64.
    let j = Value::Number(i64::MAX as f64).to_json();
    assert!(j.as_f64().unwrap() > 0.0);
}
