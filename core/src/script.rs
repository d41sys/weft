//! Scripts: a line-based language that drives a `Runtime` the way a person would, and checks
//! what the person would see. One command per line; a line whose first character (after
//! spaces) is `#` is a comment, and so is a blank one.
//!
//! ```text
//! size 640 420              # the logical size of the window (again: the window is resized)
//! scale 2                   # the display scale (the window moved to another screen, or the
//!                           # system's scale changed); the logical size stays
//! dark on                   # the system appearance: on | off
//! scheme dark               # the app's own choice: light | dark | system (follow the system)
//! reduced on                # the system's reduced motion: on | off
//! accent #7c3aed            # the accent colour the person chose in the system (`off`: none)
//! contrast on               # the system's increased contrast: on | off
//! transparency on           # the system's reduced transparency: on | off
//! text-scale 1.5            # the system's text size, 1 for the usual (0.5 to 3)
//! wide-color on             # the screen shows Display P3: on | off (pictures of the window are
//!                           # drawn in Display P3, and its PNG says so)
//! locale vi-VN,en           # the languages the system prefers, most wanted first, as the host
//!                           # tells the window (`none`: the system says nothing): the window's
//!                           # words come from the catalogs of the first it has one for, and
//!                           # numbers, dates and lists are written as the first does
//! language ar               # the languages the app chose over the system's, as above
//!                           # (`system`: follow the system again)
//! theme-file look.theme     # the tokens and values of a theme file are applied (`Runtime::
//!                           # set_theme_source`); a file with an error fails the line
//! budget 16                 # from here on, a frame that takes more than 16 ms fails the line
//!                           # of the step after which it was found (`budget off` ends it): a
//!                           # frame is the work between two frames drawn, input and the clock
//!                           # included; it is the one command that reads the wall clock
//! press switch              # run the on_press of the element with this key
//! press-at 320 200          # the primary button goes down and up at a point
//! secondary-press-at 320 200 # a secondary click at a point (the right button): the context menu
//!                           # of the element there, or of a text field; `key ContextMenu` and
//!                           # `key F10 shift` ask the focused element for its menu
//! move 10 10                # the pointer moves
//! hover save                # the pointer moves to the middle of the element with this key (a
//!                           # menu item opens its submenu after the pointer has rested: `tick`)
//! down 10 10                # the primary button goes down
//! up 10 10                  # ... and up
//! drag 10 10 200 80         # the button goes down at the first point, the pointer moves to the
//!                           # second and the button goes up: selects text between them
//! wheel 10 10 0 -40         # the wheel at a point: dx dy (a negative dy scrolls down)
//! scroll chat 120           # the scroll view with this key goes 120 px further down (dy, then
//!                           # optionally dx; negative goes back), as the keys and bars do
//! scroll-to-end chat        # the scroll view with this key goes to its end
//! press-with row-3 shift    # `press` as a click with these keys held: shift cmd alt ctrl
//!                           # (a table's rows take Shift for a range and cmd for one more)
//! keys apple                # the keys follow Apple's habits (`apple`) or the others' (`pc`, the
//!                           # default of a script): Enter renames and Option opens a whole
//!                           # branch on Apple systems, F2 and `*` elsewhere
//! key Tab                   # a key, with any of: shift cmd alt ctrl
//! key a cmd shift
//! type Hello there          # the rest of the line goes into the focused field as typed text,
//!                           # or, with none, is a key event for each character
//! focus switch              # give the focus to the element with this key
//! dblclick 40 60            # two clicks in a row (a word is selected); tripleclick: three
//! shift-click 90 60         # a click with Shift held (grows a field's selection)
//! click-letter 3 left       # a click on the left (or `right`) part of the letter at this place
//!                           # (UTF-16 units) of the text of the focused field, wherever the line
//!                           # draws it: on either text engine, with Arabic and Latin mixed
//! paste some text           # puts the text into the focused field, as a paste does (or into
//!                           # the element around the focus that takes a paste)
//! paste-html <p>Hi</p>      # the clipboard holds only this HTML, and it is pasted: a field takes
//!                           # its text
//! select-all                # selects all the text of the focused field; with none, all the
//!                           # selectable text in the scroll view that has the focus, or the window
//! copy                      # Cmd+C's copy of the selection of text outside fields
//! copy-markdown             # ... as Markdown: the source of the blocks it covers
//! find café                 # searches the selectable text for the rest of the line, folding
//!                           # case, accents and width (`FindOptions::default`): the matches are
//!                           # drawn and the first is brought to the middle of its view
//! find-next                 # the next match becomes the current one (`find-prev`: the one
//!                           # before); `find-clear` ends the search
//! expect-match-count 12     # the search has this many matches (a number)
//! expect-match-current 3    # the current match is the third, counted from 1 (0: none)
//! ime-preedit tie           # the input method composes this text (replacing the selection)
//! ime-commit tiếng          # ... and commits this text; ime-cancel drops the composition
//! ime-marked "tiế" 3 0      # the input method marks this text (in double quotes when it has
//!                           # spaces) with its caret at 3 and 0 long, in UTF-16 units of the text;
//!                           # two more numbers, `5 2`, are the place in the document of what the
//!                           # text replaces, from 5 and 2 long, in UTF-16 units, letters that are
//!                           # already typed included
//! ime-insert "tiếng " 0 4   # the input method puts this text in, in the place of what it marked,
//!                           # or, with two numbers, of that place of the document
//! ime-unmark                # it takes the marking away and keeps the marked text as it is
//! tick 500                  # the clock moves 500 ms in steps of 16 ms, then a frame
//! settle                    # the clock moves in steps of 16 ms until nothing is moving (but motion
//!                           # that repeats for ever); it also waits for pictures to be decoded
//! expect switch checked = true
//! expect title text contains weft
//! expect card w > 300
//! expect chat scroll_y = 120
//! expect chat at_end = true
//! a11y on                   # an assistive tool is attached: the tree for it is built from now
//!                           # on (`a11y off` detaches it)
//! expect-a11y save role = button
//! expect-a11y save states contains disabled
//! a11y out.json             # the tree the tool has, written to a file
//! speller en: the cat sat | vi: xin chào   # the runtime checks spelling with these words: a list
//!                           # for each language, the lists divided by `|` (`speller off` removes it)
//! expect-misspelled bio teh # the field with this key has a word marked as misspelled: `teh`
//! expect-clean bio          # ... and has none (the word the caret is in is not marked)
//! expect-not-misspelled bio teh   # ... and has no marked `teh`
//! expect-suggestion bio teh the   # the checker suggests `the` for the marked word `teh`
//! replace-word bio teh the  # puts `the` in the place of the marked word `teh`, as one change
//! expect-clipboard Hello    # what Act::copy put on the (in-memory) clipboard; `\n`, `\t` and
//!                           # `\\` in the text stand for a new line, a tab and a backslash
//! expect-clipboard-image 2000 1500   # what a copy put on the clipboard is a picture this size
//! pinch 200 150 1.5         # a pinch at that place that grows by that factor (`0.5` is a
//!                           # pinch in), from its first finger down to its last up; fails when no
//!                           # `picture_view` or `on_gesture` element is there
//! rotate 200 150 30         # a rotation by that many degrees, clockwise
//! smart-zoom 200 150        # the two-finger double tap of a Mac's trackpad
//! expect-clipboard-html <ul>  # the HTML that a copy put on the clipboard has this in it
//! expect-missing dialog     # no element has this key
//! expect-idle               # nothing asks for a frame: nothing changed and nothing moves, so a
//!                           # window draws none and sets no timer; `expect-busy` is the reverse
//! drop-hover 40 60 a.png b.txt   # files are dragged over the window, the pointer at 40 60 (call
//!                           # again to move it; `drop-leave` cancels the drag)
//! drop 40 60 a.png          # the files are let go there; fails when no `on_drop` element that
//!                           # takes them is there
//! drop-text 40 60 Hello     # text (`drop-url`, `drop-picture 40 60 photo.png`, a picture file, or none for a small one made here)
//!                           # let go there; the `drop-hover-` forms (`drop-hover-text`, ...) only
//!                           # drag it over
//! expect-drag-out file a.png   # the last press on a `draggable_file` element that moved took this
//!                           # file out of the window; `image` (and a name) for `draggable_image`,
//!                           # `none` that nothing went out
//! expect-file-action reveal /tmp/a.png   # `Act::reveal_in_file_manager` (`open-folder`,
//!                           # `preview`) was asked for this path; the system does not show it
//! expect-panel open avatar  # a file panel (`open` or `save`) was asked for with this tag and
//!                           # waits; the tag is optional
//! panel-pick /tmp/a.png     # the person chooses these files in the oldest panel that waits
//!                           # (a save panel takes the first); `panel-cancel` cancels it
//! expect-opened https://example.com   # `Act::open_url` was asked to open this link; the system
//!                           # does not open it in a script
//! expect-looked-up word     # `Act::look_up` was asked for this text: the dictionary does not
//!                           # open in a script
//! expect-shared "a note"   # `Act::share` was asked to share this text: the share sheet of a
//!                           # phone does not open in a script
//! menu "File/New Note"      # chooses an item of the menu bar, by the titles on the way to it
//!                           # (`Edit/Copy` goes to the field in focus); fails when there is none,
//!                           # or it is disabled
//! expect-menu "View/Grid" checked   # `enabled`, `disabled`, `checked`, `unchecked` or `missing`
//! expect-menu-chord "File/New Note" ⌘N   # the chord the item shows
//! expect-notification mail-1 "New mail"   # `Act::notify` posted this id, still shown (the title
//!                           # is optional); `expect-no-notification mail-1` is the reverse
//! click-notification mail-1 # the person clicks it: `on_notification` hears it, and it goes;
//!                           # `notification-button id button`, `notification-reply id text` and
//!                           # `notification-dismiss id` are the other answers
//! notification-permission denied   # what the person allowed: `granted`, `denied`,
//!                           # `undetermined` or `unsupported`; a refused app posts nothing
//! expect-badge 3            # the last badge asked for (`none` for none): it works whatever the
//!                           # permission for notifications is
//! media-clip 1.5 192x108 8 captions   # what every video of the script's stand-in player is: its
//!                           # length in seconds, size and frames per second (`captions` gives it an
//!                           # English track); it plays on the script's clock
//! media-permission denied   # what the person has allowed of the microphone (`granted`, `denied`,
//!                           # `undetermined`, `unsupported`); `media-answer granted` is what they
//!                           # say when asked; `media-level 0.7` is how loud it hears
//! expect-media video-play   # the stand-in player was asked this (`open-video`, `video-seek`,
//!                           # `audio-play`, `record`..); `expect-no-media video-play` is the reverse
//! credential-set svc acct "p w"   # `Act::credential_set` into the in-memory store of a script;
//!                           # `credential-get` and `credential-delete` the same, answers to
//!                           # `on_credential`; `credential-lock on` makes every call end locked
//! expect-credential svc acct "p w"   # the store holds this (`missing`: nothing)
//! launch-url notes:new      # the system hands the application a link, `launch-file a.txt` a
//!                           # file: `on_open` hears it
//! close-window              # the person closes the window: `on_close_request` may keep it open;
//!                           # `expect-window open` (or `closed`) says which it is
//! quit logout               # the system asks the application to quit, for `user`, `logout`,
//!                           # `shutdown` or `restart`: `on_quit` may refuse; `expect-quit yes`
//! power sleep               # the machine sleeps (`wake`): `on_power` hears it
//! window-zoom               # `Act::toggle_zoom`; also `window-minimise`, `window-center`,
//!                           # `window-full-screen on`; `expect-mode zoomed on` (or
//!                           # `full-screen`, `minimised`) reads what the window is
//! titlebar-drag 40 12       # a press there moves the window (an `El::titlebar` with nothing
//!                           # that takes the press inside); `titlebar-double-click` zooms it;
//!                           # `expect-titlebar 40 12 yes` (or `no`) only asks
//! expect-inset 78 28        # `Cx::titlebar_inset`: the leading room the window's buttons take,
//!                           # and the title bar's height
//! insets 47 0 34 0          # a phone's safe area, top left bottom right, logical px
//!                           # (`Cx::safe_area`); `keyboard 291` the soft keyboard's height
//!                           # (`Cx::keyboard`); `keyboard 0` hides it
//! back                      # the back button of a phone: an open menu or dialog closes, else
//!                           # `on_back` decides; `back handled` (or `unhandled`) says which
//! forward                   # the mouse's forward button: `on_forward` decides;
//!                           # `forward handled` (or `unhandled`) says which
//! dock "New Window"         # chooses an item of the Dock menu; `expect-dock "New Window" present`
//!                           # (or `missing`)
//! launch-at-login on        # `Act::set_launch_at_login`; `expect-launch-at-login on`
//! shot out.png              # the picture, written to a file
//! strip out.png 4 150 2     # a 4-frame filmstrip sampled every 150 ms in 2 columns
//! tree out.json             # the elements, written to a file
//! snapshot hello-light      # compared with the golden picture and tree
//! ```
//!
//! `expect <key> <field> <op> <value>`: `field` is one of `text label role checked focused hovered
//! disabled x y w h`, for an overlay `overlay` (a flag) and `side` (the side of its anchor it is
//! on: `bottom top right left`; text), for an element with `on_drop` `drop_over` (a flag: a drag it takes
//! is over it) and `drop_rejected` (a flag: a drag it refuses is), for a `path` `trim_start trim_end` (numbers: how much of its line is drawn now), for a `picture_view` `zoom` (a number: 1 is the fit) and `pan_x pan_y`
//! (how far its picture is from the middle), `tooltip` (the text the element shows after a wait), or, for a scroll view, `scroll_x scroll_y max_x max_y` (the offset and how
//! far it can go) and `at_end` (a flag), or, for a text field, `value placeholder preedit`
//! (text), `selection` (the two positions it is between, as `2,5`), `caret` (a number: where it
//! is) and `read_only multiline masked` (flags); positions count graphemes. A masked field has
//! no `value` in the tree, only its `length` (a number). `op` is `=`, `!=`, `<`, `>`
//! (numbers only) or `contains` (text only).
//! The value is the rest of the line; put it in double quotes to keep spaces at its ends. A
//! missing text or label reads as the empty string, a missing flag as `false`. A number
//! equals another when they differ by less than 0.005.
//!
//! `expect-a11y <key> <field> <op> <value>` reads the node the tool has for the element with
//! this key (it needs `a11y on`): `field` is `role` (the tool's names, as `text-input`),
//! `name`, `value`, `description`, `states` (any of `checked unchecked mixed expanded collapsed
//! disabled focused hidden multiline read-only selected busy current invalid modal required
//! vertical`;
//! with `contains` it asks whether one is there, with `=` it is the whole list in alphabetical
//! order, joined by commas), `actions` (a list the same way, with `increment` and `decrement`
//! for what has `on_adjust`, `custom-action` for what has `a11y_action`), `custom_actions` (their
//! names), `controls`, `labelled_by` and `described_by` (the keys of the elements pointed at),
//! `role_description`, `popup` (`menu`, `listbox`, `tree`, `grid`, `dialog`), `autocomplete`
//! (`inline`, `list`, `both`), or `set_size`, `position` (counted from 1), `level` (of a heading),
//! `now min max step` (the
//! range of a slider or a progress bar), `x y w h` (numbers). Elements that are only
//! structure have no node of their own, and so can be found only when they have a key.
//!
//! `snapshot <name>` writes `<name>.png` and `<name>.tree` in `Options::snapshots` when
//! `Options::update` is set (the command line sets it with `WEFT_UPDATE_SNAPSHOTS=1`);
//! otherwise it compares with them. The tree is stored one element to a line, with numbers
//! rounded to hundredths of a pixel and what says nothing left out (see `tree_text`), and
//! must be equal. A golden tree written as `<name>.json` (the whole tree as JSON) is still read
//! when there is no `<name>.tree`, and an update replaces it; an update leaves a golden picture
//! alone when the new one has exactly its pixels. The picture must have the same
//! size and at most [`PICTURE_TOLERANCE`] of its pixels may differ by more than
//! [`CHANNEL_TOLERANCE`] in any channel. A picture that does not match is written next to its
//! golden as `<name>.actual.png`, and a tree as `<name>.actual.tree`.
//!
//! Text is not set the same by the two text engines (CoreText, and the portable one on the font
//! it bundles), so a line that says where something is may need two values: begin it with
//! `coretext:` or `portable:` and it runs on that engine only.
//!
//! The whole script is read before anything runs, so a typo on the last line stops it before
//! the first. A failing line stops the run with an error that prints as `file:line: message`.
//! Nothing in a script reads the wall clock: `tick` and `settle` move the runtime's clock
//! (`Runtime::advance`) by themselves. What a press sets moving keeps moving, so a script
//! `settle`s (or `tick`s) after a press before it expects a place or a colour or takes a
//! snapshot; `settle` fails when motion has not ended after [`SETTLE_LIMIT_MS`] of that time.
//! A motion that repeats for ever (`Repeat::Forever`, a dot that breathes) never ends and does
//! not count: `settle` leaves it going, and what follows sees it where the clock has taken it,
//! the same on every run. A script that wants it at a given moment `tick`s to it.
//! `settle` also builds the rows of long lists that wait their turn, so what a script looks at
//! after it is whole.

use std::collections::HashMap;
use std::fmt;
use std::io::Cursor;
use std::ops::Range;
use std::path::{Path, PathBuf};

use serde_json::Value;
use weft_gfx::{OutputSpace, RgbaImage, encode_png};

use weft_platform::Dragged;

use crate::{
    FileAction, GestureEvent, GesturePhase, KeyEvent, Mods, Runtime, SchemeChoice, tree_text,
};

mod film;
mod shell_steps;
pub mod strip;

pub use strip::StripSpec;

/// The share of a picture's pixels that may differ from the golden.
pub const PICTURE_TOLERANCE: f64 = 0.005;

/// A pixel differs when any channel is further than this from the golden's.
pub const CHANNEL_TOLERANCE: u8 = 8;

/// Longest step of the clock `tick` and `settle` take, in milliseconds.
const TICK_STEP_MS: u32 = 16;

/// What a command for an input method says when no field can be changed.
const NO_FIELD: &str = "no text field that can be changed has the focus";

/// What a command that reads the accessibility tree says when none is built.
const NO_TOOL: &str = "no assistive tool is attached: write `a11y on` first";

/// How much simulated time `settle` waits for motion to end, in milliseconds.
pub const SETTLE_LIMIT_MS: u32 = 10_000;

/// How a script runs.
#[derive(Clone, Debug)]
pub struct Options {
    /// What errors call the script: usually its path.
    pub name: String,
    /// Where `snapshot` keeps its goldens.
    pub snapshots: PathBuf,
    /// `snapshot` writes the goldens instead of comparing with them.
    pub update: bool,
    /// Pictures are drawn and compared. Off on a machine with no GPU: `shot` is skipped and
    /// `snapshot` compares the tree alone. `Report::pictures_skipped` counts what was skipped.
    pub pictures: bool,
    /// The goldens were made with the bundled font alone (see `from_env`): `snapshot` is an error
    /// when other fonts are in use, since the text would not match whatever the code does.
    pub goldens_need_bundled_font: bool,
    /// Where the film of the script goes (see the module `film`): a picture of the window after
    /// each step, as a folder of PNG files, or, when the name ends in `.png` or `.apng`, as one
    /// animated picture. Needs `pictures`.
    pub film: Option<PathBuf>,
}

impl Options {
    /// Compare with goldens in `snapshots`, pictures on.
    pub fn new(name: impl Into<String>, snapshots: impl Into<PathBuf>) -> Options {
        Options {
            name: name.into(),
            snapshots: snapshots.into(),
            update: false,
            pictures: true,
            goldens_need_bundled_font: false,
            film: None,
        }
    }

    /// As `new`, then `WEFT_UPDATE_SNAPSHOTS=1` turns on `update` and a set `WEFT_NO_GPU` turns
    /// off `pictures`.
    ///
    /// The goldens in `snapshots` were made with CoreText. The portable text engine does not set
    /// text the same, and the fonts of a system differ from one to the next, so its trees are kept
    /// in `portable` below `snapshots`, made with the bundled font alone (`WEFT_FONTS=bundled`;
    /// without it `snapshot` is an error). It keeps no pictures: pixels depend on the GPU and its
    /// driver as much as on the text.
    pub fn from_env(name: impl Into<String>, snapshots: impl Into<PathBuf>) -> Options {
        let mut o = Options::new(name, snapshots);
        o.update = weft_base::dev::var("WEFT_UPDATE_SNAPSHOTS").is_some_and(|v| v == "1");
        o.pictures = weft_base::dev::var_os("WEFT_NO_GPU").is_none();
        if weft_text::ENGINE != "coretext" {
            o.snapshots.push("portable");
            o.pictures = false;
            o.goldens_need_bundled_font = true;
        }
        o
    }
}

/// What a script that ran to its end did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Commands run (blank lines and comments are not commands).
    pub commands: usize,
    /// Snapshots compared with their goldens.
    pub compared: usize,
    /// Snapshots written as goldens.
    pub written: usize,
    /// Pictures not drawn or compared because `Options::pictures` is off.
    pub pictures_skipped: usize,
}

/// A script that did not run to its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
    /// Path or label of the script file that failed.
    pub file: String,
    /// Counted from 1.
    pub line: usize,
    /// Description of the error.
    pub message: String,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl std::error::Error for ScriptError {}

type CustomHandler<'a, S> = Box<dyn FnMut(&mut Runtime<S>, &[&str]) -> Result<(), String> + 'a>;

/// Registry of application-defined script commands executed by [`run_with`].
///
/// Only verbs explicitly registered here are accepted alongside built-in verbs during parse-time
/// validation, so unknown verbs and typos still fail before any command executes. Built-in verbs
/// always take precedence over custom verbs.
pub struct CustomCommands<'a, S> {
    handlers: HashMap<&'static str, CustomHandler<'a, S>>,
}

impl<S> Default for CustomCommands<'_, S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> fmt::Debug for CustomCommands<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut verbs: Vec<&str> = self.handlers.keys().copied().collect();
        verbs.sort_unstable();
        f.debug_struct("CustomCommands")
            .field("verbs", &verbs)
            .finish()
    }
}

impl<'a, S> CustomCommands<'a, S> {
    /// Creates an empty custom command registry.
    pub fn new() -> Self {
        Self {
            handlers: HashMap::new(),
        }
    }

    /// Registers a handler for `verb`. Replacing an already-registered verb overwrites its
    /// previous handler.
    pub fn register(
        &mut self,
        verb: &'static str,
        handler: impl FnMut(&mut Runtime<S>, &[&str]) -> Result<(), String> + 'a,
    ) -> &mut Self {
        self.handlers.insert(verb, Box::new(handler));
        self
    }

    /// Returns whether `verb` has been registered.
    pub fn contains(&self, verb: &str) -> bool {
        self.handlers.contains_key(verb)
    }

    /// Returns the number of registered custom verbs.
    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    /// Returns `true` when no custom verbs are registered.
    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    fn call(&mut self, verb: &str, rt: &mut Runtime<S>, args: &[&str]) -> Result<(), String> {
        let handler = self
            .handlers
            .get_mut(verb)
            .ok_or_else(|| format!("unknown command `{verb}`"))?;
        handler(rt, args)
    }
}

fn parse_commands<'a>(
    source: &'a str,
    file: &str,
    has_custom: impl Fn(&str) -> bool,
) -> Result<Vec<(usize, Cmd, &'a str)>, ScriptError> {
    let mut commands = Vec::new();
    for (i, text) in source.lines().enumerate() {
        let (mine, text) = for_engine(text);
        match parse_line_with(text, &has_custom) {
            Ok(Some(c)) if mine => commands.push((i + 1, c, text.trim())),
            Ok(_) => {}
            Err(message) => {
                return Err(ScriptError {
                    file: file.to_string(),
                    line: i + 1,
                    message,
                });
            }
        }
    }
    Ok(commands)
}

/// Runs the script against the runtime. Stops at the first line that fails.
pub fn run<S: 'static>(
    rt: &mut Runtime<S>,
    source: &str,
    opts: &Options,
) -> Result<Report, ScriptError> {
    run_core(&mut rt.core, source, opts)
}

/// Runs the script against the runtime with explicitly registered [`CustomCommands`].
///
/// Parse-time validation accepts built-in verbs and verbs present in `custom`; any other verb
/// fails before the first command executes. Stops at the first line that fails.
pub fn run_with<S: 'static>(
    rt: &mut Runtime<S>,
    source: &str,
    opts: &Options,
    custom: &mut CustomCommands<'_, S>,
) -> Result<Report, ScriptError> {
    let fail = |line: usize, message: String| ScriptError {
        file: opts.name.clone(),
        line,
        message,
    };
    let commands = parse_commands(source, &opts.name, |verb| custom.contains(verb))?;
    let last = commands.last().map_or(1, |c| c.0);
    let mut film = match &opts.film {
        Some(target) => Some(
            film::Film::open(target, commands.len(), opts.pictures)
                .map_err(|m| fail(commands.first().map_or(1, |c| c.0), m))?,
        ),
        None => None,
    };
    let mut report = Report::default();
    for (n, (line, cmd, text)) in commands.into_iter().enumerate() {
        match &cmd {
            Cmd::Custom { verb, args } => {
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                custom.call(verb, rt, &refs).map_err(|m| fail(line, m))?;
            }
            _ => execute(&mut rt.core, &cmd, opts, &mut report).map_err(|m| fail(line, m))?,
        }
        report.commands += 1;
        if let Some(over) = rt.core.take_over_budget() {
            return Err(fail(line, over.to_string()));
        }
        if let Some(film) = film.as_mut() {
            film.shoot(&mut rt.core, n, text)
                .map_err(|m| fail(line, m))?;
        }
    }
    if let Some(film) = film {
        film.finish().map_err(|m| fail(last, m))?;
    }
    Ok(report)
}

/// Non-generic entry point used by [`run`].
pub fn run_core(
    rt: &mut crate::RuntimeCore,
    source: &str,
    opts: &Options,
) -> Result<Report, ScriptError> {
    let fail = |line: usize, message: String| ScriptError {
        file: opts.name.clone(),
        line,
        message,
    };
    let commands = parse_commands(source, &opts.name, |_| false)?;
    let last = commands.last().map_or(1, |c| c.0);
    let mut film = match &opts.film {
        Some(target) => Some(
            film::Film::open(target, commands.len(), opts.pictures)
                .map_err(|m| fail(commands.first().map_or(1, |c| c.0), m))?,
        ),
        None => None,
    };
    let mut report = Report::default();
    for (n, (line, cmd, text)) in commands.into_iter().enumerate() {
        execute(rt, &cmd, opts, &mut report).map_err(|m| fail(line, m))?;
        report.commands += 1;
        if let Some(over) = rt.take_over_budget() {
            return Err(fail(line, over.to_string()));
        }
        if let Some(film) = film.as_mut() {
            film.shoot(rt, n, text).map_err(|m| fail(line, m))?;
        }
    }
    if let Some(film) = film {
        film.finish().map_err(|m| fail(last, m))?;
    }
    Ok(report)
}

// ---- Parsing ----

/// Whether a line is for the text engine in use, and the line without what says so: a line may
/// begin with `coretext:` or `portable:` to run on that engine only. Both are read, so that a
/// typo on a line for the other engine is found all the same.
fn for_engine(line: &str) -> (bool, &str) {
    let trimmed = line.trim_start();
    for (tag, engine) in [("coretext:", "coretext"), ("portable:", "portable")] {
        if let Some(rest) = trimmed.strip_prefix(tag) {
            return (weft_text::ENGINE == engine, rest);
        }
    }
    (true, line)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Text,
    Label,
    Url,
    Checked,
    Focused,
    Hovered,
    Disabled,
    X,
    Y,
    W,
    H,
    ScrollX,
    ScrollY,
    MaxX,
    MaxY,
    AtEnd,
    Value,
    Placeholder,
    Preedit,
    Selection,
    Caret,
    ReadOnly,
    Multiline,
    Masked,
    Length,
    Role,
    Side,
    Tooltip,
    Overlay,
    DropOver,
    DropRejected,
    Zoom,
    PanX,
    PanY,
    TrimStart,
    TrimEnd,
}

impl Field {
    fn parse(s: &str) -> Option<Field> {
        Some(match s {
            "text" => Field::Text,
            "label" => Field::Label,
            "url" => Field::Url,
            "checked" => Field::Checked,
            "focused" => Field::Focused,
            "hovered" => Field::Hovered,
            "disabled" => Field::Disabled,
            "x" => Field::X,
            "y" => Field::Y,
            "w" => Field::W,
            "h" => Field::H,
            "scroll_x" => Field::ScrollX,
            "scroll_y" => Field::ScrollY,
            "max_x" => Field::MaxX,
            "max_y" => Field::MaxY,
            "at_end" => Field::AtEnd,
            "value" => Field::Value,
            "placeholder" => Field::Placeholder,
            "preedit" => Field::Preedit,
            "selection" => Field::Selection,
            "caret" => Field::Caret,
            "read_only" => Field::ReadOnly,
            "multiline" => Field::Multiline,
            "masked" => Field::Masked,
            "length" => Field::Length,
            "role" => Field::Role,
            "side" => Field::Side,
            "tooltip" => Field::Tooltip,
            "overlay" => Field::Overlay,
            "drop_over" => Field::DropOver,
            "drop_rejected" => Field::DropRejected,
            "zoom" => Field::Zoom,
            "pan_x" => Field::PanX,
            "pan_y" => Field::PanY,
            "trim_start" => Field::TrimStart,
            "trim_end" => Field::TrimEnd,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Lt,
    Gt,
    Contains,
}

impl Op {
    fn as_str(self) -> &'static str {
        match self {
            Op::Eq => "=",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Gt => ">",
            Op::Contains => "contains",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Want {
    Text(String),
    Bool(bool),
    Num(f32),
}

/// What `expect-menu` asks of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuState {
    Enabled,
    Disabled,
    Checked,
    Unchecked,
    Missing,
}

impl fmt::Display for MenuState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MenuState::Enabled => "enabled",
            MenuState::Disabled => "disabled",
            MenuState::Checked => "checked",
            MenuState::Unchecked => "unchecked",
            MenuState::Missing => "missing",
        })
    }
}

/// The titles on the way to a menu item, from `File/New Note`.
fn menu_path(path: &str) -> Vec<String> {
    path.split('/').map(|t| t.trim().to_string()).collect()
}

#[derive(Clone, Debug, PartialEq)]
enum Cmd {
    Size(f32, f32),
    Scale(f32),
    Idle(bool),
    Dark(bool),
    Scheme(SchemeChoice),
    Reduced(bool),
    Accent(Option<[u8; 3]>),
    Contrast(bool),
    Transparency(bool),
    TextScale(f32),
    WideColor(bool),
    Locale(Vec<String>),
    Language(Option<Vec<String>>),
    ThemeFile(PathBuf),
    Budget(Option<f64>),
    Press(String),
    PressWith(String, Mods),
    Keys(bool),
    PressAt(f32, f32),
    SecondaryPressAt(f32, f32),
    Hover(String),
    Move(f32, f32),
    Down(f32, f32),
    Up(f32, f32),
    Drag(f32, f32, f32, f32),
    Wheel(f32, f32, f32, f32),
    Pinch(f32, f32, f32),
    Rotate(f32, f32, f32),
    SmartZoom(f32, f32),
    ExpectClipboardImage(u32, u32),
    Scroll(String, f32, f32),
    ScrollToEnd(String),
    Key(KeyEvent),
    Type(String),
    DoubleClick(f32, f32),
    ClickLetter(usize, bool),
    TripleClick(f32, f32),
    ShiftClick(f32, f32),
    ImePreedit(String),
    ImeCommit(String),
    ImeCancel,
    ImeMarked {
        text: String,
        selected: Range<usize>,
        replace: Option<Range<usize>>,
    },
    ImeInsert {
        text: String,
        replace: Option<Range<usize>>,
    },
    ImeUnmark,
    Paste(String),
    PasteHtml(String),
    SelectAll,
    Find(String),
    FindStep(bool),
    FindClear,
    MatchCount(usize),
    MatchCurrent(usize),
    Copy,
    CopyMarkdown,
    Focus(String),
    Tick(u32),
    Settle,
    Expect {
        key: String,
        field: Field,
        op: Op,
        want: Want,
    },
    A11y(bool),
    A11yDump(PathBuf),
    ExpectA11y {
        key: String,
        field: String,
        op: String,
        want: String,
    },
    ExpectClipboard(String),
    ExpectClipboardHtml(String),
    ExpectMissing(String),
    DropHover(f32, f32, Dragged),
    DropLeave,
    Drop(f32, f32, Dragged),
    ExpectDragOut(String, Option<String>),
    ExpectFileAction(FileAction, PathBuf),
    ExpectPanel(String, Option<String>),
    PanelPick(Vec<PathBuf>),
    ExpectOpened(String),
    ExpectShared(String),
    ExpectLookedUp(String),
    Menu(Vec<String>),
    ExpectMenu(Vec<String>, MenuState),
    ExpectMenuChord(Vec<String>, String),
    /// A step for the system around the window.
    Shell(shell_steps::Step),
    Speller(Option<Vec<(String, Vec<String>)>>),
    ExpectMisspelled {
        key: String,
        word: String,
    },
    ExpectClean(String),
    ExpectNotMisspelled {
        key: String,
        word: String,
    },
    ExpectSuggestion {
        key: String,
        word: String,
        suggestion: String,
    },
    ReplaceWord {
        key: String,
        word: String,
        text: String,
    },
    Shot(PathBuf),
    Strip {
        path: PathBuf,
        spec: StripSpec,
    },
    Tree(PathBuf),
    Snapshot(String),
    Custom {
        verb: String,
        args: Vec<String>,
    },
}

/// The words of a line, one at a time; what is left is `rest`.
struct Words<'a> {
    command: &'a str,
    rest: &'a str,
}

impl<'a> Words<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let t = self.rest.trim_start();
        if t.is_empty() {
            self.rest = t;
            return None;
        }
        let end = t.find(char::is_whitespace).unwrap_or(t.len());
        let (word, rest) = t.split_at(end);
        self.rest = rest;
        Some(word)
    }

    fn word(&mut self, what: &str) -> Result<&'a str, String> {
        self.next()
            .ok_or_else(|| format!("`{}` needs {what}", self.command))
    }

    fn num(&mut self, what: &str) -> Result<f32, String> {
        let w = self.word(what)?;
        w.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("{what} must be a number, got `{w}`"))
    }

    /// A whole number (a place in UTF-16 units).
    fn index(&mut self, what: &str) -> Result<usize, String> {
        let w = self.word(what)?;
        w.parse::<usize>()
            .map_err(|_| format!("{what} must be a whole number, got `{w}`"))
    }

    /// A text that may hold spaces: a word, or what is between double quotes (`\"` is a quote,
    /// and `\n`, `\t` and `\\` are as in `expect-clipboard`).
    fn text(&mut self, what: &str) -> Result<String, String> {
        let t = self.rest.trim_start();
        let Some(inner) = t.strip_prefix('"') else {
            return Ok(unescape(self.word(what)?));
        };
        let mut end = None;
        let mut chars = inner.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            return Err(format!(
                "`{}` has a text with no closing quote",
                self.command
            ));
        };
        self.rest = &inner[end + 1..];
        Ok(unescape(&inner[..end].replace("\\\"", "\"")))
    }

    /// An optional place `start length`, as a range.
    fn place(&mut self, what: &str) -> Result<Option<Range<usize>>, String> {
        if self.rest.trim().is_empty() {
            return Ok(None);
        }
        let start = self.index(what)?;
        let len = self.index("a length")?;
        Ok(Some(start..start.saturating_add(len)))
    }

    fn end(&mut self) -> Result<(), String> {
        match self.next() {
            None => Ok(()),
            Some(extra) => Err(format!(
                "`{}` has more than it takes: `{extra}`",
                self.command
            )),
        }
    }
}

/// `on` or `off`, the word of a switch command.
fn on_off(w: &mut Words, command: &str) -> Result<bool, String> {
    match w.word("`on` or `off`")? {
        "on" => Ok(true),
        "off" => Ok(false),
        other => Err(format!("`{command}` wants `on` or `off`, got `{other}`")),
    }
}

/// The text a command takes as the rest of its line, after one separator, spaces and all.
fn rest_text(rest: &str, command: &str) -> Result<String, String> {
    let text = rest.strip_prefix(char::is_whitespace).unwrap_or(rest);
    if text.is_empty() {
        return Err(format!("`{command}` needs text"));
    }
    Ok(text.to_string())
}

#[cfg(test)]
fn parse_line(line: &str) -> Result<Option<Cmd>, String> {
    parse_line_with(line, |_| false)
}

fn parse_line_with(line: &str, has_custom: impl Fn(&str) -> bool) -> Result<Option<Cmd>, String> {
    let line = line.trim_start();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let name_end = line.find(char::is_whitespace).unwrap_or(line.len());
    let (name, rest) = line.split_at(name_end);
    let mut w = Words {
        command: name,
        rest,
    };
    let cmd = match name {
        "size" => {
            let (width, height) = (w.num("a width")?, w.num("a height")?);
            w.end()?;
            if width < 1.0 || height < 1.0 {
                return Err("`size` wants a width and a height of at least 1".into());
            }
            Cmd::Size(width, height)
        }
        "scale" => {
            let scale = w.num("a scale")?;
            w.end()?;
            if scale <= 0.0 {
                return Err("`scale` wants a number above 0".into());
            }
            Cmd::Scale(scale)
        }
        "expect-idle" | "expect-busy" => {
            w.end()?;
            Cmd::Idle(name == "expect-idle")
        }
        "dark" => {
            let v = on_off(&mut w, "dark")?;
            w.end()?;
            Cmd::Dark(v)
        }
        "reduced" => {
            let v = on_off(&mut w, "reduced")?;
            w.end()?;
            Cmd::Reduced(v)
        }
        "accent" => {
            let v = w.word("a colour or `off`")?;
            let accent = if v == "off" {
                None
            } else {
                let c = crate::themefile::color(v)?;
                let byte = |x: f32| (x * 255.0).round() as u8;
                Some([byte(c.r), byte(c.g), byte(c.b)])
            };
            w.end()?;
            Cmd::Accent(accent)
        }
        "contrast" => {
            let v = on_off(&mut w, "contrast")?;
            w.end()?;
            Cmd::Contrast(v)
        }
        "transparency" => {
            let v = on_off(&mut w, "transparency")?;
            w.end()?;
            Cmd::Transparency(v)
        }
        "wide-color" => {
            let v = on_off(&mut w, "wide-color")?;
            w.end()?;
            Cmd::WideColor(v)
        }
        "locale" | "language" => {
            let v = w.word("the languages, comma separated (vi-VN,en)")?;
            w.end()?;
            let tags: Vec<String> = v
                .split(',')
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect();
            if name == "locale" {
                Cmd::Locale(if v == "none" { Vec::new() } else { tags })
            } else {
                Cmd::Language((v != "system").then_some(tags))
            }
        }
        "text-scale" => {
            let v = w.num("a scale")?;
            w.end()?;
            let (lo, hi) = weft_platform::TEXT_SCALE_RANGE;
            if !(lo..=hi).contains(&v) {
                return Err(format!(
                    "`text-scale` wants a number from {lo} to {hi}, got {v}"
                ));
            }
            Cmd::TextScale(v)
        }
        "theme-file" => {
            let file = w.word("a file name")?;
            w.end()?;
            Cmd::ThemeFile(PathBuf::from(file))
        }
        "budget" => {
            let v = w.word("milliseconds or `off`")?;
            let ms = if v == "off" {
                None
            } else {
                Some(
                    v.parse::<f64>()
                        .ok()
                        .filter(|ms| *ms > 0.0 && ms.is_finite())
                        .ok_or_else(|| {
                            format!("`budget` wants milliseconds above 0, or `off`, got `{v}`")
                        })?,
                )
            };
            w.end()?;
            Cmd::Budget(ms)
        }
        "scheme" => {
            let v = match w.word("`light`, `dark` or `system`")? {
                "light" => SchemeChoice::Light,
                "dark" => SchemeChoice::Dark,
                "system" => SchemeChoice::System,
                other => {
                    return Err(format!(
                        "`scheme` wants `light`, `dark` or `system`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Cmd::Scheme(v)
        }
        "press" => {
            let key = w.word("a key")?.to_string();
            w.end()?;
            Cmd::Press(key)
        }
        "press-with" => {
            let key = w.word("a key")?.to_string();
            let mut mods = Mods::default();
            while let Some(m) = w.next() {
                match m {
                    "shift" => mods.shift = true,
                    "cmd" => mods.cmd = true,
                    "alt" => mods.alt = true,
                    "ctrl" => mods.ctrl = true,
                    other => {
                        return Err(format!(
                            "`press-with` knows the modifiers shift, cmd, alt and ctrl, not `{other}`"
                        ));
                    }
                }
            }
            Cmd::PressWith(key, mods)
        }
        "keys" => {
            let habits = w.word("`apple` or `pc`")?;
            w.end()?;
            match habits {
                "apple" => Cmd::Keys(true),
                "pc" => Cmd::Keys(false),
                other => return Err(format!("`keys` takes `apple` or `pc`, not `{other}`")),
            }
        }
        "secondary-press-at" => {
            let (x, y) = (w.num("x")?, w.num("y")?);
            w.end()?;
            Cmd::SecondaryPressAt(x, y)
        }
        "hover" => {
            let key = w.word("a key")?.to_string();
            w.end()?;
            Cmd::Hover(key)
        }
        "press-at" | "move" | "down" | "up" => {
            let (x, y) = (w.num("x")?, w.num("y")?);
            w.end()?;
            match name {
                "press-at" => Cmd::PressAt(x, y),
                "move" => Cmd::Move(x, y),
                "down" => Cmd::Down(x, y),
                _ => Cmd::Up(x, y),
            }
        }
        "drag" => {
            let c = Cmd::Drag(w.num("x1")?, w.num("y1")?, w.num("x2")?, w.num("y2")?);
            w.end()?;
            c
        }
        "wheel" => {
            let c = Cmd::Wheel(w.num("x")?, w.num("y")?, w.num("dx")?, w.num("dy")?);
            w.end()?;
            c
        }
        "pinch" | "rotate" => {
            let (x, y, v) = (w.num("x")?, w.num("y")?, w.num("a factor or degrees")?);
            w.end()?;
            if name == "pinch" {
                Cmd::Pinch(x, y, v)
            } else {
                Cmd::Rotate(x, y, v)
            }
        }
        "smart-zoom" => {
            let c = Cmd::SmartZoom(w.num("x")?, w.num("y")?);
            w.end()?;
            c
        }
        "expect-clipboard-image" => {
            let size =
                |w: &mut Words, what: &str| -> Result<u32, String> { Ok(w.index(what)? as u32) };
            let c = Cmd::ExpectClipboardImage(size(&mut w, "a width")?, size(&mut w, "a height")?);
            w.end()?;
            c
        }
        "scroll" => {
            let key = w.word("a key")?.to_string();
            let dy = w.num("dy")?;
            let dx = if w.rest.trim().is_empty() {
                0.0
            } else {
                w.num("dx")?
            };
            w.end()?;
            Cmd::Scroll(key, dx, dy)
        }
        "scroll-to-end" => {
            let key = w.word("a key")?.to_string();
            w.end()?;
            Cmd::ScrollToEnd(key)
        }
        "key" => {
            let mut ev = KeyEvent::new(w.word("a key name")?);
            while let Some(m) = w.next() {
                match m {
                    "shift" => ev.mods.shift = true,
                    "cmd" => ev.mods.cmd = true,
                    "alt" => ev.mods.alt = true,
                    "ctrl" => ev.mods.ctrl = true,
                    other => {
                        return Err(format!(
                            "`key` knows the modifiers shift, cmd, alt and ctrl, not `{other}`"
                        ));
                    }
                }
            }
            Cmd::Key(ev)
        }
        "dblclick" | "tripleclick" | "shift-click" => {
            let (x, y) = (w.num("x")?, w.num("y")?);
            w.end()?;
            match name {
                "dblclick" => Cmd::DoubleClick(x, y),
                "tripleclick" => Cmd::TripleClick(x, y),
                _ => Cmd::ShiftClick(x, y),
            }
        }
        "click-letter" => {
            let at = w.index("the place of the letter, in UTF-16 units")?;
            let side = w.word("`left` or `right`")?;
            w.end()?;
            match side {
                "left" | "right" => Cmd::ClickLetter(at, side == "left"),
                other => {
                    return Err(format!(
                        "`click-letter` takes `left` or `right`, not `{other}`"
                    ));
                }
            }
        }
        "ime-preedit" => Cmd::ImePreedit(rest_text(rest, name)?),
        "ime-commit" => Cmd::ImeCommit(rest_text(rest, name)?),
        "ime-marked" => {
            let text = w.text("the marked text")?;
            let start = w.index("where the input method's caret starts")?;
            let len = w.index("how long its selection is")?;
            let replace = w.place("where the text it replaces starts")?;
            w.end()?;
            Cmd::ImeMarked {
                text,
                selected: start..start.saturating_add(len),
                replace,
            }
        }
        "ime-insert" => {
            let text = w.text("the text")?;
            let replace = w.place("where the text it replaces starts")?;
            w.end()?;
            Cmd::ImeInsert { text, replace }
        }
        "ime-unmark" => {
            w.end()?;
            Cmd::ImeUnmark
        }
        "paste" => Cmd::Paste(rest_text(rest, name)?),
        "paste-html" => Cmd::PasteHtml(rest_text(rest, name)?),
        "ime-cancel" => {
            w.end()?;
            Cmd::ImeCancel
        }
        "select-all" => {
            w.end()?;
            Cmd::SelectAll
        }
        "find" => {
            let text = rest.strip_prefix(char::is_whitespace).unwrap_or(rest);
            if text.is_empty() {
                return Err("`find` needs the text to search for".into());
            }
            Cmd::Find(text.to_string())
        }
        "find-next" | "find-prev" => {
            w.end()?;
            Cmd::FindStep(name == "find-next")
        }
        "find-clear" => {
            w.end()?;
            Cmd::FindClear
        }
        "expect-match-count" | "expect-match-current" => {
            let v = w.word("a number")?;
            let n = v
                .parse::<usize>()
                .map_err(|_| format!("`{name}` wants a whole number, got `{v}`"))?;
            w.end()?;
            if name == "expect-match-count" {
                Cmd::MatchCount(n)
            } else {
                Cmd::MatchCurrent(n)
            }
        }
        "copy" | "copy-markdown" => {
            w.end()?;
            if name == "copy" {
                Cmd::Copy
            } else {
                Cmd::CopyMarkdown
            }
        }
        "type" => {
            // The text is the rest of the line after one separator, spaces and all.
            let text = rest.strip_prefix(char::is_whitespace).unwrap_or(rest);
            if text.is_empty() {
                return Err("`type` needs text".into());
            }
            Cmd::Type(text.to_string())
        }
        "focus" => {
            let key = w.word("a key")?.to_string();
            w.end()?;
            Cmd::Focus(key)
        }
        "tick" => {
            let v = w.word("milliseconds")?;
            let ms = v
                .parse::<u32>()
                .map_err(|_| format!("`tick` wants whole milliseconds, got `{v}`"))?;
            w.end()?;
            Cmd::Tick(ms)
        }
        "settle" => {
            w.end()?;
            Cmd::Settle
        }
        "expect" => parse_expect(&mut w)?,
        "expect-a11y" => parse_expect_a11y(&mut w)?,
        "a11y" => match w.word("`on`, `off` or a file")? {
            "on" => Cmd::A11y(true),
            "off" => Cmd::A11y(false),
            file => Cmd::A11yDump(PathBuf::from(file)),
        },
        "expect-clipboard" => {
            let raw = w.rest.trim();
            if raw.is_empty() {
                return Err("`expect-clipboard` needs the text".into());
            }
            let text = match raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
                Some(inner) if raw.len() >= 2 => inner,
                _ => raw,
            };
            Cmd::ExpectClipboard(unescape(text))
        }
        "expect-clipboard-html" => {
            let raw = w.rest.trim();
            if raw.is_empty() {
                return Err("`expect-clipboard-html` needs the text".into());
            }
            Cmd::ExpectClipboardHtml(unescape(raw))
        }
        "expect-missing" => {
            let key = w.word("a key")?.to_string();
            w.end()?;
            Cmd::ExpectMissing(key)
        }
        "drop-hover" | "drop" | "drop-hover-text" | "drop-text" | "drop-hover-url" | "drop-url"
        | "drop-hover-picture" | "drop-picture" => {
            let x = w.num("x")?;
            let y = w.num("y")?;
            let drop = !name.contains("hover");
            let kind = name.rsplit('-').next().unwrap_or("");
            let dragged = match kind {
                "text" | "url" => {
                    let raw = w.rest.trim();
                    if raw.is_empty() {
                        return Err(format!("`{name}` needs the {kind}"));
                    }
                    if kind == "text" {
                        Dragged::Text(unescape(raw))
                    } else {
                        Dragged::Url(raw.to_string())
                    }
                }
                "picture" => {
                    if w.rest.trim().is_empty() {
                        // No file: a small picture made here, so a script does not depend on
                        // where it is run from.
                        let side = 8usize;
                        let pixels: Vec<u8> = (0..side * side)
                            .flat_map(|i| [(i * 4) as u8, 120, 200, 255])
                            .collect();
                        Dragged::Image(crate::image::encode::png(
                            side as u32,
                            side as u32,
                            &pixels,
                        )?)
                    } else {
                        let file = w.text("a picture file")?;
                        w.end()?;
                        Dragged::Image(
                            std::fs::read(&file).map_err(|e| format!("cannot read {file}: {e}"))?,
                        )
                    }
                }
                _ => {
                    let mut paths = Vec::new();
                    while let Some(p) = w.next() {
                        paths.push(PathBuf::from(p));
                    }
                    if paths.is_empty() {
                        return Err(format!("`{name}` needs the files"));
                    }
                    Dragged::Files(paths)
                }
            };
            if drop {
                Cmd::Drop(x, y, dragged)
            } else {
                Cmd::DropHover(x, y, dragged)
            }
        }
        "expect-drag-out" => {
            let kind = w.word("`file`, `image` or `none`")?.to_string();
            if !matches!(kind.as_str(), "file" | "image" | "none") {
                return Err("`expect-drag-out` is for `file`, `image` or `none`".into());
            }
            let what = (!w.rest.trim().is_empty()).then(|| w.rest.trim().to_string());
            Cmd::ExpectDragOut(kind, what)
        }
        "expect-file-action" => {
            let what = match w.word("`reveal`, `open-folder` or `preview`")? {
                "reveal" => FileAction::Reveal,
                "open-folder" => FileAction::OpenFolder,
                "preview" => FileAction::Preview,
                other => {
                    return Err(format!(
                        "`{other}` is not `reveal`, `open-folder` or `preview`"
                    ));
                }
            };
            let path = w.text("a path")?;
            w.end()?;
            Cmd::ExpectFileAction(what, PathBuf::from(path))
        }
        "drop-leave" => {
            w.end()?;
            Cmd::DropLeave
        }
        "expect-panel" => {
            let kind = w.word("`open` or `save`")?.to_string();
            if kind != "open" && kind != "save" {
                return Err("`expect-panel` is for `open` or `save`".into());
            }
            let tag = w.next().map(str::to_string);
            w.end()?;
            Cmd::ExpectPanel(kind, tag)
        }
        "panel-pick" => {
            let mut paths = Vec::new();
            while let Some(p) = w.next() {
                paths.push(PathBuf::from(p));
            }
            if paths.is_empty() {
                return Err("`panel-pick` needs the files".into());
            }
            Cmd::PanelPick(paths)
        }
        "panel-cancel" => {
            w.end()?;
            Cmd::PanelPick(Vec::new())
        }
        "expect-opened" => {
            let url = w.word("a link")?.to_string();
            w.end()?;
            Cmd::ExpectOpened(url)
        }
        "expect-looked-up" => {
            let text = w.text("the text")?;
            w.end()?;
            Cmd::ExpectLookedUp(text)
        }
        "expect-shared" => {
            let text = w.text("the text")?;
            w.end()?;
            Cmd::ExpectShared(text)
        }
        "menu" => {
            let path = w.text("a menu path")?;
            w.end()?;
            Cmd::Menu(menu_path(&path))
        }
        "expect-menu" => {
            let path = w.text("a menu path")?;
            let state = match w
                .word("`enabled`, `disabled`, `checked`, `unchecked` or `missing`")?
            {
                "enabled" => MenuState::Enabled,
                "disabled" => MenuState::Disabled,
                "checked" => MenuState::Checked,
                "unchecked" => MenuState::Unchecked,
                "missing" => MenuState::Missing,
                other => {
                    return Err(format!(
                        "`expect-menu` wants `enabled`, `disabled`, `checked`, `unchecked` or `missing`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Cmd::ExpectMenu(menu_path(&path), state)
        }
        "expect-menu-chord" => {
            let path = w.text("a menu path")?;
            let chord = w.text("a chord")?;
            w.end()?;
            Cmd::ExpectMenuChord(menu_path(&path), chord)
        }
        "speller" => parse_speller(rest)?,
        "expect-misspelled" => {
            let key = w.word("a key")?.to_string();
            let word = w.text("the misspelled word")?;
            w.end()?;
            Cmd::ExpectMisspelled { key, word }
        }
        "expect-not-misspelled" => {
            let key = w.word("a key")?.to_string();
            let word = w.text("the word")?;
            w.end()?;
            Cmd::ExpectNotMisspelled { key, word }
        }
        "expect-clean" => {
            let key = w.word("a key")?.to_string();
            w.end()?;
            Cmd::ExpectClean(key)
        }
        "expect-suggestion" => {
            let key = w.word("a key")?.to_string();
            let word = w.text("the misspelled word")?;
            let suggestion = w.text("the suggestion")?;
            w.end()?;
            Cmd::ExpectSuggestion {
                key,
                word,
                suggestion,
            }
        }
        "replace-word" => {
            let key = w.word("a key")?.to_string();
            let word = w.text("the misspelled word")?;
            let text = w.text("the text to put in its place")?;
            w.end()?;
            Cmd::ReplaceWord { key, word, text }
        }
        "shot" | "tree" => {
            let file = w.word("a file name")?;
            w.end()?;
            if name == "shot" {
                Cmd::Shot(PathBuf::from(file))
            } else {
                Cmd::Tree(PathBuf::from(file))
            }
        }
        "strip" => {
            let file = w.word("a file name")?;
            let frames_word = w.word("a frame count")?;
            let frames = frames_word
                .parse::<u32>()
                .map_err(|_| format!("`strip` wants a whole frame count, got `{frames_word}`"))?;
            let every_word = w.word("milliseconds between frames")?;
            let every_ms = every_word
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| {
                    format!("`strip` wants milliseconds between frames, got `{every_word}`")
                })?;
            let cols_word = w.word("a column count")?;
            let cols = cols_word
                .parse::<u32>()
                .map_err(|_| format!("`strip` wants a whole column count, got `{cols_word}`"))?;
            w.end()?;
            let spec = StripSpec {
                frames,
                every_secs: every_ms / 1000.0,
                cols,
            };
            spec.validate()?;
            Cmd::Strip {
                path: PathBuf::from(file),
                spec,
            }
        }
        "snapshot" => {
            let n = w.word("a name")?;
            w.end()?;
            let ok = !n.starts_with('.')
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
            if !ok {
                return Err(format!(
                    "a snapshot name is letters, digits, `-`, `_` and `.`, and does not start with `.`; got `{n}`"
                ));
            }
            Cmd::Snapshot(n.to_string())
        }
        other => match shell_steps::parse(other, &mut w) {
            Some(step) => Cmd::Shell(step?),
            None if has_custom(other) => {
                let mut args = Vec::new();
                while !w.rest.trim().is_empty() {
                    args.push(w.text("an argument")?);
                }
                Cmd::Custom {
                    verb: other.to_string(),
                    args,
                }
            }
            None => return Err(format!("unknown command `{other}`")),
        },
    };
    Ok(Some(cmd))
}

/// `speller off`, or `speller en: some words | vi: some more`.
fn parse_speller(rest: &str) -> Result<Cmd, String> {
    let rest = rest.trim();
    if rest == "off" {
        return Ok(Cmd::Speller(None));
    }
    let mut lists = Vec::new();
    for part in rest.split('|') {
        let Some((lang, words)) = part.split_once(':') else {
            return Err("`speller` wants `off`, or lists like `en: the cat | vi: xin chào`".into());
        };
        let lang = lang.trim();
        if lang.is_empty() || lang.contains(char::is_whitespace) {
            return Err(format!("`{lang}` is not a language tag"));
        }
        lists.push((
            lang.to_string(),
            words.split_whitespace().map(str::to_string).collect(),
        ));
    }
    Ok(Cmd::Speller(Some(lists)))
}

fn parse_expect(w: &mut Words) -> Result<Cmd, String> {
    let key = w.word("a key")?.to_string();
    let field_name = w.word("a field")?;
    let field = Field::parse(field_name).ok_or_else(|| {
        format!(
            "`{field_name}` is not a field; the fields are text label url checked focused hovered \
             disabled x y w h scroll_x scroll_y max_x max_y at_end value placeholder preedit \
             selection caret read_only multiline masked length"
        )
    })?;
    let op = match w.word("an operator")? {
        "=" => Op::Eq,
        "!=" => Op::Ne,
        "<" => Op::Lt,
        ">" => Op::Gt,
        "contains" => Op::Contains,
        other => {
            return Err(format!(
                "`{other}` is not an operator; the operators are = != < > contains"
            ));
        }
    };
    let raw = w.rest.trim();
    if raw.is_empty() {
        return Err("`expect` needs a value".into());
    }
    let value = match raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(inner) if raw.len() >= 2 => inner,
        _ => raw,
    };
    let want = match field {
        Field::Text
        | Field::Label
        | Field::Url
        | Field::Value
        | Field::Placeholder
        | Field::Preedit
        | Field::Role
        | Field::Side
        | Field::Tooltip
        | Field::Selection => Want::Text(value.to_string()),
        Field::Checked
        | Field::Focused
        | Field::Hovered
        | Field::Disabled
        | Field::AtEnd
        | Field::ReadOnly
        | Field::Multiline
        | Field::Masked
        | Field::Overlay
        | Field::DropOver
        | Field::DropRejected => match value {
            "true" => Want::Bool(true),
            "false" => Want::Bool(false),
            _ => return Err(format!("`{field_name}` is true or false, got `{value}`")),
        },
        Field::X
        | Field::Y
        | Field::W
        | Field::H
        | Field::ScrollX
        | Field::ScrollY
        | Field::MaxX
        | Field::MaxY
        | Field::Caret
        | Field::Length
        | Field::Zoom
        | Field::PanX
        | Field::PanY
        | Field::TrimStart
        | Field::TrimEnd => Want::Num(
            value
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("`{field_name}` is a number, got `{value}`"))?,
        ),
    };
    match (&want, op) {
        (Want::Num(_), Op::Contains) | (Want::Bool(_), Op::Contains) => {
            return Err(format!(
                "`contains` is for text; `{field_name}` is not text"
            ));
        }
        (Want::Text(_), Op::Lt | Op::Gt) | (Want::Bool(_), Op::Lt | Op::Gt) => {
            return Err(format!(
                "`{}` is for numbers; `{field_name}` is not a number",
                op.as_str()
            ));
        }
        _ => {}
    }
    Ok(Cmd::Expect {
        key,
        field,
        op,
        want,
    })
}

fn parse_expect_a11y(w: &mut Words) -> Result<Cmd, String> {
    let key = w.word("a key")?.to_string();
    let field = w.word("a field")?.to_string();
    if !crate::a11y::FIELDS.split(' ').any(|f| f == field) {
        return Err(format!(
            "`{field}` is not a field; the fields are {}",
            crate::a11y::FIELDS
        ));
    }
    let op = w.word("an operator")?.to_string();
    if !["=", "!=", "<", ">", "contains"].contains(&op.as_str()) {
        return Err(format!(
            "`{op}` is not an operator; the operators are = != < > contains"
        ));
    }
    let raw = w.rest.trim();
    if raw.is_empty() {
        return Err("`expect-a11y` needs a value".into());
    }
    let want = match raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(inner) if raw.len() >= 2 => inner,
        _ => raw,
    };
    Ok(Cmd::ExpectA11y {
        key,
        field,
        op,
        want: want.to_string(),
    })
}

// ---- Running ----

/// The marked words of the field with this key, and where they are.
fn marked_words(
    rt: &mut crate::RuntimeCore,
    key: &str,
) -> Result<Vec<(Range<usize>, String)>, String> {
    rt.misspelled_words(key)
        .ok_or_else(|| format!("no text field has the key `{key}`"))
}

/// Where the first marked `word` of the field with this key is.
fn marked_word(rt: &mut crate::RuntimeCore, key: &str, word: &str) -> Result<Range<usize>, String> {
    marked_words(rt, key)?
        .into_iter()
        .find(|(_, w)| w == word)
        .map(|(r, _)| r)
        .ok_or_else(|| format!("`{key}` has no word {word:?} marked as misspelled"))
}

fn execute(
    rt: &mut crate::RuntimeCore,
    cmd: &Cmd,
    opts: &Options,
    report: &mut Report,
) -> Result<(), String> {
    match cmd {
        Cmd::Size(w, h) => {
            let scale = rt.scale();
            rt.resize((*w, *h), scale);
        }
        Cmd::Scale(scale) => {
            let size = rt.size();
            rt.resize(size, *scale);
        }
        Cmd::Idle(want) => {
            let (dirty, moving) = (rt.is_dirty(), rt.is_animating());
            let idle = !dirty && !moving;
            if idle != *want {
                return Err(if *want {
                    format!(
                        "a frame is still asked for ({})",
                        if dirty {
                            "something changed"
                        } else {
                            "something moves"
                        }
                    )
                } else {
                    "nothing asks for a frame".to_string()
                });
            }
        }
        Cmd::Dark(on) => rt.set_dark(*on),
        Cmd::Scheme(choice) => rt.set_scheme(*choice),
        Cmd::Reduced(on) => rt.set_reduced_motion(*on),
        Cmd::Accent(accent) => rt.set_system(weft_platform::SystemSettings {
            accent: *accent,
            ..rt.system()
        }),
        Cmd::Contrast(on) => rt.set_system(weft_platform::SystemSettings {
            more_contrast: *on,
            ..rt.system()
        }),
        Cmd::Transparency(on) => rt.set_system(weft_platform::SystemSettings {
            reduce_transparency: *on,
            ..rt.system()
        }),
        Cmd::WideColor(on) => rt.set_system(weft_platform::SystemSettings {
            wide_color: *on,
            ..rt.system()
        }),
        Cmd::Locale(tags) => rt.set_system_locales(tags.clone()),
        Cmd::Language(tags) => rt.set_locale_override(tags.clone()),
        Cmd::TextScale(scale) => rt.set_system(weft_platform::SystemSettings {
            text_scale: *scale,
            ..rt.system()
        }),
        Cmd::ThemeFile(path) => rt.load_theme_file(path).map_err(|e| e.to_string())?,
        Cmd::Budget(ms) => rt.set_frame_budget(*ms),
        Cmd::Press(key) => {
            if rt.rect_of(key).is_none() {
                return Err(format!("no element has the key `{key}`"));
            }
            if !rt.press_key(key) {
                return Err(format!(
                    "`{key}` cannot be pressed: it is disabled or has no on_press"
                ));
            }
        }
        Cmd::PressWith(key, mods) => {
            if rt.rect_of(key).is_none() {
                return Err(format!("no element has the key `{key}`"));
            }
            if !rt.press_key_with(key, *mods) {
                return Err(format!(
                    "`{key}` cannot be pressed: it is disabled or has no on_press"
                ));
            }
        }
        Cmd::Keys(apple) => rt.set_apple_keys(*apple),
        Cmd::PressAt(x, y) => {
            rt.press_at(*x, *y);
        }
        Cmd::SecondaryPressAt(x, y) => {
            rt.context_click(*x, *y);
        }
        Cmd::Hover(key) => {
            let Some(r) = rt.rect_of(key) else {
                return Err(format!("no element has the key `{key}`"));
            };
            let at = r.center();
            rt.pointer_move(at.x, at.y);
        }
        Cmd::Move(x, y) => rt.pointer_move(*x, *y),
        Cmd::Down(x, y) => rt.pointer_down(*x, *y),
        Cmd::Up(x, y) => {
            rt.pointer_up(*x, *y);
        }
        Cmd::Drag(x1, y1, x2, y2) => {
            rt.pointer_down(*x1, *y1);
            rt.pointer_move(*x2, *y2);
            rt.pointer_up(*x2, *y2);
        }
        Cmd::Wheel(x, y, dx, dy) => {
            rt.wheel(*x, *y, *dx, *dy);
        }
        Cmd::Pinch(x, y, factor) => {
            let at = weft_base::Point::new(*x, *y);
            let begin = GestureEvent::pinch(GesturePhase::Begin, at, 1.0);
            let step = GestureEvent::pinch(GesturePhase::Update, at, *factor);
            let end = GestureEvent::pinch(GesturePhase::End, at, 1.0);
            let took = rt.gesture(&begin);
            rt.gesture(&step);
            rt.gesture(&end);
            if !took {
                return Err(format!("nothing at {x} {y} takes a pinch"));
            }
        }
        Cmd::Rotate(x, y, degrees) => {
            let at = weft_base::Point::new(*x, *y);
            let took = rt.gesture(&GestureEvent::rotate(GesturePhase::Begin, at, 0.0));
            rt.gesture(&GestureEvent::rotate(GesturePhase::Update, at, *degrees));
            rt.gesture(&GestureEvent::rotate(GesturePhase::End, at, 0.0));
            if !took {
                return Err(format!("nothing at {x} {y} takes a rotation"));
            }
        }
        Cmd::SmartZoom(x, y) => {
            if !rt.gesture(&GestureEvent::smart_zoom(weft_base::Point::new(*x, *y))) {
                return Err(format!("nothing at {x} {y} takes a smart zoom"));
            }
        }
        Cmd::ExpectClipboardImage(w, h) => {
            let have = rt.clipboard_item().image.and_then(|i| {
                // The size is in the header of a PNG: after its signature and the chunk's name.
                let d = i.data.get(16..24)?;
                let n = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
                Some((n(&d[..4]), n(&d[4..])))
            });
            if have != Some((*w, *h)) {
                return Err(format!(
                    "expected the clipboard to hold a {w}x{h} picture, but it holds {}",
                    have.map_or("none".to_string(), |(a, b)| format!("one {a}x{b}"))
                ));
            }
        }
        Cmd::Scroll(key, dx, dy) => {
            if rt.scroll_offset(key).is_none() {
                return Err(format!("no scroll view has the key `{key}`"));
            }
            rt.scroll_by(key, *dx, *dy);
        }
        Cmd::ScrollToEnd(key) => {
            if !rt.scroll_to_end(key) {
                return Err(format!("no scroll view has the key `{key}`"));
            }
        }
        Cmd::Key(ev) => {
            rt.key_down(ev);
        }
        Cmd::Type(text) => {
            // Into a field that has the focus, as text; to anything else, as keys.
            if !rt.type_text(text) {
                for c in text.chars() {
                    let key = if c == ' ' {
                        "Space".to_string()
                    } else {
                        c.to_string()
                    };
                    rt.key_down(&KeyEvent {
                        key,
                        mods: Mods::default(),
                    });
                }
            }
        }
        Cmd::DoubleClick(x, y) => {
            rt.press_at_with(*x, *y, 1, Mods::default());
            rt.press_at_with(*x, *y, 2, Mods::default());
        }
        Cmd::ClickLetter(at, left) => {
            let Some(r) = rt.ime_rect(*at..*at + 1) else {
                return Err(NO_FIELD.into());
            };
            // A fifth of the way in from the side the click is meant for.
            let x = if *left {
                r.x + r.w * 0.2
            } else {
                r.right() - r.w * 0.2
            };
            rt.press_at(x, r.y + r.h / 2.0);
        }
        Cmd::TripleClick(x, y) => {
            for clicks in 1..=3 {
                rt.press_at_with(*x, *y, clicks, Mods::default());
            }
        }
        Cmd::ShiftClick(x, y) => {
            let mods = Mods {
                shift: true,
                ..Mods::default()
            };
            rt.press_at_with(*x, *y, 1, mods);
        }
        Cmd::ImePreedit(text) => {
            // The input method's own caret is at the end of what it composes.
            if !rt.ime_preedit(text, Some(text.len()..text.len())) {
                return Err(NO_FIELD.into());
            }
        }
        Cmd::ImeCommit(text) => {
            if !rt.ime_commit(text) {
                return Err(NO_FIELD.into());
            }
        }
        Cmd::ImeMarked {
            text,
            selected,
            replace,
        } => {
            if !rt.ime_marked(text, selected.clone(), replace.clone()) {
                return Err(NO_FIELD.into());
            }
        }
        Cmd::ImeInsert { text, replace } => {
            if !rt.ime_insert(text, replace.clone()) {
                return Err(NO_FIELD.into());
            }
        }
        Cmd::ImeUnmark => {
            if !rt.ime_unmark() {
                return Err("nothing is marked".into());
            }
        }
        Cmd::ImeCancel => {
            if !rt.ime_cancel() {
                return Err("nothing is being composed".into());
            }
        }
        Cmd::Paste(text) => {
            if !rt.paste_text(text) {
                return Err("nothing that takes a paste has the focus".into());
            }
        }
        Cmd::PasteHtml(html) => {
            rt.set_clipboard_item(weft_platform::ClipboardItem {
                html: Some(html.clone()),
                ..Default::default()
            });
            if !rt.paste() {
                return Err("nothing that takes a paste has the focus".into());
            }
        }
        Cmd::SelectAll => {
            if !rt.select_all() && !rt.select_all_content() {
                return Err("no text field has the focus and nothing is selectable".into());
            }
        }
        Cmd::Find(query) => {
            rt.find(query, &crate::FindOptions::default());
        }
        Cmd::FindStep(next) => {
            if if *next {
                rt.find_next()
            } else {
                rt.find_prev()
            }
            .is_none()
            {
                return Err("there is no search with matches to step through".into());
            }
        }
        Cmd::FindClear => rt.find_clear(),
        Cmd::MatchCount(n) => {
            let count = rt.find_status().map_or(0, |s| s.count);
            if count != *n {
                return Err(format!("the search has {count} matches, expected {n}"));
            }
        }
        Cmd::MatchCurrent(n) => {
            let at = rt
                .find_status()
                .and_then(|s| s.current)
                .map_or(0, |c| c + 1);
            if at != *n {
                return Err(format!("the current match is {at}, expected {n}"));
            }
        }
        Cmd::Copy | Cmd::CopyMarkdown => {
            let done = if matches!(cmd, Cmd::CopyMarkdown) {
                rt.copy_selection_markdown()
            } else {
                rt.copy_selection()
            };
            if !done {
                return Err("nothing is selected to copy".into());
            }
        }
        Cmd::Focus(key) => {
            if !rt.focus(key) {
                return Err(format!(
                    "`{key}` cannot take the focus: no such element, not focusable, or disabled"
                ));
            }
        }
        Cmd::Tick(ms) => {
            let mut left = *ms;
            while left > 0 {
                let step = left.min(TICK_STEP_MS);
                rt.advance(step as f32 / 1000.0);
                left -= step;
            }
            rt.frame();
        }
        Cmd::Settle => {
            let mut waited = 0;
            // Rows that wait their turn are built now: a script looks at what is there.
            rt.finish_rows();
            // So are the pictures that are being decoded: the clock has no say in how long
            // that takes, so this waits on the wall clock, with a limit.
            if !rt.wait_for_pictures(std::time::Duration::from_secs(10)) {
                return Err("a picture is still being decoded after 10 s".into());
            }
            while rt.is_settling() {
                if waited >= SETTLE_LIMIT_MS {
                    return Err(format!(
                        "still moving after {} s of simulated time",
                        SETTLE_LIMIT_MS / 1000
                    ));
                }
                rt.advance(TICK_STEP_MS as f32 / 1000.0);
                rt.finish_rows();
                waited += TICK_STEP_MS;
            }
            rt.frame();
        }
        Cmd::Expect {
            key,
            field,
            op,
            want,
        } => expect(&rt.tree(), key, *field, *op, want)?,
        Cmd::A11y(on) => rt.set_a11y_active(*on),
        Cmd::A11yDump(path) => {
            let tree = rt.a11y_json().ok_or(NO_TOOL)?;
            write(path, pretty_tree(&tree).as_bytes())?;
        }
        Cmd::ExpectA11y {
            key,
            field,
            op,
            want,
        } => {
            let tree = rt.a11y_json().ok_or(NO_TOOL)?;
            crate::a11y::check(&tree, key, field, op, want)?;
        }
        Cmd::ExpectClipboard(want) => {
            let have = rt.clipboard();
            if have.as_deref() != Some(want.as_str()) {
                return Err(match have {
                    Some(h) => {
                        format!("expected the clipboard to hold {want:?}, but it holds {h:?}")
                    }
                    None => format!("expected the clipboard to hold {want:?}, but it is empty"),
                });
            }
        }
        Cmd::ExpectClipboardHtml(want) => {
            let have = rt.clipboard_item().html;
            if !have.as_deref().is_some_and(|h| h.contains(want.as_str())) {
                return Err(match have {
                    Some(h) => {
                        format!(
                            "expected the clipboard's HTML to have {want:?} in it, but it is {h:?}"
                        )
                    }
                    None => format!(
                        "expected the clipboard to hold HTML with {want:?}, but it has none"
                    ),
                });
            }
        }
        Cmd::Speller(lists) => match lists {
            None => rt.remove_speller(),
            Some(lists) => {
                let mut words = crate::WordList::new();
                for (lang, list) in lists {
                    words = words.language(lang, list);
                }
                rt.use_speller(std::sync::Arc::new(words));
            }
        },
        Cmd::ExpectMisspelled { key, word } => {
            let marked = marked_words(rt, key)?;
            if !marked.iter().any(|(_, w)| w == word) {
                return Err(format!(
                    "expected `{key}` to have {word:?} marked as misspelled, but its marked words are {:?}",
                    marked.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>()
                ));
            }
        }
        Cmd::ExpectNotMisspelled { key, word } => {
            if marked_words(rt, key)?.iter().any(|(_, w)| w == word) {
                return Err(format!(
                    "expected `{key}` not to have {word:?} marked as misspelled"
                ));
            }
        }
        Cmd::ExpectClean(key) => {
            let marked = marked_words(rt, key)?;
            if !marked.is_empty() {
                return Err(format!(
                    "expected `{key}` to have no word marked as misspelled, but it has {:?}",
                    marked.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>()
                ));
            }
        }
        Cmd::ExpectSuggestion {
            key,
            word,
            suggestion,
        } => {
            let at = marked_word(rt, key, word)?;
            let said = rt.suggestions_at(key, at.end);
            if !said.contains(suggestion) {
                return Err(format!(
                    "expected a suggestion {suggestion:?} for {word:?}, but they are {said:?}"
                ));
            }
        }
        Cmd::ReplaceWord { key, word, text } => {
            let at = marked_word(rt, key, word)?;
            if !rt.replace_word(key, at, text) {
                return Err(format!("`{key}` cannot have {word:?} replaced"));
            }
        }
        Cmd::ExpectMissing(key) => {
            if find(&rt.tree(), key).is_some() {
                return Err(format!("`{key}` is there, and was expected to be missing"));
            }
        }
        Cmd::DropHover(x, y, dragged) => rt.drop_payload_over(dragged, *x, *y),
        Cmd::DropLeave => rt.drop_leave(),
        Cmd::ExpectDragOut(kind, what) => {
            use weft_platform::DragItem;
            let out = rt.take_drag_out();
            let have = out.as_ref().and_then(|o| o.items.first());
            let ok = match (kind.as_str(), have) {
                ("none", None) => true,
                ("file", Some(DragItem::File(p))) => {
                    what.as_ref().is_none_or(|w| Path::new(w) == p.as_path())
                }
                ("image", Some(DragItem::Image { name, png })) => {
                    png.starts_with(b"\x89PNG") && what.as_ref().is_none_or(|w| w == name)
                }
                _ => false,
            };
            if !ok {
                return Err(format!(
                    "expected a drag out of {kind}, but it was {have:?}"
                ));
            }
        }
        Cmd::ExpectFileAction(what, path) => {
            if !rt
                .file_actions()
                .iter()
                .any(|(w, p)| w == what && p == path)
            {
                return Err(format!("{what:?} of {} was not asked for", path.display()));
            }
        }
        Cmd::Drop(x, y, paths) => {
            if !rt.drop_payload(paths.clone(), *x, *y) {
                return Err(format!("nothing at {x} {y} takes what is dropped"));
            }
        }
        Cmd::ExpectPanel(kind, tag) => {
            let want = if kind == "open" {
                crate::PanelKind::Open
            } else {
                crate::PanelKind::Save
            };
            let found = rt
                .pending_panels()
                .iter()
                .any(|p| p.options.kind() == want && tag.as_ref().is_none_or(|t| *t == p.tag));
            if !found {
                return Err(format!("no {kind} panel waits"));
            }
        }
        Cmd::PanelPick(paths) => {
            if !rt.answer_panel(paths.clone()) {
                return Err("no file panel waits".into());
            }
        }
        Cmd::ExpectOpened(url) => {
            if !rt.opened_urls().iter().any(|u| u == url) {
                return Err(format!("`{url}` was not opened"));
            }
        }
        Cmd::ExpectLookedUp(text) => {
            if !rt.looked_up().iter().any(|t| t == text) {
                return Err(format!("`{text}` was not looked up"));
            }
        }
        Cmd::ExpectShared(text) => {
            if !rt.shared_texts().iter().any(|t| t == text) {
                return Err(format!("`{text}` was not shared"));
            }
        }
        Cmd::Menu(path) => {
            let titles: Vec<&str> = path.iter().map(String::as_str).collect();
            if rt.menu_bar().is_none_or(|b| b.find(&titles).is_none()) {
                return Err(format!("the menu bar has no `{}`", path.join("/")));
            }
            if !rt.press_menu(&titles) {
                return Err(format!("`{}` cannot be chosen now", path.join("/")));
            }
        }
        Cmd::ExpectMenu(path, state) => {
            let titles: Vec<&str> = path.iter().map(String::as_str).collect();
            let present = rt.menu_bar().is_some_and(|b| b.find(&titles).is_some());
            let ok = match state {
                MenuState::Missing => !present,
                _ if !present => {
                    return Err(format!("the menu bar has no `{}`", path.join("/")));
                }
                MenuState::Enabled => rt.menu_item_enabled(&titles),
                MenuState::Disabled => !rt.menu_item_enabled(&titles),
                MenuState::Checked => rt.menu_item_checked(&titles),
                MenuState::Unchecked => !rt.menu_item_checked(&titles),
            };
            if !ok {
                return Err(format!("`{}` is not {state}", path.join("/")));
            }
        }
        Cmd::ExpectMenuChord(path, chord) => {
            let titles: Vec<&str> = path.iter().map(String::as_str).collect();
            let shown = rt.menu_item_chord(&titles);
            if shown.as_deref() != Some(chord.as_str()) {
                return Err(format!(
                    "`{}` shows {}, not {chord}",
                    path.join("/"),
                    shown.as_deref().unwrap_or("no chord")
                ));
            }
        }
        Cmd::Shell(step) => shell_steps::run(rt, step)?,
        Cmd::Shot(path) => {
            if opts.pictures {
                let image = rt.snapshot()?;
                write(path, &encode_png(&image))?;
            } else {
                report.pictures_skipped += 1;
            }
        }
        Cmd::Strip { path, spec } => {
            if opts.pictures {
                let image = strip::capture_strip_core(rt, *spec)?;
                write(path, &encode_png(&image))?;
            } else {
                for _ in 1..spec.frames {
                    strip::advance_seconds(rt, spec.every_secs);
                }
                report.pictures_skipped += 1;
            }
        }
        Cmd::Tree(path) => write(path, pretty_tree(&rt.tree()).as_bytes())?,
        Cmd::Snapshot(name) => snapshot(rt, name, opts, report)?,
        Cmd::Custom { verb, .. } => return Err(format!("unknown command `{verb}`")),
    }
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// The first node in the tree with this key.
fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node.get("key").and_then(Value::as_str) == Some(key) {
        return Some(node);
    }
    node.get("children")?
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn number(n: f32) -> String {
    format!("{n}")
}

fn expect(tree: &Value, key: &str, field: Field, op: Op, want: &Want) -> Result<(), String> {
    let node = find(tree, key).ok_or_else(|| format!("no element has the key `{key}`"))?;
    let bound = |name: &str| node["bounds"][name].as_f64().unwrap_or(f64::NAN) as f32;
    let scroll = |name: &str| node["scroll"][name].as_f64().unwrap_or(f64::NAN) as f32;
    let flag = |name: &str| node.get(name).and_then(Value::as_bool).unwrap_or(false);
    let string = |name: &str| node.get(name).and_then(Value::as_str).unwrap_or("");
    // The selection of a field, as the two positions it is between: "2,5".
    let selection = node
        .get("selection")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_u64)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    let (ok, actual) = match want {
        Want::Text(w) => {
            let a = match field {
                Field::Selection => selection.as_str(),
                Field::Text => string("text"),
                Field::Url => string("url"),
                Field::Value => string("value"),
                Field::Placeholder => string("placeholder"),
                Field::Preedit => string("preedit"),
                Field::Role => string("role"),
                Field::Side => string("side"),
                Field::Tooltip => string("tooltip"),
                _ => string("label"),
            };
            let ok = match op {
                Op::Eq => a == w,
                Op::Ne => a != w,
                _ => a.contains(w.as_str()),
            };
            (ok, format!("{a:?}"))
        }
        Want::Bool(w) => {
            let a = match field {
                Field::Checked => flag("checked"),
                Field::Focused => flag("focused"),
                Field::Hovered => flag("hovered"),
                Field::AtEnd => node["scroll"]["at_end"].as_bool().unwrap_or(false),
                Field::ReadOnly => flag("read_only"),
                Field::Multiline => flag("multiline"),
                Field::Masked => flag("masked"),
                Field::Overlay => flag("overlay"),
                Field::DropOver => flag("drop_over"),
                Field::DropRejected => flag("drop_rejected"),
                _ => flag("disabled"),
            };
            (if op == Op::Eq { a == *w } else { a != *w }, a.to_string())
        }
        Want::Num(w) => {
            let a = match field {
                Field::X => bound("x"),
                Field::Y => bound("y"),
                Field::W => bound("w"),
                Field::H => bound("h"),
                Field::ScrollX => scroll("x"),
                Field::ScrollY => scroll("y"),
                Field::MaxX => scroll("max_x"),
                Field::Caret => node["caret"].as_f64().unwrap_or(f64::NAN) as f32,
                Field::Length => node["length"].as_f64().unwrap_or(f64::NAN) as f32,
                Field::Zoom => node["zoom"].as_f64().unwrap_or(f64::NAN) as f32,
                Field::PanX => node["pan_x"].as_f64().unwrap_or(0.0) as f32,
                Field::PanY => node["pan_y"].as_f64().unwrap_or(0.0) as f32,
                Field::TrimStart => node["trim_start"].as_f64().unwrap_or(f64::NAN) as f32,
                Field::TrimEnd => node["trim_end"].as_f64().unwrap_or(f64::NAN) as f32,
                _ => scroll("max_y"),
            };
            let ok = match op {
                Op::Eq => (a - w).abs() < 0.005,
                Op::Ne => (a - w).abs() >= 0.005,
                Op::Lt => a < *w,
                _ => a > *w,
            };
            (ok, number(a))
        }
    };
    if ok {
        return Ok(());
    }
    let wanted = match want {
        Want::Text(w) => format!("{w:?}"),
        Want::Bool(b) => b.to_string(),
        Want::Num(n) => number(*n),
    };
    let field_name = format!("{field:?}").to_lowercase();
    Err(format!(
        "expected {key}.{field_name} {} {wanted}, but it is {actual}",
        op.as_str()
    ))
}

// ---- Snapshots ----

fn pretty_tree(tree: &Value) -> String {
    let mut text = serde_json::to_string_pretty(tree).expect("a tree is JSON");
    text.push('\n');
    text
}

/// Where two trees first differ, as a path and the two values; `None` when they are equal.
fn first_difference(golden: &Value, now: &Value, path: &str) -> Option<String> {
    if golden == now {
        return None;
    }
    match (golden, now) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, av) in a {
                match b.get(k) {
                    Some(bv) => {
                        if let Some(d) = first_difference(av, bv, &format!("{path}/{k}")) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}/{k} is gone (golden has {av})")),
                }
            }
            let new = b.keys().find(|k| !a.contains_key(*k))?;
            Some(format!("{path}/{new} is new ({})", b[new]))
        }
        (Value::Array(a), Value::Array(b)) => {
            for (i, (av, bv)) in a.iter().zip(b).enumerate() {
                if let Some(d) = first_difference(av, bv, &format!("{path}/{i}")) {
                    return Some(d);
                }
            }
            Some(format!(
                "{path} has {} children, the golden has {}",
                b.len(),
                a.len()
            ))
        }
        _ => Some(format!("{path}: golden {golden}, now {now}")),
    }
}

fn decode_png(bytes: &[u8]) -> Result<RgbaImage, String> {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let mut data = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("the picture is too large")?
    ];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err(format!(
            "expected 8-bit RGBA, found {:?} {:?}",
            info.color_type, info.bit_depth
        ));
    }
    data.truncate(info.buffer_size());
    // The `cICP` chunk of a picture drawn in Display P3 (primaries 12, the sRGB curve 13).
    let space = match reader.info().coding_independent_code_points {
        Some(c) if c.color_primaries == 12 && c.transfer_function == 13 => OutputSpace::DisplayP3,
        _ => OutputSpace::Srgb,
    };
    Ok(RgbaImage {
        width: info.width,
        height: info.height,
        data,
        space,
    })
}

/// How far a picture is from its golden.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PictureDiff {
    /// Pixels with a channel further than `CHANNEL_TOLERANCE` from the golden's.
    differing: usize,
    total: usize,
    /// The largest difference in any channel.
    worst: u8,
}

impl PictureDiff {
    fn share(&self) -> f64 {
        self.differing as f64 / self.total.max(1) as f64
    }
}

/// `None` when the sizes differ.
fn compare_pictures(golden: &RgbaImage, now: &RgbaImage) -> Option<PictureDiff> {
    if (golden.width, golden.height) != (now.width, now.height)
        || golden.data.len() != now.data.len()
    {
        return None;
    }
    let mut differing = 0;
    let mut worst = 0;
    for (a, b) in golden.data.chunks_exact(4).zip(now.data.chunks_exact(4)) {
        let d = a
            .iter()
            .zip(b)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        worst = worst.max(d);
        if d > CHANNEL_TOLERANCE {
            differing += 1;
        }
    }
    Some(PictureDiff {
        differing,
        total: golden.data.len() / 4,
        worst,
    })
}

fn read(path: &Path, what: &str, name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| {
        format!(
            "no golden {what} for `{name}` ({}: {e}); write it with WEFT_UPDATE_SNAPSHOTS=1",
            path.display()
        )
    })
}

fn snapshot(
    rt: &mut crate::RuntimeCore,
    name: &str,
    opts: &Options,
    report: &mut Report,
) -> Result<(), String> {
    if opts.goldens_need_bundled_font && weft_text::system_fonts() {
        return Err(
            "snapshots of the portable text engine are made with the bundled font alone: \
             run with WEFT_FONTS=bundled"
                .to_string(),
        );
    }
    let dir = &opts.snapshots;
    let png_path = dir.join(format!("{name}.png"));
    let tree_path = dir.join(format!("{name}.tree"));
    let old_tree_path = dir.join(format!("{name}.json"));
    let actual_png = dir.join(format!("{name}.actual.png"));
    let actual_tree = dir.join(format!("{name}.actual.tree"));
    let tree = tree_text::normalize(&rt.tree());
    let picture = if opts.pictures {
        Some(rt.snapshot()?)
    } else {
        report.pictures_skipped += 1;
        None
    };

    if opts.update {
        write(&tree_path, tree_text::encode(&tree).as_bytes())?;
        let _ = std::fs::remove_file(&old_tree_path);
        if let Some(image) = &picture {
            // A golden that has the same pixels is left as it is, so a change of the tree does
            // not touch the pictures that did not change.
            let same = std::fs::read(&png_path)
                .ok()
                .and_then(|b| decode_png(&b).ok())
                .and_then(|golden| compare_pictures(&golden, image))
                .is_some_and(|d| d.worst == 0);
            if !same {
                write(&png_path, &encode_png(image))?;
            }
        }
        let _ = std::fs::remove_file(&actual_png);
        let _ = std::fs::remove_file(&actual_tree);
        report.written += 1;
        return Ok(());
    }

    let mut problems = Vec::new();
    let (golden_tree, golden_path) = if old_tree_path.exists() && !tree_path.exists() {
        let tree = read(&old_tree_path, "tree", name).and_then(|b| {
            serde_json::from_slice::<Value>(&b).map_err(|e| {
                format!(
                    "the golden tree {} is not JSON: {e}",
                    old_tree_path.display()
                )
            })
        })?;
        (tree, &old_tree_path)
    } else {
        let tree = read(&tree_path, "tree", name).and_then(|b| {
            std::str::from_utf8(&b)
                .map_err(|e| e.to_string())
                .and_then(tree_text::decode)
                .map_err(|e| format!("cannot read the golden tree {}: {e}", tree_path.display()))
        })?;
        (tree, &tree_path)
    };
    match first_difference(&tree_text::normalize(&golden_tree), &tree, "") {
        None => {
            let _ = std::fs::remove_file(&actual_tree);
        }
        Some(d) => {
            write(&actual_tree, tree_text::encode(&tree).as_bytes())?;
            problems.push(format!(
                "the tree differs from {} at {d} (the tree now is in {})",
                golden_path.display(),
                actual_tree.display()
            ));
        }
    }
    if let Some(image) = &picture {
        let golden = read(&png_path, "picture", name).and_then(|b| {
            decode_png(&b).map_err(|e| format!("cannot read {}: {e}", png_path.display()))
        })?;
        let bad = match compare_pictures(&golden, image) {
            _ if golden.space != image.space => Some(format!(
                "the picture is in {:?} and the golden {} in {:?}",
                image.space,
                png_path.display(),
                golden.space
            )),
            None => Some(format!(
                "the picture is {}x{} px, the golden {} is {}x{}",
                image.width,
                image.height,
                png_path.display(),
                golden.width,
                golden.height
            )),
            Some(d) if d.share() > PICTURE_TOLERANCE => Some(format!(
                "{:.3}% of the picture's pixels ({} of {}) differ by more than {} in a channel, \
                 at most {:.1}% may (the largest difference is {}); golden {}",
                d.share() * 100.0,
                d.differing,
                d.total,
                CHANNEL_TOLERANCE,
                PICTURE_TOLERANCE * 100.0,
                d.worst,
                png_path.display()
            )),
            Some(_) => None,
        };
        match bad {
            None => {
                let _ = std::fs::remove_file(&actual_png);
            }
            Some(m) => {
                write(&actual_png, &encode_png(image))?;
                problems.push(format!(
                    "{m}; the picture now is in {}",
                    actual_png.display()
                ));
            }
        }
    }
    if problems.is_empty() {
        report.compared += 1;
        Ok(())
    } else {
        Err(format!("snapshot `{name}`: {}", problems.join("; ")))
    }
}

/// `text` with `\n`, `\t` and `\\` written out.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Option<Cmd>, String> {
        parse_line(line)
    }

    #[test]
    fn blank_lines_and_comments_are_nothing() {
        assert_eq!(parse(""), Ok(None));
        assert_eq!(parse("   "), Ok(None));
        assert_eq!(parse("  # press x"), Ok(None));
    }

    #[test]
    fn type_keeps_the_text_as_written() {
        assert_eq!(
            parse("type  a  b # not a comment "),
            Ok(Some(Cmd::Type(" a  b # not a comment ".into())))
        );
        assert!(parse("type").is_err());
    }

    #[test]
    fn key_takes_its_modifiers_in_any_order() {
        let Ok(Some(Cmd::Key(ev))) = parse("key a cmd shift") else {
            panic!("not a key");
        };
        assert_eq!(ev.key, "a");
        assert!(ev.mods.cmd && ev.mods.shift && !ev.mods.alt && !ev.mods.ctrl);
        assert!(parse("key a hyper").is_err());
    }

    #[test]
    fn expect_checks_the_field_against_the_operator() {
        assert!(parse("expect a w > 3").is_ok());
        assert!(parse("expect a w contains 3").is_err());
        assert!(parse("expect a text > 3").is_err());
        assert!(parse("expect a checked = maybe").is_err());
        assert!(parse("expect a w = wide").is_err());
        assert!(parse("expect a colour = red").is_err());
        assert!(parse("expect a text").is_err());
        assert_eq!(
            parse("expect a text = \" x \""),
            Ok(Some(Cmd::Expect {
                key: "a".into(),
                field: Field::Text,
                op: Op::Eq,
                want: Want::Text(" x ".into()),
            }))
        );
    }

    #[test]
    fn numbers_and_counts_are_checked() {
        assert!(parse("press-at 1").is_err());
        assert!(parse("press-at 1 2 3").is_err());
        assert!(parse("size 0 10").is_err());
        assert!(parse("tick -5").is_err());
        assert_eq!(parse("settle"), Ok(Some(Cmd::Settle)));
        assert!(parse("settle now").is_err());
        assert!(parse("snapshot ../x").is_err());
        assert!(parse("frobnicate").is_err());
    }

    fn picture(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage {
            width: w,
            height: h,
            data: rgba.repeat((w * h) as usize),
            space: OutputSpace::Srgb,
        }
    }

    #[test]
    fn small_differences_pass_and_large_ones_count() {
        let a = picture(10, 10, [100, 100, 100, 255]);
        let near = picture(10, 10, [108, 92, 100, 255]);
        assert_eq!(compare_pictures(&a, &near).unwrap().differing, 0);
        let mut far = a.clone();
        far.data[0] = 120;
        let d = compare_pictures(&a, &far).unwrap();
        assert_eq!((d.differing, d.total, d.worst), (1, 100, 20));
        assert!(d.share() > PICTURE_TOLERANCE);
        assert!(compare_pictures(&a, &picture(10, 11, [100, 100, 100, 255])).is_none());
    }

    #[test]
    fn the_first_difference_names_a_path() {
        let a = serde_json::json!({"children": [{"w": 1.0}, {"w": 2.0}]});
        let b = serde_json::json!({"children": [{"w": 1.0}, {"w": 3.0}]});
        let d = first_difference(&a, &b, "").unwrap();
        assert_eq!(d, "/children/1/w: golden 2.0, now 3.0");
        assert!(first_difference(&a, &a, "").is_none());
    }

    #[test]
    fn a_picture_survives_the_round_trip_through_png() {
        let a = picture(3, 2, [1, 2, 3, 255]);
        assert_eq!(decode_png(&encode_png(&a)).unwrap().data, a.data);
    }

    #[test]
    fn a_picture_in_display_p3_says_so_in_its_file_and_is_not_an_srgb_one() {
        let srgb = picture(3, 2, [1, 2, 3, 255]);
        let p3 = RgbaImage {
            space: OutputSpace::DisplayP3,
            ..srgb.clone()
        };
        assert_eq!(
            decode_png(&encode_png(&srgb)).unwrap().space,
            OutputSpace::Srgb
        );
        let back = decode_png(&encode_png(&p3)).unwrap();
        assert_eq!(back.space, OutputSpace::DisplayP3);
        assert_eq!(back.data, p3.data);
    }
}
