//! What a document is, in structured form: [`Schema`].
//!
//! On the web this is JSON-LD in the page's head, which search engines read. A native window
//! has no head and nothing indexes it, so here it does two things:
//!
//! - [`Schema::apply`] puts what assistive tools can hold on the document's root: a role, the
//!   name, the description, and the words for its kind (`role_description`, which the app gives).
//!   An accessibility tree has no place for an author, a date, an address or a picture: those
//!   are not told to a tool. Show them in the document if the person should hear them.
//! - [`Schema::to_json_ld`] writes the whole of it as JSON-LD, for the app to put where the web
//!   will read it: a page it publishes, an export, a file next to the document.

use weft::{El, Role};

/// The schema.org type of a document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SchemaKind {
    /// `WebPage` (default).
    #[default]
    WebPage,
    /// `WebSite`.
    WebSite,
    /// `Article`.
    Article,
    /// `BlogPosting`.
    BlogPosting,
    /// `NewsArticle`.
    NewsArticle,
    /// `TechArticle`.
    TechArticle,
    /// `Organization`.
    Organization,
    /// `Person`.
    Person,
    /// `Product`.
    Product,
    /// `Event`.
    Event,
    /// `SoftwareApplication`.
    SoftwareApplication,
    /// Another schema.org type, by its name (`Recipe`).
    Other(String),
}

impl SchemaKind {
    /// The type's schema.org name.
    pub fn as_str(&self) -> &str {
        match self {
            SchemaKind::WebPage => "WebPage",
            SchemaKind::WebSite => "WebSite",
            SchemaKind::Article => "Article",
            SchemaKind::BlogPosting => "BlogPosting",
            SchemaKind::NewsArticle => "NewsArticle",
            SchemaKind::TechArticle => "TechArticle",
            SchemaKind::Organization => "Organization",
            SchemaKind::Person => "Person",
            SchemaKind::Product => "Product",
            SchemaKind::Event => "Event",
            SchemaKind::SoftwareApplication => "SoftwareApplication",
            SchemaKind::Other(name) => name,
        }
    }

    /// An article's name is its `headline` as well.
    fn is_article(&self) -> bool {
        matches!(
            self,
            SchemaKind::Article
                | SchemaKind::BlogPosting
                | SchemaKind::NewsArticle
                | SchemaKind::TechArticle
        )
    }
}

/// Structured metadata of a document: its kind, name, description, author and dates (see the
/// module's description for where each goes).
///
/// ```
/// use weft_kit::{Schema, SchemaKind};
///
/// let s = Schema::new(SchemaKind::BlogPosting, "Shipping weft")
///     .author("Ada")
///     .published("2026-12-01");
/// assert!(s.to_json_ld().contains(r#""@type":"BlogPosting""#));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    /// The schema.org type.
    pub kind: SchemaKind,
    /// The document's name (an article's headline).
    pub name: String,
    /// What it is about.
    pub description: Option<String>,
    /// Who wrote it.
    pub author: Option<String>,
    /// The author's address.
    pub author_url: Option<String>,
    /// When it was published, as ISO 8601 (`2026-12-01`).
    pub published: Option<String>,
    /// When it was last changed, as ISO 8601.
    pub modified: Option<String>,
    /// Its address.
    pub url: Option<String>,
    /// The address of its picture.
    pub image: Option<String>,
    /// The words for its kind that a tool says (`"Article"`), from the app.
    pub kind_label: Option<String>,
    /// The role of the root it is applied to.
    pub role: Role,
}

impl Schema {
    /// The schema of a document of `kind` named `name`; its root is the window's main part.
    pub fn new(kind: SchemaKind, name: impl Into<String>) -> Schema {
        Schema {
            kind,
            name: name.into(),
            description: None,
            author: None,
            author_url: None,
            published: None,
            modified: None,
            url: None,
            image: None,
            kind_label: None,
            role: Role::Main,
        }
    }

    /// What it is about.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Who wrote it.
    pub fn author(mut self, name: impl Into<String>) -> Self {
        self.author = Some(name.into());
        self
    }

    /// The author's address.
    pub fn author_url(mut self, url: impl Into<String>) -> Self {
        self.author_url = Some(url.into());
        self
    }

    /// When it was published, as ISO 8601.
    pub fn published(mut self, date: impl Into<String>) -> Self {
        self.published = Some(date.into());
        self
    }

    /// When it was last changed, as ISO 8601.
    pub fn modified(mut self, date: impl Into<String>) -> Self {
        self.modified = Some(date.into());
        self
    }

    /// Its address.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// The address of its picture.
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(url.into());
        self
    }

    /// The words a tool says for its kind, in place of the role's own (`"Article"`).
    pub fn kind_label(mut self, words: impl Into<String>) -> Self {
        self.kind_label = Some(words.into());
        self
    }

    /// The role of the root, in place of [`Role::Main`]: [`Role::Region`] for a document that is
    /// one part of a window.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// `root` with the role, the name, the description and the kind's words.
    pub fn apply<S>(&self, root: El<S>) -> El<S> {
        let mut root = root.role(self.role).label(self.name.clone());
        if let Some(d) = &self.description {
            root = root.describe(d.clone());
        }
        if let Some(words) = &self.kind_label {
            root = root.role_description(words.clone());
        }
        root
    }

    /// The schema as one JSON-LD object (`{"@context":"https://schema.org",…}`), with no
    /// spaces; what is not given is left out.
    pub fn to_json_ld(&self) -> String {
        let mut out = String::from("{\"@context\":\"https://schema.org\"");
        field(&mut out, "@type", self.kind.as_str());
        field(&mut out, "name", &self.name);
        if self.kind.is_article() {
            field(&mut out, "headline", &self.name);
        }
        if let Some(d) = &self.description {
            field(&mut out, "description", d);
        }
        if let Some(name) = &self.author {
            out.push_str(",\"author\":{\"@type\":\"Person\"");
            field(&mut out, "name", name);
            if let Some(url) = &self.author_url {
                field(&mut out, "url", url);
            }
            out.push('}');
        }
        for (name, value) in [
            ("datePublished", &self.published),
            ("dateModified", &self.modified),
            ("url", &self.url),
            ("image", &self.image),
        ] {
            if let Some(v) = value {
                field(&mut out, name, v);
            }
        }
        out.push('}');
        out
    }
}

/// Adds `,"name":"value"` to `out`.
fn field(out: &mut String, name: &str, value: &str) {
    out.push(',');
    quote(out, name);
    out.push(':');
    quote(out, value);
}

/// Adds `s` to `out` as a JSON string. `<` is written `\u003c`, so that no text of the object
/// opens or closes anything when it sits in a `<script>` element.
fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_ld_has_the_given_fields_in_order() {
        let s = Schema::new(SchemaKind::Article, "Hello")
            .description("Intro")
            .author("Ada")
            .author_url("https://ada.dev")
            .published("2026-12-01")
            .url("https://weft.dev/hello");
        assert_eq!(
            s.to_json_ld(),
            r#"{"@context":"https://schema.org","@type":"Article","name":"Hello","headline":"Hello","description":"Intro","author":{"@type":"Person","name":"Ada","url":"https://ada.dev"},"datePublished":"2026-12-01","url":"https://weft.dev/hello"}"#
        );
        assert_eq!(
            Schema::new(SchemaKind::Other("Recipe".into()), "Soup").to_json_ld(),
            r#"{"@context":"https://schema.org","@type":"Recipe","name":"Soup"}"#
        );
    }

    #[test]
    fn strings_are_escaped_for_json_and_a_script_element() {
        let mut out = String::new();
        quote(&mut out, "a \"b\"\\\n\u{1}<!--<script></script>");
        assert_eq!(
            out,
            r#""a \"b\"\\\n\u0001\u003c!--\u003cscript>\u003c/script>""#
        );
    }
}
