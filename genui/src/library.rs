//! Component library registry (`GenUiLibrary`, `LibraryBuilder`) and curated standard/chat catalogs.

use std::collections::BTreeMap;

use crate::ast::Diagnostic;
use crate::eval::UiTree;
use crate::prompt::{PromptOptions, compile_system_prompt};
use crate::schema::{ComponentCategory, ComponentSchema, PropDef, PropSchema, validate_tree};

/// Registry of allowed generative UI components and their positional prop schemas.
#[derive(Clone, Debug)]
pub struct GenUiLibrary {
    name: String,
    root_component: String,
    components: BTreeMap<String, ComponentSchema>,
}

impl GenUiLibrary {
    /// Returns the library's name (e.g. `"standard"` or `"chat"`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the recommended root component name (`"Stack"` or `"Card"`).
    pub fn root_component(&self) -> &str {
        &self.root_component
    }

    /// Looks up a registered component schema by exact name.
    pub fn get(&self, name: &str) -> Option<&ComponentSchema> {
        self.components.get(name)
    }

    /// Returns `true` if a component with `name` is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.components.contains_key(name)
    }

    /// Returns the number of registered components.
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Returns `true` if no components are registered.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Iterates over all registered component schemas in deterministic alphabetical order.
    pub fn components(&self) -> impl Iterator<Item = &ComponentSchema> {
        self.components.values()
    }

    /// Validates a materialized [`UiTree`] against this library's schemas.
    pub fn validate_tree(&self, tree: &UiTree) -> Vec<Diagnostic> {
        validate_tree(tree, self)
    }

    /// Compiles a deterministic LLM system prompt describing this library and DSL syntax.
    pub fn system_prompt(&self, opts: &PromptOptions) -> String {
        compile_system_prompt(self, opts)
    }
}

/// Fluent builder for constructing a [`GenUiLibrary`].
#[derive(Clone, Debug)]
pub struct LibraryBuilder {
    name: String,
    root_component: String,
    components: BTreeMap<String, ComponentSchema>,
}

impl LibraryBuilder {
    /// Creates a new library builder with `name` and expected `root_component`.
    pub fn new(name: impl Into<String>, root_component: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            root_component: root_component.into(),
            components: BTreeMap::new(),
        }
    }

    /// Registers a [`ComponentSchema`], replacing any prior entry with the same name.
    pub fn component(mut self, schema: ComponentSchema) -> Self {
        self.components.insert(schema.name.clone(), schema);
        self
    }

    /// Shorthand for registering a component from name, category, description, and props.
    pub fn with_component(
        self,
        name: impl Into<String>,
        category: ComponentCategory,
        description: impl Into<String>,
        props: Vec<PropDef>,
    ) -> Self {
        self.component(ComponentSchema::new(name, category, props, description))
    }

    /// Removes a component by name (useful when deriving subsets).
    pub fn without(mut self, name: &str) -> Self {
        self.components.remove(name);
        self
    }

    /// Finalizes the [`GenUiLibrary`].
    pub fn build(self) -> GenUiLibrary {
        GenUiLibrary {
            name: self.name,
            root_component: self.root_component,
            components: self.components,
        }
    }
}

fn tone_schema() -> PropSchema {
    PropSchema::enumeration(&["neutral", "info", "success", "warning", "danger"])
}

fn build_shared_components(mut b: LibraryBuilder) -> LibraryBuilder {
    use ComponentCategory::*;
    use PropDef as P;
    use PropSchema as S;

    // 6.1 Layout & Structural Chrome
    b = b
        .with_component(
            "Card",
            Layout,
            "Framed container grouping related child components.",
            vec![
                P::required("children", S::NodeList),
                P::optional(
                    "variant",
                    S::enumeration(&["default", "elevated", "sunken", "outline"]),
                ),
                P::optional("padding", S::enumeration(&["sm", "md", "lg"])),
            ],
        )
        .with_component(
            "CardHeader",
            Layout,
            "Title bar for a card with optional subtitle, badge, and trailing action.",
            vec![
                P::required("title", S::String),
                P::optional("subtitle", S::String),
                P::optional("badge", S::String),
                P::optional("action", S::Node),
            ],
        )
        .with_component(
            "SectionBlock",
            Layout,
            "Grouped stack of collapsible or titled sections.",
            vec![
                P::required("sections", S::NodeList),
                P::optional("title", S::String),
            ],
        )
        .with_component(
            "SectionItem",
            Layout,
            "One titled section inside a SectionBlock.",
            vec![
                P::required("title", S::String),
                P::required("children", S::NodeList),
                P::optional("subtitle", S::String),
                P::optional("collapsed", S::Bool),
            ],
        )
        .with_component(
            "Accordion",
            Layout,
            "Expandable disclosure group.",
            vec![
                P::required("items", S::NodeList),
                P::optional("multiple", S::Bool),
                P::optional("default_open", S::array(S::String)),
            ],
        )
        .with_component(
            "AccordionItem",
            Layout,
            "One expandable panel inside an Accordion.",
            vec![
                P::required("id", S::String),
                P::required("title", S::String),
                P::required("children", S::NodeList),
            ],
        )
        .with_component(
            "Tabs",
            Layout,
            "Tabbed content switcher.",
            vec![
                P::required("items", S::NodeList),
                P::optional("active", S::reactive(S::String)),
                P::optional("variant", S::enumeration(&["line", "pill"])),
            ],
        )
        .with_component(
            "TabItem",
            Layout,
            "One tab panel inside Tabs.",
            vec![
                P::required("id", S::String),
                P::required("label", S::String),
                P::required("children", S::NodeList),
                P::optional("icon", S::String),
            ],
        )
        .with_component(
            "Carousel",
            Layout,
            "Horizontal paged strip of items.",
            vec![
                P::required("items", S::NodeList),
                P::optional("active", S::reactive(S::Number)),
                P::optional("show_dots", S::Bool),
            ],
        )
        .with_component(
            "Separator",
            Layout,
            "Horizontal or vertical divider with optional label.",
            vec![
                P::optional("label", S::String),
                P::optional("orientation", S::enumeration(&["horizontal", "vertical"])),
            ],
        )
        .with_component(
            "CompositeCardBlock",
            Layout,
            "Card divided into header, body, and optional footer slots.",
            vec![
                P::required("header", S::Node),
                P::required("body", S::NodeList),
                P::optional("footer", S::NodeList),
            ],
        )
        .with_component(
            "ContextCardBlock",
            Layout,
            "Metadata summary card with optional icon and click action.",
            vec![
                P::required("title", S::String),
                P::required("description", S::String),
                P::optional("meta", S::Object),
                P::optional("icon", S::String),
                P::optional("action", S::Action),
            ],
        )
        .with_component(
            "OverviewCardBlock",
            Layout,
            "KPI overview card displaying MetricIndicator tiles.",
            vec![
                P::required("title", S::String),
                P::required("metrics", S::NodeList),
                P::optional("summary", S::String),
                P::optional("footer", S::Node),
            ],
        )
        .with_component(
            "SnippetCardBlock",
            Layout,
            "Titled code snippet card with caption and action.",
            vec![
                P::required("title", S::String),
                P::required("code", S::String),
                P::optional("language", S::String),
                P::optional("caption", S::String),
                P::optional("action", S::Action),
            ],
        )
        .with_component(
            "VisualCardBlock",
            Layout,
            "Media-led card pairing a visual node with caption and action.",
            vec![
                P::required("title", S::String),
                P::required("media", S::Node),
                P::optional("caption", S::String),
                P::optional("badge", S::String),
                P::optional("action", S::Action),
            ],
        );

    // 6.2 Content, Typography & Media
    b = b
        .with_component(
            "Text",
            Content,
            "Styled text run.",
            vec![
                P::required("content", S::String),
                P::optional("size", S::enumeration(&["xs", "sm", "md", "lg", "xl"])),
                P::optional("tone", tone_schema()),
                P::optional("align", S::enumeration(&["start", "center", "end"])),
            ],
        )
        .with_component(
            "BoldText",
            Content,
            "Emphasized bold text run.",
            vec![
                P::required("content", S::String),
                P::optional("size", S::enumeration(&["xs", "sm", "md", "lg"])),
            ],
        )
        .with_component(
            "TextContent",
            Content,
            "Flowing prose block.",
            vec![
                P::required("content", S::String),
                P::optional("size", S::enumeration(&["sm", "md", "lg"])),
            ],
        )
        .with_component(
            "InlineHeader",
            Content,
            "Section heading with level 1..4 and optional subtitle.",
            vec![
                P::required("title", S::String),
                P::optional("level", S::Number),
                P::optional("subtitle", S::String),
            ],
        )
        .with_component(
            "Label",
            Content,
            "Field label with optional required mark and hint.",
            vec![
                P::required("text", S::String),
                P::optional("required", S::Bool),
                P::optional("hint", S::String),
            ],
        )
        .with_component(
            "MarkDownRenderer",
            Content,
            "Renders sanitized Markdown prose.",
            vec![P::required("markdown", S::String)],
        )
        .with_component(
            "CodeBlock",
            Content,
            "Syntax-highlighted monospace code block.",
            vec![
                P::required("code", S::String),
                P::optional("language", S::String),
                P::optional("title", S::String),
                P::optional("line_numbers", S::Bool),
            ],
        )
        .with_component(
            "Callout",
            Content,
            "Titled semantic callout banner.",
            vec![
                P::required("title", S::String),
                P::required("description", S::String),
                P::optional("tone", tone_schema()),
                P::optional("icon", S::String),
            ],
        )
        .with_component(
            "TextCallout",
            Content,
            "Compact single-body callout banner.",
            vec![
                P::required("content", S::String),
                P::optional("tone", tone_schema()),
            ],
        )
        .with_component(
            "MetricIndicator",
            Content,
            "KPI tile displaying label, value, delta, and trend.",
            vec![
                P::required("label", S::String),
                P::required("value", S::union(vec![S::String, S::Number])),
                P::optional("delta", S::String),
                P::optional("trend", S::enumeration(&["up", "down", "flat"])),
                P::optional("tone", tone_schema()),
            ],
        )
        .with_component(
            "Tag",
            Content,
            "Compact pill badge.",
            vec![
                P::required("label", S::String),
                P::optional("tone", tone_schema()),
                P::optional("icon", S::String),
            ],
        )
        .with_component(
            "TagBlock",
            Content,
            "Wrapping strip of Tag nodes or string labels.",
            vec![
                P::required("tags", S::union(vec![S::NodeList, S::array(S::String)])),
                P::optional("wrap", S::Bool),
            ],
        )
        .with_component(
            "Chips",
            Content,
            "Interactive selectable chip strip.",
            vec![
                P::required(
                    "options",
                    S::union(vec![S::array(S::String), S::NodeList, S::array(S::Object)]),
                ),
                P::optional(
                    "selected",
                    S::union(vec![
                        S::reactive(S::String),
                        S::reactive(S::array(S::String)),
                    ]),
                ),
                P::optional("multiple", S::Bool),
                P::optional("on_change", S::Action),
            ],
        )
        .with_component(
            "ChipItem",
            Content,
            "One chip option inside Chips.",
            vec![
                P::required("value", S::String),
                P::required("label", S::String),
                P::optional("icon", S::String),
            ],
        )
        .with_component(
            "Icon",
            Content,
            "Named vector icon.",
            vec![
                P::required("name", S::String),
                P::optional("size", S::enumeration(&["xs", "sm", "md", "lg"])),
                P::optional("tone", tone_schema()),
            ],
        )
        .with_component(
            "IconText",
            Content,
            "Inline icon paired with text.",
            vec![
                P::required("icon", S::String),
                P::required("text", S::String),
                P::optional("tone", tone_schema()),
                P::optional("size", S::enumeration(&["xs", "sm", "md"])),
            ],
        )
        .with_component(
            "Image",
            Content,
            "Resolved image element.",
            vec![
                P::required("src", S::String),
                P::required("alt", S::String),
                P::optional("aspect", S::String),
                P::optional("fit", S::enumeration(&["cover", "contain"])),
            ],
        )
        .with_component(
            "ImageBlock",
            Content,
            "Image with optional caption.",
            vec![
                P::required("src", S::String),
                P::required("alt", S::String),
                P::optional("caption", S::String),
            ],
        )
        .with_component(
            "ImageGallery",
            Content,
            "Multi-column grid of Image or ImageBlock nodes.",
            vec![
                P::required("images", S::NodeList),
                P::optional("columns", S::Number),
            ],
        )
        .with_component(
            "ImageText",
            Content,
            "Horizontal media row with title and subtitle.",
            vec![
                P::required("src", S::String),
                P::required("title", S::String),
                P::optional("subtitle", S::String),
                P::optional("alt", S::String),
                P::optional("action", S::Action),
            ],
        )
        .with_component(
            "ImageTextLarge",
            Content,
            "Feature media card with title and description.",
            vec![
                P::required("src", S::String),
                P::required("title", S::String),
                P::required("description", S::String),
                P::optional("alt", S::String),
                P::optional("action", S::Action),
            ],
        );

    // 6.3 Lists, Steps & Tables
    b = b
        .with_component(
            "ListBlock",
            ListAndTable,
            "Vertical list of ListItem rows.",
            vec![
                P::required("items", S::NodeList),
                P::optional("title", S::String),
                P::optional("variant", S::enumeration(&["plain", "divided", "card"])),
            ],
        )
        .with_component(
            "ListItem",
            ListAndTable,
            "Single row inside a ListBlock.",
            vec![
                P::required("title", S::String),
                P::optional("subtitle", S::String),
                P::optional("icon", S::String),
                P::optional("trailing", S::union(vec![S::String, S::Node])),
                P::optional("action", S::Action),
            ],
        )
        .with_component(
            "EntityList",
            ListAndTable,
            "Structured entity list with avatar, badge, and metadata columns.",
            vec![
                P::required("items", S::union(vec![S::NodeList, S::array(S::Object)])),
                P::optional("title", S::String),
                P::optional("empty_text", S::String),
            ],
        )
        .with_component(
            "EntityItem",
            ListAndTable,
            "One entry inside an EntityList.",
            vec![
                P::required("title", S::String),
                P::optional("subtitle", S::String),
                P::optional("badge", S::String),
                P::optional("meta", S::String),
            ],
        )
        .with_component(
            "Steps",
            ListAndTable,
            "Progress stepper showing ordered workflow stages.",
            vec![
                P::required("steps", S::union(vec![S::NodeList, S::array(S::Object)])),
                P::optional("active", S::Number),
                P::optional("orientation", S::enumeration(&["vertical", "horizontal"])),
            ],
        )
        .with_component(
            "StepEntry",
            ListAndTable,
            "One stage inside Steps.",
            vec![
                P::required("title", S::String),
                P::optional("description", S::String),
                P::optional(
                    "status",
                    S::enumeration(&["pending", "active", "done", "error"]),
                ),
            ],
        )
        .with_component(
            "Table",
            ListAndTable,
            "Tabular data grid.",
            vec![
                P::required(
                    "columns",
                    S::union(vec![S::NodeList, S::array(S::Object), S::array(S::String)]),
                ),
                P::required(
                    "rows",
                    S::union(vec![S::array(S::Object), S::array(S::array(S::Any))]),
                ),
                P::optional("sortable", S::Bool),
                P::optional("caption", S::String),
            ],
        )
        .with_component(
            "TableCol",
            ListAndTable,
            "Column definition for Table or EditableTable.",
            vec![
                P::required("key", S::String),
                P::required("label", S::String),
                P::optional("align", S::enumeration(&["start", "center", "end"])),
            ],
        );

    // 6.4 Interactive Forms & Actions
    b = b
        .with_component(
            "Form",
            FormAndAction,
            "Validated form container gating submission on field rules.",
            vec![
                P::required("name", S::String),
                P::required("fields", S::NodeList),
                P::optional("submit_label", S::String),
                P::optional("on_submit", S::Action),
                P::optional("reset_label", S::String),
            ],
        )
        .with_component(
            "FormControl",
            FormAndAction,
            "Labeled wrapper around a form input with optional hint.",
            vec![
                P::required("label", S::String),
                P::required("input", S::Node),
                P::optional("hint", S::String),
                P::optional("required", S::Bool),
            ],
        )
        .with_component(
            "Input",
            FormAndAction,
            "Single-line text input with validation rules and two-way state binding.",
            vec![
                P::required("name", S::String),
                P::optional("placeholder", S::String),
                P::optional(
                    "input_type",
                    S::enumeration(&["text", "email", "url", "number", "password"]),
                ),
                P::optional("rules", S::Rules),
                P::optional(
                    "value",
                    S::union(vec![S::reactive(S::String), S::reactive(S::Number)]),
                ),
            ],
        )
        .with_component(
            "TextArea",
            FormAndAction,
            "Multi-line text area input.",
            vec![
                P::required("name", S::String),
                P::optional("placeholder", S::String),
                P::optional("rows", S::Number),
                P::optional("rules", S::Rules),
                P::optional("value", S::reactive(S::String)),
            ],
        )
        .with_component(
            "Select",
            FormAndAction,
            "Dropdown option selector.",
            vec![
                P::required("name", S::String),
                P::required(
                    "options",
                    S::union(vec![S::NodeList, S::array(S::Object), S::array(S::String)]),
                ),
                P::optional("placeholder", S::String),
                P::optional("rules", S::Rules),
                P::optional("value", S::reactive(S::String)),
            ],
        )
        .with_component(
            "SelectOpt",
            FormAndAction,
            "One option inside Select, CheckBoxGroup, RadioGroup, or SwitchGroup.",
            vec![
                P::required("value", S::String),
                P::required("label", S::String),
                P::optional("disabled", S::Bool),
            ],
        )
        .with_component(
            "DatePicker",
            FormAndAction,
            "Calendar date input.",
            vec![
                P::required("name", S::String),
                P::optional("placeholder", S::String),
                P::optional("rules", S::Rules),
                P::optional("value", S::reactive(S::String)),
            ],
        )
        .with_component(
            "Slider",
            FormAndAction,
            "Numeric range slider.",
            vec![
                P::required("name", S::String),
                P::required("min", S::Number),
                P::required("max", S::Number),
                P::optional("step", S::Number),
                P::optional("value", S::reactive(S::Number)),
                P::optional("label", S::String),
            ],
        )
        .with_component(
            "CheckBoxGroup",
            FormAndAction,
            "Multi-select checkbox group.",
            vec![
                P::required("name", S::String),
                P::required(
                    "options",
                    S::union(vec![S::NodeList, S::array(S::Object), S::array(S::String)]),
                ),
                P::optional("rules", S::Rules),
                P::optional("value", S::reactive(S::array(S::String))),
            ],
        )
        .with_component(
            "RadioGroup",
            FormAndAction,
            "Single-select radio group.",
            vec![
                P::required("name", S::String),
                P::required(
                    "options",
                    S::union(vec![S::NodeList, S::array(S::Object), S::array(S::String)]),
                ),
                P::optional("rules", S::Rules),
                P::optional("value", S::reactive(S::String)),
            ],
        )
        .with_component(
            "SwitchGroup",
            FormAndAction,
            "Group of boolean toggle switches.",
            vec![
                P::required("name", S::String),
                P::required(
                    "options",
                    S::union(vec![S::NodeList, S::array(S::Object), S::array(S::String)]),
                ),
                P::optional(
                    "value",
                    S::union(vec![
                        S::reactive(S::Object),
                        S::reactive(S::array(S::String)),
                    ]),
                ),
            ],
        )
        .with_component(
            "OptionCards",
            FormAndAction,
            "Selectable visual option cards.",
            vec![
                P::required("name", S::String),
                P::required("options", S::union(vec![S::NodeList, S::array(S::Object)])),
                P::optional("multiple", S::Bool),
                P::optional(
                    "value",
                    S::union(vec![
                        S::reactive(S::String),
                        S::reactive(S::array(S::String)),
                    ]),
                ),
            ],
        )
        .with_component(
            "OptionCardItem",
            FormAndAction,
            "One visual option card inside OptionCards.",
            vec![
                P::required("value", S::String),
                P::required("title", S::String),
                P::optional("description", S::String),
                P::optional("badge", S::String),
            ],
        )
        .with_component(
            "Button",
            FormAndAction,
            "Clickable button triggering an action.",
            vec![
                P::required("label", S::String),
                P::required("action", S::Action),
                P::optional(
                    "variant",
                    S::enumeration(&["primary", "secondary", "ghost", "danger"]),
                ),
                P::optional("icon", S::String),
                P::optional("disabled", S::Bool),
            ],
        )
        .with_component(
            "IconButton",
            FormAndAction,
            "Compact icon-only action button with accessible label.",
            vec![
                P::required("icon", S::String),
                P::required("label", S::String),
                P::required("action", S::Action),
                P::optional(
                    "variant",
                    S::enumeration(&["primary", "secondary", "ghost"]),
                ),
            ],
        )
        .with_component(
            "Buttons",
            FormAndAction,
            "Horizontal action bar grouping Button nodes.",
            vec![
                P::required("buttons", S::NodeList),
                P::optional("align", S::enumeration(&["start", "end", "stretch"])),
            ],
        );

    // 6.5 Read-Only Chart Adapters
    b = b
        .with_component(
            "BarChart",
            Chart,
            "Categorical bar chart.",
            vec![
                P::required("title", S::String),
                P::required("data", S::array(S::Object)),
                P::optional("x_key", S::String),
                P::optional("y_key", S::String),
            ],
        )
        .with_component(
            "LineChart",
            Chart,
            "Multi-series line chart.",
            vec![
                P::required("title", S::String),
                P::required("series", S::array(S::Object)),
                P::optional("show_legend", S::Bool),
            ],
        )
        .with_component(
            "PieChart",
            Chart,
            "Pie or donut proportion chart.",
            vec![
                P::required("title", S::String),
                P::required("slices", S::array(S::Object)),
                P::optional("donut", S::Bool),
            ],
        )
        .with_component(
            "RadarChart",
            Chart,
            "Multi-axis radar chart.",
            vec![
                P::required("title", S::String),
                P::required("axes", S::array(S::String)),
                P::required("series", S::array(S::Object)),
            ],
        )
        .with_component(
            "Heatmap",
            Chart,
            "2D matrix heatmap.",
            vec![
                P::required("title", S::String),
                P::required("rows", S::array(S::String)),
                P::required("cols", S::array(S::String)),
                P::required("values", S::array(S::array(S::Number))),
            ],
        )
        .with_component(
            "Sparkline",
            Chart,
            "Compact inline trend line.",
            vec![
                P::required("values", S::array(S::Number)),
                P::optional("tone", tone_schema()),
            ],
        );

    b
}

/// Returns the full dashboard, report, workspace, and form library (`root = Stack(...)`).
pub fn standard_library() -> GenUiLibrary {
    use ComponentCategory::*;
    use PropDef as P;
    use PropSchema as S;

    let b = LibraryBuilder::new("standard", "Stack")
        .with_component(
            "Stack",
            Layout,
            "Flexible vertical or horizontal container.",
            vec![
                P::required("children", S::NodeList),
                P::optional("direction", S::enumeration(&["vertical", "horizontal"])),
                P::optional("gap", S::enumeration(&["none", "xs", "sm", "md", "lg"])),
                P::optional(
                    "align",
                    S::enumeration(&["start", "center", "end", "stretch"]),
                ),
                P::optional("wrap", S::Bool),
            ],
        )
        .with_component(
            "Modal",
            Layout,
            "Dialog overlay controlled by reactive open state.",
            vec![
                P::required("title", S::String),
                P::required("children", S::NodeList),
                P::optional("open", S::reactive(S::Bool)),
                P::optional("footer", S::NodeList),
                P::optional("size", S::enumeration(&["sm", "md", "lg"])),
            ],
        )
        .with_component(
            "EditableTable",
            ListAndTable,
            "Inline-editable data table bound to reactive rows.",
            vec![
                P::required(
                    "columns",
                    S::union(vec![S::NodeList, S::array(S::Object), S::array(S::String)]),
                ),
                P::required("rows", S::reactive(S::array(S::Object))),
                P::optional("on_change", S::Action),
            ],
        );

    build_shared_components(b).build()
}

/// Returns the conversational turn library (`root = Card(...)`), including follow-up blocks and
/// excluding full-page `Stack`, `Modal`, and `EditableTable` components.
pub fn chat_library() -> GenUiLibrary {
    use ComponentCategory::*;
    use PropDef as P;
    use PropSchema as S;

    let b = LibraryBuilder::new("chat", "Card")
        .with_component(
            "FollowUpBlock",
            FormAndAction,
            "Strip of suggested follow-up prompt chips.",
            vec![
                P::required("items", S::NodeList),
                P::optional("title", S::String),
            ],
        )
        .with_component(
            "FollowUpItem",
            FormAndAction,
            "Follow-up action chip firing @ToAssistant(prompt ?? label).",
            vec![
                P::required("label", S::String),
                P::optional("prompt", S::String),
                P::optional("icon", S::String),
            ],
        );

    build_shared_components(b).build()
}
