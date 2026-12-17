//! Schema: a document's root tells assistive tools its role, name, description and kind.

use crate::common;

use common::node;
use weft::{Cx, El, Runtime, col, text};
use weft_kit::{Schema, SchemaKind};

fn view(_: &(), _: &Cx) -> El<()> {
    let schema = Schema::new(SchemaKind::BlogPosting, "Shipping weft")
        .description("How the kit came together")
        .author("Ada")
        .published("2026-12-01")
        .kind_label("Blog post");
    col()
        .size(400.0, 300.0)
        .child(schema.apply(col().key("post").child(text("Body"))).w_full())
}

#[test]
fn the_root_carries_what_a_tool_can_hold() {
    let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    let n = node(&mut rt, "post");
    assert_eq!(n["role"], "main");
    assert_eq!(n["name"], "Shipping weft");
    assert_eq!(n["description"], "How the kit came together");
    assert_eq!(n["role_description"], "Blog post");
}
