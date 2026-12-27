//! The app's screens as addresses, with a history: [`Router`], [`Route`] and [`RouteTarget`], and
//! [`Link::to`].
//!
//! A [`Route`] is the app's enum of screens, read from and written as a path (`/docs/intro`).
//! The [`Router`] keeps the screens the person went through, back and forward, and tells the
//! app's own addresses from the web's: a path, a link of the app's scheme (`notes://docs/intro`,
//! a deep link the system hands over through `Runtime::on_open`) and an address under the
//! app's site go to a screen; any other opens in the person's browser. Its handlers are made
//! for the runtime's hooks:
//!
//! ```
//! use weft::{Runtime, Shortcuts};
//! use weft_kit::{Route, Router};
//!
//! #[derive(Clone, Debug, PartialEq)]
//! enum Screen { Home, Note(u32) }
//!
//! impl Route for Screen {
//!     fn parse(path: &str) -> Option<Screen> {
//!         match path.trim_end_matches('/') {
//!             "" => Some(Screen::Home),
//!             p => Some(Screen::Note(p.strip_prefix("/notes/")?.parse().ok()?)),
//!         }
//!     }
//!     fn format(&self) -> String {
//!         match self {
//!             Screen::Home => "/".into(),
//!             Screen::Note(id) => format!("/notes/{id}"),
//!         }
//!     }
//! }
//!
//! struct App { router: Router<Screen> }
//!
//! fn wire(rt: &mut Runtime<App>) {
//!     rt.on_open(Router::open_handler(|s: &mut App| &mut s.router));
//!     rt.on_back(Router::back_handler(|s: &mut App| &mut s.router));
//!     rt.on_forward(Router::forward_handler(|s: &mut App| &mut s.router));
//!     rt.set_shortcuts(Router::bind_keys(Shortcuts::new(), |s: &mut App| &mut s.router, "back", "forward"));
//! }
//! ```

use weft::{Act, OpenTarget, Shortcuts};

use crate::link::Link;

/// A screen of the app, as an address: [`Route::parse`] reads the path of an address (from its
/// `/`, with any `?query` and `#fragment`), and [`Route::format`] writes one that reads back as
/// the same screen.
pub trait Route: Clone + PartialEq + 'static {
    /// The screen of `path` (`/docs/intro`), or `None` when it names none.
    fn parse(path: &str) -> Option<Self>;
    /// The path of the screen, from its `/`.
    fn format(&self) -> String;
}

/// Where an address goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteTarget<R> {
    /// One of the app's screens.
    Route(R),
    /// An address of the app that names no screen: its path.
    Unknown(String),
    /// An address of somewhere else, for [`Act::open_url`].
    External(String),
}

/// The screen shown and the history of screens, back and forward, with how the app's own
/// addresses look (see the module's description). The app keeps it in its state and reads
/// [`Router::current`] in its view.
#[derive(Clone, Debug)]
pub struct Router<R> {
    stack: Vec<R>,
    at: usize,
    scheme: Option<String>,
    base: Option<String>,
}

/// The router in the app's state.
type Lens<S, R> = fn(&mut S) -> &mut Router<R>;

impl<R: Route> Router<R> {
    /// A router showing `home`, with no history.
    pub fn new(home: R) -> Router<R> {
        Router {
            stack: vec![home],
            at: 0,
            scheme: None,
            base: None,
        }
    }

    /// The scheme of the app's deep links (`notes` for `notes://docs/intro`), which the app
    /// claims with `Runtime::claim_scheme`.
    pub fn scheme(mut self, scheme: impl Into<String>) -> Self {
        self.scheme = Some(scheme.into());
        self
    }

    /// The address of the app's site (`https://notes.app`): an address under it is a screen.
    pub fn base(mut self, url: impl Into<String>) -> Self {
        self.base = Some(url.into().trim_end_matches('/').to_string());
        self
    }

    /// The screen shown.
    pub fn current(&self) -> &R {
        &self.stack[self.at]
    }

    /// The screens of the history, oldest first, and the place of the one shown.
    pub fn history(&self) -> (&[R], usize) {
        (&self.stack, self.at)
    }

    /// Shows `route`, after the one shown; the screens that were forward of it are dropped.
    /// Showing the screen that is shown does nothing; `false` says so.
    pub fn push(&mut self, route: R) -> bool {
        if *self.current() == route {
            return false;
        }
        self.stack.truncate(self.at + 1);
        self.stack.push(route);
        self.at += 1;
        true
    }

    /// Shows `route` in place of the one shown, with the history as it is.
    pub fn replace(&mut self, route: R) {
        self.stack[self.at] = route;
    }

    /// Whether there is a screen to go back to.
    pub fn can_back(&self) -> bool {
        self.at > 0
    }

    /// Whether there is a screen to go forward to.
    pub fn can_forward(&self) -> bool {
        self.at + 1 < self.stack.len()
    }

    /// Goes back a screen; `false` when there is none.
    pub fn back(&mut self) -> bool {
        let can = self.can_back();
        if can {
            self.at -= 1;
        }
        can
    }

    /// Goes forward a screen; `false` when there is none.
    pub fn forward(&mut self) -> bool {
        let can = self.can_forward();
        if can {
            self.at += 1;
        }
        can
    }

    /// The path of `route`, for a link inside the app.
    pub fn href(&self, route: &R) -> String {
        route.format()
    }

    /// The deep link of `route` (`notes://docs/intro`), when the router has a scheme.
    pub fn deep_link(&self, route: &R) -> Option<String> {
        let scheme = self.scheme.as_ref()?;
        Some(format!(
            "{scheme}://{}",
            route.format().trim_start_matches('/')
        ))
    }

    /// The path of `url` when it is an address of the app: a path (`/docs`, not `//host`), a
    /// link of its scheme, or an address under its base.
    pub fn path_of(&self, url: &str) -> Option<String> {
        let rest = if url.starts_with('/') && !url.starts_with("//") {
            url
        } else if let Some(rest) = self
            .scheme
            .as_ref()
            .and_then(|s| url.strip_prefix(s.as_str())?.strip_prefix(':'))
        {
            rest.trim_start_matches('/')
        } else {
            let rest = url.strip_prefix(self.base.as_deref()?)?;
            if !rest.is_empty() && !rest.starts_with(['/', '?', '#']) {
                // `https://notes.apple.com` is not under `https://notes.app`.
                return None;
            }
            rest
        };
        Some(if rest.starts_with('/') {
            rest.to_string()
        } else {
            format!("/{rest}")
        })
    }

    /// Where `url` goes.
    pub fn target(&self, url: &str) -> RouteTarget<R> {
        match self.path_of(url) {
            Some(path) => match R::parse(&path) {
                Some(route) => RouteTarget::Route(route),
                None => RouteTarget::Unknown(path),
            },
            None => RouteTarget::External(url.to_string()),
        }
    }

    /// Follows `url`: shows its screen, or opens an address of somewhere else with `a`. An
    /// address of the app that names no screen does nothing. What it did is returned.
    pub fn follow(&mut self, url: &str, a: &mut Act) -> RouteTarget<R> {
        let target = self.target(url);
        match &target {
            RouteTarget::Route(route) => {
                self.push(route.clone());
            }
            RouteTarget::External(url) => a.open_url(url.clone()),
            RouteTarget::Unknown(_) => {}
        }
        target
    }

    /// What a link does, for `Markdown::on_link` and [`Mdx::on_link`](crate::Mdx::on_link):
    /// [`Router::follow`] on the router `lens` finds, with an address of somewhere else opened by
    /// [`Act::open_link`], as the app may not have written the text.
    pub fn link_handler<S: 'static>(lens: Lens<S, R>) -> impl Fn(&mut S, &mut Act, &str) + 'static {
        move |s, a, url| {
            let router = lens(s);
            match router.target(url) {
                RouteTarget::External(url) => a.open_link(&url),
                _ => {
                    router.follow(url, a);
                }
            }
        }
    }

    /// What a deep link does, for `Runtime::on_open`: a link of the app shows its screen, as
    /// the only one forward of the one shown. A file, and another address, are left alone.
    pub fn open_handler<S: 'static>(
        lens: Lens<S, R>,
    ) -> impl Fn(&mut S, &mut Act, &OpenTarget) + 'static {
        move |s, _, target| {
            let router = lens(s);
            if let OpenTarget::Url(url) = target
                && let RouteTarget::Route(route) = router.target(url)
            {
                router.push(route);
            }
        }
    }

    /// Back a screen, for `Runtime::on_back` (a phone's back button, a mouse's side button).
    pub fn back_handler<S: 'static>(
        lens: Lens<S, R>,
    ) -> impl Fn(&mut S, &mut Act) -> bool + 'static {
        move |s, _| lens(s).back()
    }

    /// Forward a screen, for `Runtime::on_forward`.
    pub fn forward_handler<S: 'static>(
        lens: Lens<S, R>,
    ) -> impl Fn(&mut S, &mut Act) -> bool + 'static {
        move |s, _| lens(s).forward()
    }

    /// `table` with Command-[ (back) and Command-] (forward) bound to the router, named
    /// `back_id` and `forward_id` for the menus that show them (`Cx::shortcut`).
    pub fn bind_keys<S: 'static>(
        table: Shortcuts<S>,
        lens: Lens<S, R>,
        back_id: &str,
        forward_id: &str,
    ) -> Shortcuts<S> {
        table
            .bind("mod+[", back_id, move |s, _| {
                lens(s).back();
            })
            .bind("mod+]", forward_id, move |s, _| {
                lens(s).forward();
            })
    }
}

impl<S: 'static> Link<S> {
    /// A link to `url` through `router`: a press shows the app's screen of it, or opens an
    /// address of somewhere else in the browser, which the link marks as external. `lens` finds
    /// the router in the state when the link is pressed.
    pub fn to<R: Route>(
        self,
        router: &Router<R>,
        url: impl Into<String>,
        lens: Lens<S, R>,
    ) -> Self {
        let url = url.into();
        let external = router.path_of(&url).is_none();
        self.external(external).on_press(move |s, a| {
            lens(s).follow(&url, a);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Page {
        Home,
        Doc(String),
    }

    impl Route for Page {
        fn parse(path: &str) -> Option<Page> {
            let path = path.split(['?', '#']).next()?;
            match path {
                "/" => Some(Page::Home),
                p => Some(Page::Doc(p.strip_prefix("/docs/")?.to_string())),
            }
        }
        fn format(&self) -> String {
            match self {
                Page::Home => "/".into(),
                Page::Doc(d) => format!("/docs/{d}"),
            }
        }
    }

    fn doc(d: &str) -> Page {
        Page::Doc(d.into())
    }

    #[test]
    fn the_history_goes_back_and_forward_and_a_push_drops_what_was_forward() {
        let mut r = Router::new(Page::Home);
        assert!(!r.can_back() && !r.back());
        assert!(r.push(doc("a")));
        assert!(!r.push(doc("a")));
        r.push(doc("b"));
        assert!(r.back());
        assert_eq!(r.current(), &doc("a"));
        assert!(r.can_forward());
        r.push(doc("c"));
        assert!(!r.can_forward());
        assert_eq!(r.history(), (&[Page::Home, doc("a"), doc("c")][..], 2));
        r.replace(doc("d"));
        assert!(r.back() && r.forward());
        assert_eq!(r.current(), &doc("d"));
    }

    #[test]
    fn addresses_of_the_app_are_screens_and_others_are_external() {
        let r = Router::new(Page::Home)
            .scheme("notes")
            .base("https://notes.app/");
        assert_eq!(r.target("/docs/x"), RouteTarget::Route(doc("x")));
        assert_eq!(r.target("notes://docs/x"), RouteTarget::Route(doc("x")));
        assert_eq!(r.target("notes:/docs/x"), RouteTarget::Route(doc("x")));
        assert_eq!(r.target("notes://"), RouteTarget::Route(Page::Home));
        assert_eq!(
            r.target("https://notes.app/docs/x?q=1"),
            RouteTarget::Route(doc("x"))
        );
        assert_eq!(
            r.target("https://notes.app"),
            RouteTarget::Route(Page::Home)
        );
        assert_eq!(r.target("/nope"), RouteTarget::Unknown("/nope".into()));
        for url in [
            "https://notes.apple.com/docs/x",
            "//evil.example/docs/x",
            "mailto:a@b.c",
            "notesy://docs/x",
        ] {
            assert_eq!(r.target(url), RouteTarget::External(url.into()), "{url}");
        }
        assert_eq!(r.deep_link(&doc("x")).as_deref(), Some("notes://docs/x"));
        assert_eq!(r.href(&doc("x")), "/docs/x");
        assert_eq!(
            Router::new(Page::Home).target("notes://docs/x"),
            RouteTarget::External("notes://docs/x".into())
        );
    }
}
