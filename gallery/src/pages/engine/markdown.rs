//! A long document with every kind of block and run: what a reply or a README is drawn as.

use weft::{Align, Color, Edges, Margin, Prose, TextSize, Theme, col, row};
use weft_md::{CodeHeader, Markdown, MdStyle, Quote, TableRules};

use super::parts::{View, caption, section, tag};
use crate::App;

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

A note appears here[^note].

[^note]: A short footnote with its own text.

> [!NOTE]
> A callout can hold **formatted** text.

> [!WARNING]
> Check the result before continuing.

"#;

/// Code in languages that came after the first eighteen: one short sample each.
pub const LANGUAGES: [&str; 2] = [
    r#"```kotlin
data class User(val name: String, val age: Int?)
fun greet(u: User) = println("Hello, ${u.name}") // say hi
```

```php
<?php
function total(array $xs): int { return array_sum($xs); }
```

```ruby
class Greeter
  def hello(name) = puts "Hello, #{name}"
end
```

```elixir
defmodule Math do
  def sum(a, b), do: a + b
end
```

```haskell
fact :: Integer -> Integer
fact n = product [1..n] -- a product
```
"#,
    r#"```powershell
Get-ChildItem -Path . | Where-Object { $_.Length -gt 1KB } | Sort-Object Length -Descending
```

```sql
SELECT name, count(*) FROM users WHERE age > 21 GROUP BY name;
```

```dockerfile
FROM rust:1.92 AS build
RUN cargo build --release
```

```nix
{ pkgs ? import <nixpkgs> {} }: pkgs.mkShell { buildInputs = [ pkgs.rustc ]; }
```

```tsx
const Hello = ({ name }: { name: string }) => <h1 className="big">Hi {name}</h1>;
```
"#,
];

/// Formulas: in a line, and of their own.
pub const MATHS: &str = r#"A formula in a line flows with the words: $e^{i\pi} + 1 = 0$, or $\frac{1}{2}$ and $x_i^2$, with $\alpha \to \infty$ and a $\sqrt{x+1}$ that no line has room to draw as a root.

$$x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}$$

$$\int_0^1 \frac{x^2}{\sqrt{1-x}}\,dx = \sum_{k=1}^{n} \frac{k^2}{k+1}$$

$$A = \begin{pmatrix} a & b \\ c & d \end{pmatrix} \qquad f(x) = \begin{cases} x^2 & x > 0 \\ -x & x \le 0 \end{cases}$$

$$\lim_{n\to\infty}\left(1+\frac1n\right)^n = e \qquad \vec{v}\cdot\hat{n} \le \left\lVert v \right\rVert$$

Prices are not formulas: it costs $5 and then $6 more.
"#;

/// Diagrams: a flowchart with a branch, a loop and a subgraph, and a sequence diagram.
pub const DIAGRAMS: &str = r#"```mermaid
flowchart TD
    A[Start] --> B{Is it working?}
    B -->|Yes| C[Ship it]
    B -->|No| D[Debug]
    D --> E([Fix the bug])
    E --> B
    C --> F((Done))
```

```mermaid
flowchart LR
    subgraph Client
        U[Browser] --> S[Service worker]
    end
    subgraph Server
        API[API] --> DB[(Store)]
        API --> Q[[Queue]]
    end
    S -- fetch --> API
```

```mermaid
sequenceDiagram
    participant A as Alice
    actor B as Bob
    A->>B: Hello Bob, how are you?
    B-->>A: Fine
    Note over A,B: A short note
    loop Every minute
        A->>A: think
    end
    alt answered
        B->>A: yes
    else silent
        B--xA: no
    end
```

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Busy: start
    Busy --> Idle: finish
```

```mermaid
classDiagram
    class Animal {
      +name: String
    }
    Animal <|-- Dog
```

```mermaid
erDiagram
    CUSTOMER ||--o{ ORDER : places
```

```mermaid
pie
    title Pets
    "Dogs" : 4
    "Cats" : 2
```

```mermaid
gantt
    title Build
    dateFormat YYYY-MM-DD
    section Work
    Draft: 2026-01-01, 3d
```

```mermaid
timeline
    title Releases
    2025 : First release
    2026 : Next release
```

```mermaid
pie
    "Invalid" : -1
```
"#;

/// A long reply as a chat shows it: prose at a readable width, line breaks as typed, a word that
/// will not break, a table wider than the prose and tasks that can be ticked.
pub const LONG: &str = r#"A reply that runs on for a good many words keeps to a line that is easy to read, however wide the window it sits in is, and the table and the code under it still have all of it.
Lines typed one under another stay
one under another.

Averyveryveryverylongwordthatwouldnotfitonalineatallwithoutbeingbrokenupsomewhereinthemiddle

- [x] Prose is capped
- [ ] Tick this box: it is a control

| Column | What it holds | A longer description that wants room | Another | And one more column |
|--------|---------------|--------------------------------------|---------|---------------------|
| one | the first | a cell with a good deal to say for itself | x | y |

Hover a [link](https://example.org/hover) to see where it is.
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

fn doc(t: &Theme, md: &Markdown<App>, cx: &weft::Cx) -> View {
    let _ = t;
    md.view(cx)
}

pub fn markdown(s: &App, cx: &weft::Cx) -> View {
    let t = cx.theme();
    let pressed = match &s.engine.link {
        Some(url) => format!("Followed {url}"),
        None => "No link followed yet.".to_string(),
    };
    let variant = |name: &str, md: &Markdown<App>| {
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
                .child(doc(t, &s.engine.markdown, cx))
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
                        .child(variant("default", &s.engine.styled[0]))
                        .child(variant(
                            "soft quote, no code line, strip on hover, open table",
                            &s.engine.styled[1],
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
                        .child(variant("the theme's prose", &s.engine.prose[0]))
                        .child(variant(
                            "margins, room in quote, code and cells, a quote colour, cell type",
                            &s.engine.prose[1],
                        )),
                )
                .child(caption(
                    t,
                    "Markdown::prose sets the spacing, quote colour and table type of one message.",
                )),
        ))
        .child(section(t, "More languages", col().gap(t.spacing.s3).child(row().gap(t.spacing.s4).align(Align::Start).child(col().w(0.0).grow(1.0).child(s.engine.tail[0].view(cx))).child(col().w(0.0).grow(1.0).child(s.engine.tail[4].view(cx)))).child(
            caption(t, "One table of languages: a fence names one, and an unknown name stays plain."),
        )))
        .child(section(t, "Maths", col().gap(t.spacing.s3).child(s.engine.tail[1].view(cx)).child(
            caption(t, "$$ ... $$ is typeset from boxes and small pictures; $ ... $ is text of the line."),
        )))
        .child(section(t, "Diagrams", col().gap(t.spacing.s3).child(s.engine.tail[2].view(cx)).child(
            caption(t, "Closed supported diagrams are drawn as elements; invalid input stays code."),
        )))
        .child(section(
            t,
            "Long replies",
            col()
                .gap(t.spacing.s3)
                .child(s.engine.tail[3].view(cx))
                .child(
                    caption(
                        t,
                        match &s.engine.hovered {
                            Some(url) => format!("Over {url}"),
                            None => "The pointer is over no link.".to_string(),
                        },
                    )
                    .key("md-hover-log"),
                )
                .child(caption(
                    t,
                    "readable_width, soft_breaks, break_words, on_task and on_link_hover.",
                )),
        ))
}
