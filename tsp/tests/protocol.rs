//! Integration tests for TSP v1 protocol types, APC framing, chunk reassembly,
//! document invariants, blob verification, and wire recording.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use weft_tsp::{
    ApcError, ApcEvent, ApcParser, Base64Error, BlobStore, Capability, DocumentError, FrameBatch,
    FrameOp, HelloPayload, MAX_ASSEMBLY_PARAM_BYTES, MAX_BLOB_BYTES, MAX_BLOBS_BYTES,
    MAX_CHUNKS_PER_MSG, MAX_CONCURRENT_CHUNKS, MAX_DEPTH, MAX_HEADER_PARAMS, MAX_JSON_BYTES,
    MAX_NODE_TEXT_BYTES, MAX_NODES, MAX_SHEET_BYTES, MAX_SHEETS, NodeKind, OpenSurface,
    RecordError, Region, ReplayTape, RevealAlign, ScrollStep, StyleSheetStore, Surface,
    SurfaceMode, TSP_APC_LIMIT, TSP_CREDITS, TapeRecorder, TextMode, TspDocument, TspVerb, WireDir,
    WireEvent, WireRecord, base64, encode_chunked, encode_event, encode_hello, encode_reply,
    record_path_from_env, sha256,
};

#[test]
fn all_77_node_kinds_round_trip_uniquely() {
    assert_eq!(NodeKind::ALL.len(), 77);
    let mut seen = BTreeSet::new();
    for &kind in NodeKind::ALL {
        let s = kind.as_str();
        assert!(seen.insert(s), "duplicate NodeKind wire name '{s}'");
        assert_eq!(NodeKind::parse(s), Some(kind));
    }
    assert_eq!(NodeKind::parse("nonexistent_kind"), None);
}

#[test]
fn all_17_capabilities_verbs_modes_regions_round_trip() {
    assert_eq!(Capability::ALL.len(), 17);
    let mut seen_caps = BTreeSet::new();
    for &cap in Capability::ALL {
        let s = cap.as_str();
        assert!(seen_caps.insert(s), "duplicate Capability wire name '{s}'");
        assert_eq!(Capability::parse(s), Some(cap));
    }

    assert_eq!(TspVerb::ALL.len(), 6);
    for &v in TspVerb::ALL {
        assert_eq!(TspVerb::parse(v.as_str()), Some(v));
    }
    assert_eq!(TspVerb::parse("stylesheet"), Some(TspVerb::StyleSheet));

    assert_eq!(SurfaceMode::ALL.len(), 3);
    for &m in SurfaceMode::ALL {
        assert_eq!(SurfaceMode::parse(m.as_str()), Some(m));
    }

    assert_eq!(Region::ALL.len(), 4);
    for &r in Region::ALL {
        assert_eq!(Region::parse(r.as_str()), Some(r));
    }
}

#[test]
fn apc_splits_pty_bytes_and_handles_all_terminators_and_utf8_0x9c() {
    let mut parser = ApcParser::new();
    let mut stream = Vec::new();
    stream.extend_from_slice(b"before \x1b[31mred\x1b[0m ");
    // Standard ESC \ terminator with UTF-8 char '✓' (0xE2 0x9C 0x93) containing 0x9C continuation byte!
    stream.extend_from_slice(b"\x1b_tsp;query;;{\"ok\":\"\xe2\x9c\x93\"}\x1b\\");
    stream.extend_from_slice(b"mid");
    // BEL terminator
    stream.extend_from_slice(b"\x1b_tsp;open;s=main;{\"mode\":\"inline\"}\x07");
    // 8-bit ST (0x9C) terminator
    stream.extend_from_slice(b"\x1b_tsp;close;s=main;\x9c");
    stream.extend_from_slice(b"after");

    // Feed 1 byte at a time to stress streaming state transitions.
    let mut events = Vec::new();
    for chunk in stream.chunks(1) {
        events.extend(parser.feed(chunk));
    }
    events.extend(parser.flush());

    let mut pty = Vec::new();
    let mut msgs = Vec::new();
    for ev in events {
        match ev {
            ApcEvent::TerminalBytes(b) => pty.extend_from_slice(&b),
            ApcEvent::Message(m) => msgs.push(m),
            ApcEvent::Error(e) => panic!("unexpected APC error: {e}"),
        }
    }

    assert_eq!(pty, b"before \x1b[31mred\x1b[0m midafter");
    assert_eq!(msgs.len(), 3);
    assert_eq!(msgs[0].verb, "query");
    assert_eq!(msgs[0].body, "{\"ok\":\"✓\"}".as_bytes());
    assert_eq!(msgs[1].verb, "open");
    assert_eq!(msgs[1].param("s"), Some("main"));
    assert_eq!(msgs[2].verb, "close");
}

#[test]
fn apc_recovers_from_abort_oversized_and_unterminated_frames() {
    let mut parser = ApcParser::new();

    // CAN aborts in-progress APC and resumes ground state cleanly.
    let evs = parser.feed(b"\x1b_tsp;frame;;{\"partial\x18hello");
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::Error(ApcError::Aborted)))
    );
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::TerminalBytes(b) if b == b"hello"))
    );

    // SUB also aborts cleanly.
    let evs = parser.feed(b"\x1b_tsp;frame;;{\"partial\x1aok");
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::Error(ApcError::Aborted)))
    );
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::TerminalBytes(b) if b == b"ok"))
    );

    // Oversized frame triggers FrameTooLarge -> ApcIgnore until ST -> recovers for next frame.
    let mut huge = Vec::new();
    huge.extend_from_slice(b"\x1b_tsp;frame;;");
    huge.resize(huge.len() + TSP_APC_LIMIT + 1024, b'x');
    huge.extend_from_slice(b"\x1b\\after\x1b_tsp;query;;{}\x1b\\");
    let evs = parser.feed(&huge);
    assert!(evs.iter().any(|e| matches!(
        e,
        ApcEvent::Error(ApcError::FrameTooLarge { limit }) if *limit == TSP_APC_LIMIT
    )));
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::TerminalBytes(b) if b == b"after"))
    );
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::Message(m) if m.verb == "query"))
    );

    // Unterminated frame followed by CSI SGR recovers cleanly without wedging.
    let evs = parser.feed(b"\x1b_tsp;frame;;broken\x1b[0mrecovered");
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::Error(ApcError::Unterminated)))
    );
    let mut pty = Vec::new();
    for ev in evs {
        if let ApcEvent::TerminalBytes(b) = ev {
            pty.extend_from_slice(&b);
        }
    }
    assert_eq!(pty, b"\x1b[0mrecovered");
}

#[test]
fn apc_chunk_reassembly_and_abuse_rejection() {
    let mut parser = ApcParser::new();
    let payload = b"{\"ops\":[{\"op\":\"suspend\"},{\"op\":\"resume\"}]}".repeat(20);
    let mut frames = encode_chunked("frame", &[("s", "s1")], "msg1", &payload, 64);
    assert!(frames.len() > 2);

    // Deliver out-of-order (reverse) to verify order-independent reassembly and chunk-0 params.
    frames.reverse();
    let mut got = Vec::new();
    for f in frames {
        for ev in parser.feed(&f) {
            match ev {
                ApcEvent::Message(m) => got.push(m),
                ApcEvent::Error(e) => panic!("unexpected error: {e}"),
                ApcEvent::TerminalBytes(_) => {}
            }
        }
    }
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].verb, "frame");
    assert_eq!(got[0].param("s"), Some("s1"));
    assert_eq!(got[0].param("c"), None);
    assert_eq!(got[0].body, payload);
    assert_eq!(parser.in_flight_chunks(), 0);

    // Reject total=0, total > MAX_CHUNKS_PER_MSG, idx >= total.
    let bad_total0 = encode_reply("frame", &[("c", "x/0/0")], b"a");
    assert!(matches!(
        parser.feed(&bad_total0).first(),
        Some(ApcEvent::Error(ApcError::InvalidChunkHeader(_)))
    ));
    let bad_total_hi = encode_reply(
        "frame",
        &[("c", &format!("x/0/{}", MAX_CHUNKS_PER_MSG + 1))],
        b"a",
    );
    assert!(matches!(
        parser.feed(&bad_total_hi).first(),
        Some(ApcEvent::Error(ApcError::InvalidChunkHeader(_)))
    ));
    let bad_idx = encode_reply("frame", &[("c", "x/2/2")], b"a");
    assert!(matches!(
        parser.feed(&bad_idx).first(),
        Some(ApcEvent::Error(ApcError::InvalidChunkHeader(_)))
    ));

    // Reject duplicate idx and mismatched total.
    assert!(
        parser
            .feed(&encode_reply("frame", &[("c", "dup/0/3")], b"aa"))
            .is_empty()
    );
    assert!(matches!(
        parser.feed(&encode_reply("frame", &[("c", "dup/0/3")], b"bb")).first(),
        Some(ApcEvent::Error(ApcError::DuplicateChunk { id, index: 0 })) if id == "dup"
    ));
    assert!(matches!(
        parser.feed(&encode_reply("frame", &[("c", "dup/1/4")], b"cc")).first(),
        Some(ApcEvent::Error(ApcError::ChunkMismatch { id })) if id == "dup"
    ));
    parser.clear_chunks();

    // Reject > MAX_CONCURRENT_CHUNKS in flight.
    for i in 0..MAX_CONCURRENT_CHUNKS {
        let f = encode_reply("frame", &[("c", &format!("id{i}/0/2"))], b"x");
        assert!(parser.feed(&f).is_empty());
    }
    let overflow = encode_reply("frame", &[("c", "id_extra/0/2")], b"x");
    assert!(matches!(
        parser.feed(&overflow).first(),
        Some(ApcEvent::Error(ApcError::TooManyConcurrentChunks { limit })) if *limit == MAX_CONCURRENT_CHUNKS
    ));
    parser.clear_chunks();

    // Reject non-blob chunked payload exceeding MAX_JSON_BYTES (4 MiB).
    let chunk_body = vec![b'a'; 60_000];
    let chunks_needed = (MAX_JSON_BYTES / chunk_body.len()) + 2;
    assert!(chunks_needed <= MAX_CHUNKS_PER_MSG);
    let mut hit_too_large = false;
    for idx in 0..chunks_needed {
        let f = encode_reply(
            "frame",
            &[("c", &format!("bigjson/{idx}/{chunks_needed}"))],
            &chunk_body,
        );
        for ev in parser.feed(&f) {
            if matches!(ev, ApcEvent::Error(ApcError::PayloadTooLarge { limit, .. }) if limit == MAX_JSON_BYTES)
            {
                hit_too_large = true;
            }
        }
    }
    assert!(hit_too_large, "expected PayloadTooLarge for >4 MiB JSON");
}

#[test]
fn outbound_encoders_round_trip_through_parser() {
    let mut parser = ApcParser::new();
    let hello = HelloPayload::default_v1(120, 40);
    let evs = parser.feed(&encode_hello(&hello));
    let ApcEvent::Message(msg) = &evs[0] else {
        panic!("expected hello message");
    };
    assert_eq!(msg.verb, "hello");
    let decoded_hello =
        HelloPayload::from_json(&serde_json::from_slice::<Value>(&msg.body).unwrap()).unwrap();
    assert_eq!(decoded_hello, hello);

    let event = WireEvent::Click {
        id: "btn-1".to_string(),
    };
    let evs = parser.feed(&encode_event("surf1", &event));
    let ApcEvent::Message(msg) = &evs[0] else {
        panic!("expected event message");
    };
    assert_eq!(msg.verb, "event");
    assert_eq!(msg.param("s"), Some("surf1"));
    let decoded_event =
        WireEvent::from_json(&serde_json::from_slice::<Value>(&msg.body).unwrap()).unwrap();
    assert_eq!(decoded_event, event);
}

#[test]
fn all_12_frame_ops_json_round_trip_and_document_lifecycle() {
    let mut doc = TspDocument::new(100, 30);
    let mut parser = ApcParser::new();

    // 1. Query -> hello reply
    let q = encode_reply("query", &[], b"");
    let ApcEvent::Message(qmsg) = parser.feed(&q).remove(0) else {
        panic!("expected query");
    };
    let replies = doc.apply_message(&qmsg).unwrap();
    assert_eq!(replies.len(), 1);

    // 2. Open surface
    let open = encode_reply(
        "open",
        &[("s", "app")],
        br#"{"mode":"screen","region":"main","title":"Demo","cols":100,"rows":30}"#,
    );
    let ApcEvent::Message(omsg) = parser.feed(&open).remove(0) else {
        panic!("expected open");
    };
    doc.apply_message(&omsg).unwrap();
    assert!(doc.surfaces.contains_key("app"));

    // 3. Exercise all 12 FrameOps via JSON round-trip
    let mut add_props = BTreeMap::new();
    add_props.insert("gap".to_string(), json!(8));
    let mut set_props = BTreeMap::new();
    set_props.insert("tone".to_string(), json!("accent"));
    set_props.insert("gap".to_string(), Value::Null);

    let ops = vec![
        FrameOp::Add {
            id: "root".into(),
            parent: None,
            index: None,
            kind: NodeKind::Col,
            region: Some(Region::Main),
            props: add_props,
            text: None,
        },
        FrameOp::Add {
            id: "child".into(),
            parent: Some("root".into()),
            index: Some(0),
            kind: NodeKind::Text,
            region: None,
            props: BTreeMap::new(),
            text: Some("hello".into()),
        },
        FrameOp::Add {
            id: "other".into(),
            parent: None,
            index: None,
            kind: NodeKind::Box,
            region: None,
            props: BTreeMap::new(),
            text: None,
        },
        FrameOp::Set {
            id: "root".into(),
            props: set_props,
        },
        FrameOp::Text {
            id: "child".into(),
            mode: TextMode::Append,
            text: " 🌍".into(),
        },
        FrameOp::Splice {
            id: "child".into(),
            start: 0,
            delete: 5,
            insert: "hi".into(),
        },
        FrameOp::Move {
            id: "child".into(),
            parent: Some("other".into()),
            index: Some(0),
        },
        FrameOp::Focus {
            id: Some("child".into()),
        },
        FrameOp::Reveal {
            id: "child".into(),
            align: RevealAlign::Center,
        },
        FrameOp::Scroll {
            id: "other".into(),
            step: ScrollStep::Delta(-12),
        },
        FrameOp::Suspend,
        FrameOp::Resume,
        FrameOp::Del { id: "root".into() },
        FrameOp::Settle { seq: 1 },
    ];

    let batch = FrameBatch { seq: 1, ops };
    let json_val = batch.to_json();
    let reparsed = FrameBatch::from_json(&json_val).unwrap();
    assert_eq!(reparsed, batch);

    let frame_wire = encode_reply(
        "frame",
        &[("s", "app")],
        &serde_json::to_vec(&json_val).unwrap(),
    );
    let ApcEvent::Message(fmsg) = parser.feed(&frame_wire).remove(0) else {
        panic!("expected frame");
    };
    let replies = doc.apply_message(&fmsg).unwrap();
    assert_eq!(replies.len(), 1, "settle emits a credit event reply");

    let surf = &doc.surfaces["app"];
    assert!(!surf.nodes.contains_key("root"));
    assert_eq!(surf.nodes["child"].text, "hi 🌍");
    assert_eq!(surf.nodes["child"].parent.as_deref(), Some("other"));
    assert_eq!(surf.focused.as_deref(), Some("child"));
    assert_eq!(
        surf.last_revealed,
        Some(("child".to_string(), RevealAlign::Center))
    );
    assert_eq!(
        surf.last_scroll,
        Some(("other".to_string(), ScrollStep::Delta(-12)))
    );
    assert!(!surf.suspended);
    assert_eq!(surf.settled_seq, 1);
    assert_eq!(surf.credits_in_flight, 0);

    // 4. Credit exhaustion after TSP_CREDITS unsettled frames
    let empty_frame = encode_reply("frame", &[("s", "app")], br#"{"seq":2,"ops":[]}"#);
    let ApcEvent::Message(efmsg) = parser.feed(&empty_frame).remove(0) else {
        panic!("expected empty frame");
    };
    for _ in 0..TSP_CREDITS {
        doc.apply_message(&efmsg).unwrap();
    }
    assert_eq!(
        doc.apply_message(&efmsg),
        Err(DocumentError::CreditsExhausted {
            surface_id: "app".to_string()
        })
    );
    let credit_ev = doc.surfaces.get_mut("app").unwrap().grant_credit(1);
    assert!(matches!(credit_ev, WireEvent::Credit { granted: 1, .. }));
    doc.apply_message(&efmsg).unwrap();

    // 5. Close surface
    let close = encode_reply("close", &[("s", "app")], b"");
    let ApcEvent::Message(cmsg) = parser.feed(&close).remove(0) else {
        panic!("expected close");
    };
    doc.apply_message(&cmsg).unwrap();
    assert!(!doc.surfaces.contains_key("app"));
}

#[test]
fn document_rejects_duplicate_ids_cycles_depth_overflow_and_text_cap() {
    let mut surf = Surface::new(OpenSurface {
        id: "s".into(),
        mode: SurfaceMode::Inline,
        region: Region::Main,
        title: None,
        cols: None,
        rows: None,
    });

    // Duplicate ID rejection
    surf.apply_op(&FrameOp::Add {
        id: "n0".into(),
        parent: None,
        index: None,
        kind: NodeKind::Box,
        region: None,
        props: BTreeMap::new(),
        text: None,
    })
    .unwrap();
    assert_eq!(
        surf.apply_op(&FrameOp::Add {
            id: "n0".into(),
            parent: None,
            index: None,
            kind: NodeKind::Box,
            region: None,
            props: BTreeMap::new(),
            text: None,
        }),
        Err(DocumentError::DuplicateNodeId("n0".into()))
    );

    // Build chain of depth MAX_DEPTH (n0 at depth 1 ... n47 at depth 48)
    for i in 1..MAX_DEPTH {
        surf.apply_op(&FrameOp::Add {
            id: format!("n{i}"),
            parent: Some(format!("n{}", i - 1)),
            index: None,
            kind: NodeKind::Box,
            region: None,
            props: BTreeMap::new(),
            text: None,
        })
        .unwrap();
    }
    // Depth 49 rejected on Add
    assert_eq!(
        surf.apply_op(&FrameOp::Add {
            id: "too_deep".into(),
            parent: Some(format!("n{}", MAX_DEPTH - 1)),
            index: None,
            kind: NodeKind::Box,
            region: None,
            props: BTreeMap::new(),
            text: None,
        }),
        Err(DocumentError::MaxDepthExceeded {
            depth: MAX_DEPTH + 1,
            limit: MAX_DEPTH
        })
    );

    // Cycle detection on Move: self-parent and descendant-parent
    assert_eq!(
        surf.apply_op(&FrameOp::Move {
            id: "n0".into(),
            parent: Some("n0".into()),
            index: None,
        }),
        Err(DocumentError::CycleDetected {
            node_id: "n0".into(),
            target_parent: "n0".into(),
        })
    );
    assert_eq!(
        surf.apply_op(&FrameOp::Move {
            id: "n0".into(),
            parent: Some("n5".into()),
            index: None,
        }),
        Err(DocumentError::CycleDetected {
            node_id: "n0".into(),
            target_parent: "n5".into(),
        })
    );

    // Move subtree-height depth overflow:
    // Create a separate 3-node chain a -> b -> c (height = 2).
    // Moving `a` under n45 (depth 46) produces depth 46 + 1 + 2 = 49 > 48 -> MUST fail!
    for (id, parent) in [("a", None), ("b", Some("a")), ("c", Some("b"))] {
        surf.apply_op(&FrameOp::Add {
            id: id.into(),
            parent: parent.map(str::to_string),
            index: None,
            kind: NodeKind::Box,
            region: None,
            props: BTreeMap::new(),
            text: None,
        })
        .unwrap();
    }
    assert_eq!(
        surf.apply_op(&FrameOp::Move {
            id: "a".into(),
            parent: Some(format!("n{}", MAX_DEPTH - 3)),
            index: None,
        }),
        Err(DocumentError::MaxDepthExceeded {
            depth: MAX_DEPTH + 1,
            limit: MAX_DEPTH
        })
    );
    // Moving `a` under n44 (depth 45) produces depth 45 + 1 + 2 = 48 <= 48 -> MUST succeed!
    surf.apply_op(&FrameOp::Move {
        id: "a".into(),
        parent: Some(format!("n{}", MAX_DEPTH - 4)),
        index: None,
    })
    .unwrap();
    assert_eq!(surf.node_depth("c"), Some(MAX_DEPTH));

    // Per-node text cap enforcement on Text::Append
    let half_plus = "x".repeat(MAX_NODE_TEXT_BYTES / 2 + 10);
    surf.apply_op(&FrameOp::Text {
        id: "c".into(),
        mode: TextMode::Replace,
        text: half_plus.clone(),
    })
    .unwrap();
    assert!(matches!(
        surf.apply_op(&FrameOp::Text {
            id: "c".into(),
            mode: TextMode::Append,
            text: half_plus,
        }),
        Err(DocumentError::TextTooLarge { limit, .. }) if limit == MAX_NODE_TEXT_BYTES
    ));
}

#[test]
fn surface_enforces_max_nodes_limit() {
    let mut surf = Surface::new(OpenSurface {
        id: "many".into(),
        mode: SurfaceMode::Flow,
        region: Region::Main,
        title: None,
        cols: None,
        rows: None,
    });
    for i in 0..MAX_NODES {
        surf.apply_op(&FrameOp::Add {
            id: format!("k{i}"),
            parent: None,
            index: None,
            kind: NodeKind::Text,
            region: None,
            props: BTreeMap::new(),
            text: None,
        })
        .unwrap();
    }
    assert_eq!(
        surf.apply_op(&FrameOp::Add {
            id: "overflow".into(),
            parent: None,
            index: None,
            kind: NodeKind::Text,
            region: None,
            props: BTreeMap::new(),
            text: None,
        }),
        Err(DocumentError::TooManyNodes { limit: MAX_NODES })
    );
}

#[test]
fn blob_store_verifies_sha256_and_enforces_budgets() {
    let mut store = BlobStore::new();
    let payload = b"PNG\x89binary-test-payload";
    let digest_hex = sha256::digest_hex(payload);
    let b64 = base64::encode(payload);

    let inserted = store
        .insert_base64(&format!("sha256:{digest_hex}"), "image/png", b64.as_bytes())
        .unwrap();
    assert_eq!(sha256::to_hex(&inserted), digest_hex);
    assert_eq!(store.get(&digest_hex).unwrap().bytes, payload);
    assert_eq!(store.total_bytes(), payload.len());

    // Mismatched digest rejected
    let wrong_hex = sha256::digest_hex(b"different");
    assert!(matches!(
        store.insert_base64(&wrong_hex, "image/png", b64.as_bytes()),
        Err(DocumentError::BlobDigestMismatch { .. })
    ));

    // > MAX_BLOB_BYTES rejected by base64 pre-allocation check
    let oversized_b64_len = ((MAX_BLOB_BYTES + 3) / 3) * 4;
    let fake_b64 = vec![b'A'; oversized_b64_len];
    assert!(matches!(
        base64::decode(&fake_b64),
        Err(Base64Error::TooLarge { max_bytes, .. }) if max_bytes == MAX_BLOB_BYTES
    ));

    // Total store budget MAX_BLOBS_BYTES (64 MiB) enforced across multiple blobs
    let mut big_store = BlobStore::new();
    for i in 0..4u8 {
        let mut blob = vec![i; MAX_BLOB_BYTES];
        blob[0] = i.wrapping_add(1);
        let hex = sha256::digest_hex(&blob);
        big_store
            .insert_bytes(&hex, "application/octet-stream", blob)
            .unwrap();
    }
    assert_eq!(big_store.total_bytes(), MAX_BLOBS_BYTES);
    let extra = vec![99u8; 16];
    let extra_hex = sha256::digest_hex(&extra);
    assert!(matches!(
        big_store.insert_bytes(&extra_hex, "application/octet-stream", extra),
        Err(DocumentError::BlobBudgetExceeded { limit: 0, .. })
    ));
}

#[test]
fn stylesheet_store_enforces_limits() {
    let mut store = StyleSheetStore::new();
    let too_big = "a".repeat(MAX_SHEET_BYTES + 1);
    assert!(matches!(
        store.upsert("huge", too_big),
        Err(DocumentError::SheetTooLarge { limit, .. }) if limit == MAX_SHEET_BYTES
    ));
    for i in 0..MAX_SHEETS {
        store.upsert(format!("s{i}"), ".a{}".into()).unwrap();
    }
    assert_eq!(
        store.upsert("extra", ".b{}".into()),
        Err(DocumentError::TooManySheets { limit: MAX_SHEETS })
    );
    // Updating an existing sheet still succeeds at cap
    store.upsert("s0", ".updated{}".into()).unwrap();
    assert_eq!(store.get("s0"), Some(".updated{}"));
}

#[test]
fn wire_tape_recorder_and_bounded_replay() {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    struct SharedBuf(Arc<Mutex<Vec<u8>>>);
    impl Write for SharedBuf {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let raw_buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let mut rec = TapeRecorder::from_writer(Box::new(SharedBuf(Arc::clone(&raw_buf))));
    rec.record(10, WireDir::In, b"\x1b_tsp;query;;{}\x1b\\", Some("query"))
        .unwrap();
    rec.record(25, WireDir::Out, b"\x1b_tsp;hello;;{}\x1b\\", Some("hello"))
        .unwrap();
    rec.flush().unwrap();

    let text = String::from_utf8(raw_buf.lock().unwrap().clone()).unwrap();
    let tape = ReplayTape::from_jsonl_str(&text).unwrap();
    assert_eq!(tape.records.len(), 2);
    assert_eq!(tape.records[0].ts_ms, 10);
    assert_eq!(tape.records[0].dir, WireDir::In);
    assert_eq!(
        tape.records[0].payload_bytes().unwrap(),
        b"\x1b_tsp;query;;{}\x1b\\"
    );
    assert_eq!(tape.records[1].dir, WireDir::Out);
    assert_eq!(tape.records[1].verb.as_deref(), Some("hello"));
    assert_eq!(ReplayTape::from_jsonl_str(&tape.to_jsonl()).unwrap(), tape);

    // Round-trip through an actual file via TapeRecorder::create and ReplayTape::load
    let path = std::env::temp_dir().join(format!("weft-tsp-tape-{}.jsonl", std::process::id()));
    {
        let mut file_rec = TapeRecorder::create(&path).unwrap();
        file_rec.record_entry(&tape.records[0]).unwrap();
        file_rec.record_entry(&tape.records[1]).unwrap();
        file_rec.flush().unwrap();
    }
    let loaded = ReplayTape::load(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(loaded, tape);

    // Oversized JSONL line rejected cleanly
    let oversized_line = "x".repeat(MAX_JSON_BYTES + 16);
    assert!(matches!(
        ReplayTape::from_jsonl_str(&oversized_line),
        Err(RecordError::LineTooLarge {
            line: 1,
            limit
        }) if limit == MAX_JSON_BYTES
    ));

    // record_path_from_env() reads via weft_base::dev::var_os without panicking
    let _ = record_path_from_env();
    let _ = WireRecord::from_bytes(0, WireDir::In, b"ok", None);
}

#[test]
fn apc_chunked_header_params_bounded_and_cleans_up_in_flight() {
    let mut parser = ApcParser::new();

    // Case A: exceeding MAX_HEADER_PARAMS across empty-body chunks with unique keys
    let total = MAX_HEADER_PARAMS + 5;
    let mut rejected_count = false;
    for idx in 0..total {
        let c_val = format!("pcount/{idx}/{total}");
        let key = format!("k{idx}");
        let frame = encode_reply("frame", &[("c", c_val.as_str()), (key.as_str(), "v")], b"");
        let evs = parser.feed(&frame);
        if evs
            .iter()
            .any(|e| matches!(e, ApcEvent::Error(ApcError::MalformedHeader(_))))
        {
            rejected_count = true;
            assert_eq!(
                parser.in_flight_chunks(),
                0,
                "violating assembly must be evicted from in_flight"
            );
            break;
        }
    }
    assert!(
        rejected_count,
        "expected MalformedHeader when chunked params exceed MAX_HEADER_PARAMS"
    );

    // Case B: exceeding MAX_ASSEMBLY_PARAM_BYTES across chunks with large values
    let val = "z".repeat(40_000);
    assert!(val.len() * 2 > MAX_ASSEMBLY_PARAM_BYTES);
    let f0 = encode_reply("frame", &[("c", "pbytes/0/3"), ("a", val.as_str())], b"");
    assert!(parser.feed(&f0).is_empty());
    assert_eq!(parser.in_flight_chunks(), 1);
    let f1 = encode_reply("frame", &[("c", "pbytes/1/3"), ("b", val.as_str())], b"");
    let evs = parser.feed(&f1);
    assert!(
        evs.iter()
            .any(|e| matches!(e, ApcEvent::Error(ApcError::MalformedHeader(_)))),
        "expected MalformedHeader when chunked param bytes exceed MAX_ASSEMBLY_PARAM_BYTES"
    );
    assert_eq!(
        parser.in_flight_chunks(),
        0,
        "violating assembly must be evicted from in_flight"
    );
}
