//! A long document with every kind of block and run: what a reply or a README is drawn as.

use weft::{Align, Color, Edges, Margin, Prose, TextSize, Theme, col, row};
use weft_md::{CodeHeader, Markdown, MdStyle, Quote, TableRules};

use crate::Gallery;
use crate::kit::{View, caption, section, tag};

pub const SAMPLE: &str = r#"# Markdown as elements

A paragraph holds **strong**, *emphasis*, ***both***, ~~struck~~ and `inline code` runs, a
[link to the docs](https://example.org/docs), and a hard break right here:\
the next line follows. Long lines wrap with the page, and a paragraph is one text.

## Lists

- A bullet list
- With a nested one
  - Second level
    - Third level
- [x] A task that is done
- [ ] A task still to do

1. Numbered items count
2. From where they start
   1. And nest

   2. Loosely

## Quotes

> A quote has a bar and keeps its blocks.
>
> > Quotes nest, and hold **marks** and lists:
> >
> > - like this one

### Code

```rust
/// Counts the words in a line.
fn words(line: &str) -> usize {
    let mut n = 0; // the count
    for w in line.split_whitespace() {
        if !w.is_empty() { n += 1; }
    }
    n
}
```

```python
def fib(n: int) -> int:
    """The nth Fibonacci number."""
    return n if n < 2 else fib(n - 1) + fib(n - 2)
```

```json
{ "name": "weft", "version": "0.1.0", "private": true, "tags": ["gpu", "ui"] }
```

```diff
--- a/greeting.txt
+++ b/greeting.txt
@@ -1,2 +1,2 @@
-Hello, world
+Hello, weft
 and goodbye
```

```text
A language that is not known stays plain.
```

#### Tables

| Name | Kind | Notes |
|:-----|:----:|------:|
| `alpha` | **text** | Left, centred and right aligned columns |
| `beta` | *image* | 1.5 |
| `gamma` | [link](https://example.org/gamma) | 20 |

| Long cells | What happens |
|------------|--------------|
| A table is as wide as its columns want, up to the room there is | The words of a cell wrap in a narrower table, and a word that does not fit keeps its width |

##### Other blocks

---

![A picture of a cat](https://example.org/cat.png)

<div class="raw">HTML is shown as written, never run.</div>

    Indented text is code too.

###### The smallest heading
"#;

/// A short document with a quote, code, a table and a link: what the styles change.
pub const STYLED: &str = r#"> A quote, set apart from the text.

```rust
let n = words("a b c");
```

| name | kind |
|------|------|
| alpha | text |
| beta | image |

A [link](https://example.org/styled) in a paragraph.
"#;

/// The looks the second copy of `STYLED` is set with.
pub const SOFT: MdStyle = MdStyle {
    quote: Quote::Soft,
    code_border: false,
    code_header: CodeHeader::Hover,
    table_rules: TableRules::HeadLine,
};

/// A short document with headings, a rule, a quote, code and a table: what the prose tokens set.
pub const PROSE: &str = r#"# A heading

Some text under it, then a smaller heading.

## The next one

> A quote, with room of its own and a colour.

---

```rust
let n = words("a b c");
```

| name | kind |
|------|------|
| alpha | text |
| beta | image |
"#;

/// The tokens the second copy of `PROSE` is drawn with: margins round headings and the rule,
/// the first heading tightened and the second opened up, a quote with room above and below and a
/// colour of its own, code with less room above and below than at the sides, and a table in
/// smaller type with room that differs by side.
pub fn spaced_prose() -> Prose {
    let mut p = Theme::light().prose;
    p.heading_margin[0] = Margin::new(0.0, 8.0);
    p.heading_margin[1] = Margin::new(16.0, 0.0);
    p.heading_tracking[0] = -0.4;
    p.heading_tracking[1] = 0.6;
    p.rule_margin = Margin::new(8.0, 8.0);
    p.quote_pad_x = 20.0;
    p.quote_bar_pad_y = 6.0;
    p.quote_text = Some(Color::rgba8(0x3d, 0x8f, 0x7a, 255));
    p.code_pad_x = 20.0;
    p.code_pad_y = 6.0;
    p.cell_text = Some(TextSize {
        size: 12.0,
        line: 16.0,
    });
    p.cell_pad = Edges {
        top: 4.0,
        right: 16.0,
        bottom: 8.0,
        left: 16.0,
    };
    p
}

fn doc(t: &Theme, md: &Markdown<Gallery>, cx: &weft::Cx) -> View {
    let _ = t;
    md.view(cx)
}

pub fn markdown(s: &Gallery, cx: &weft::Cx) -> View {
    let t = cx.theme();
    let pressed = match &s.link {
        Some(url) => format!("Followed {url}"),
        None => "No link followed yet.".to_string(),
    };
    let variant = |name: &str, md: &Markdown<Gallery>| {
        col()
            .w(0.0)
            .grow(1.0)
            .gap(t.spacing.s1)
            .child(md.view(cx))
            .child(tag(t, name))
    };
    col()
        .gap(t.spacing.s4)
        .child(section(
            t,
            "A document",
            col()
                .gap(t.spacing.s3)
                .child(doc(t, &s.markdown, cx))
                .child(caption(t, pressed).key("md-link-log")),
        ))
        .child(section(
            t,
            "Styles",
            col()
                .gap(t.spacing.s3)
                .child(
                    row()
                        .gap(t.spacing.s4)
                        .align(Align::Start)
                        .child(variant("default", &s.styled[0]))
                        .child(variant(
                            "soft quote, no code line, strip on hover, open table",
                            &s.styled[1],
                        )),
                )
                .child(caption(
                    t,
                    "Markdown::style picks between a few looks, all drawn from the theme.",
                )),
        ))
        .child(section(
            t,
            "Prose tokens",
            col()
                .gap(t.spacing.s3)
                .child(
                    row()
                        .gap(t.spacing.s4)
                        .align(Align::Start)
                        .child(variant("the theme's prose", &s.prose[0]))
                        .child(variant(
                            "margins, room in quote, code and cells, a quote colour, cell type",
                            &s.prose[1],
                        )),
                )
                .child(caption(
                    t,
                    "Markdown::prose sets the spacing, quote colour and table type of one message.",
                )),
        ))
}
