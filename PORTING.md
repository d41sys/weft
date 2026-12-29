# Putting weft on another system

`core`, `gfx`, `edit`, `md`, `anim` and `base` know no system. Two crates do: `weft-platform` (the window and what surrounds it) and `weft-text` (fonts and text). A test (`core/tests/boundary.rs`) fails when any other crate names `objc2`, `core_text` or `target_os`. Each has one module per system behind `cfg(target_os)`: `weft-text` puts a `Backend` trait in front of its engines (`coretext/`, `portable/`); `weft-platform` keeps macOS in `cfg(target_os = "macos")` modules, the desktop systems' in `desktop/` and `input/ime.rs`, the phones' in `mobile/` and `input/ios.rs`, and a page in `web/` behind `cfg(target_family = "wasm")` (its mapping from the page's events, `browser.rs`, is plain Rust built everywhere, so the tests run on the desktop).

## What a host answers

Each item is a call on `Scene` or a function of `weft-platform`; a system that has no answer returns nothing or an `Err` that says so, and the support table in the README says which do.

| Item | Where | If the system has none |
|---|---|---|
| Window and frame | `Scene::window_options`, `panel::prepare` | options are ignored |
| Resize | `Scene::resize`, `Surf::resize` | |
| Display scale change | `Scene::resize` (scale), `ScaleFactorChanged` | |
| Clipboard | `system::clipboard_read/write` | empty item |
| Preferred languages | `locale::preferred` (read when a window opens and on each `Settings` event), `Scene::set_locales` | an empty list: the app's first language and plain digits |
| Wide colour | `SystemSettings::wide_color`, `Surf::set_wide_color` (the surface's `DisplayP3` colour space) | the surface stays sRGB |
| Drag | `Scene::files_dropped`, `files_left`, `files::pointer_in` | `None`: the last known place |
| Tray | `menu::Tray`, `dock::StatusItem` | not shown |
| Notifications | `notify::post`, `request_permission`, `on_response` | `Err(Unsupported)`; the badge still works |
| Credentials | `credentials::set/get/delete` (blocking: call off the main thread) | `Err(CredentialError::Unsupported)` |
| Single instance, links and files opened with the app | `instance::acquire`, `launch::on_open`, `claim_scheme` | `Err` that says why; the program runs alone |
| Close request, quit request and its reason | `Scene::close_requested`, `quit_requested(reason)`, `lifetime::on_quit_request` | the window closes; a quit is a `User` quit |
| Sleep and wake | `power::on_power` | returns `false`: no handler |
| Launch at login | `login::set_launch_at_login` | `Err` that says why |
| Dock menu, Window menu | `Scene::dock_menu`, `menu::Entry::Windows` | not shown |
| Materials, title bar, traffic lights | `Scene::materials`, `window_options`, `drag_region_at`, `chrome_sys` | options ignored; the theme colour is drawn |
| Size limits, aspect, remembered place, state | `Scene::limits`, `window_info`, `chrome::load/store` | the window is not limited; the state stays at its default |
| Input method | `Scene::ime_*`, `input` | keys are keys |
| Accessibility | `Scene::a11y_*`, `a11y::Tool` | no tree is built |
| Spelling | `spell` | no speller |
| Video, sound, microphone | `weft_platform::media::system()` (a `Backend`: `VideoDecoder`, `AudioPlayer`, `Recorder`) | `Unsupported` on every call; a frame a decoder cannot hand over as a surface is copied (`NativeTexture::copy`) |
| Fonts | `weft_text::Backend` | the bundled font |
| Menu bar, hot keys, file panels, links, reduced motion | `menu`, `hotkey`, `files`, `system` | see the README |
| Fonts the system has no files for | `Scene::add_font` | the bundled font |
| Safe area, soft keyboard height | `WindowInfo::safe_area`, `keyboard` (`Cx::safe_area`, `Cx::keyboard`) | zero |
| Back button | `Scene::back` (`Window::on_back`) | `false`: not taken |
| Which touches drag | `Scene::touch_drags` | `false`: a touch scrolls or taps |
| Share sheet | `files::share_text` (`Act::share`); `files::can_share` says whether there is one | `false` |
| Look Up | `files::look_up` (`Act::look_up`); `files::can_look_up` says whether there is one | `false`: the menu of selected text does not offer it |

## Scripts a host runs

`core/scripts/host/*.weft`, run by `core/tests/host.rs` on every system: a resize during an animation, a scale change, a dead key followed by a space, a composition ended by Enter, an idle window drawing no frames. Each says in its comments which events of a host become which lines. They run against the runtime, so they check what the runtime does with what a host sends; that a host sends it is for the host's author to check against each script.

## Android and iOS

The phones are two more hosts of the same loop (`platform/src/scene.rs`): the same window library, the same GPU library, the same runtime. What is different is the screen, the fingers and the keyboard, and each of those is a module of plain Rust with tests, so the part that does not need a phone runs on every desktop in CI. The code that does need one is in `platform/src/mobile/{android,ios}.rs` and `platform/src/input/{ime,ios}.rs`.

| What | Where | How |
|---|---|---|
| Touch | `touch.rs` (`Panel`) | A phone's fingers are not a mouse and the runtime is told what a mouse would have done. A finger that lifts inside 10 px is a tap (move, press, release, leave; two close together are a double tap); one that goes past it is a scroll (`wheel_input` in pixels) that goes on after the finger lifts, slowing by an exponential of the real time so frames of any length cover the same distance; one that rests 0.5 s is a context click and a haptic tick. What the scene says a finger drags (`Scene::touch_drags`: an `on_drag`, the field that has the focus, a zoomable picture) is pressed at once and followed, and a second finger makes a pinch and a rotation (`gesture::Touches`). The host gives it the clock (`Panel::wake`) and steps the fling from the frame. |
| Safe area | `insets.rs`, `WindowInfo::safe_area` | The window is the whole screen. iOS: the window library's inner rectangle is the safe area and its outer size the screen, so the insets are the difference, and the surface is made on the outer size (`gpu::surface_size`). Android: `getRootWindowInsets` through JNI (bars, cutout) in physical px. The keyboard is a height: iOS `UIKeyboardWillChangeFrameNotification`, Android the system inset minus the stable one. The manifest uses `adjustNothing` so the window is not resized for it. |
| Soft keyboard | `softkeys.rs`, `input/ios.rs`, `input/ime.rs` | iOS: a one-pixel view of the program's own, the first responder while a field takes text, answers `UITextInput` from `Scene::ime_*` (UTF-16 places, marked text, replacement ranges), and is told when the app changed the field. Android: `GameActivity`'s text state is a document; the host reads it after each turn of the loop, turns the difference to the last one into `ime_marked`, `ime_insert` and `ime_unmark` (`softkeys::edits`), and gives the keyboard back what the field made of it. A keyboard's first report is the document it was given and changes nothing. |
| Back button | `Scene::back` | The key reaches the host as `BrowserBack`. An open menu or dialog takes it, then `Window::on_back`; when nothing does, the host moves the task to the background. |
| Background | `Host::suspended`, `resume_windows` | Nothing is drawn while the app is in the background (iOS refuses GPU work; Android destroys the surface). On Android the surface is made again from the window (`Surf::rebuild`) when it returns. |
| Text | `weft_text` portable | Android has no font directory the font database knows: `/system/fonts` and the other folders the system keeps fonts in are loaded, and Roboto, Noto Serif and Roboto Mono stand for the generic families. iOS uses CoreText as macOS does. |
| Unsupported | `platform/src/mobile/` | Menu bar, tray, hot keys, more than one window, file drag-out, notifications, credentials, file panels, single instance, launch at login: an `Err`, `false` or nothing, as the README table says. |

**Building.** `rustup target add aarch64-linux-android aarch64-apple-ios aarch64-apple-ios-sim`. Android needs the NDK (`ANDROID_NDK_HOME`): `. scripts/android-env.sh` points cargo at its linker, then `cargo build -p weft-mobile --lib --release --target aarch64-linux-android` makes `libweft_mobile.so`, with `android_main` in it (`weft_platform::mobile_main!`). `GameActivity` is Java, which an APK carries: a Gradle project with the `androidx.games:games-activity` dependency, the library in `lib/arm64-v8a/` and `mobile/android/AndroidManifest.xml` makes the app; none is in the repository. iOS needs Xcode: `scripts/bundle-ios-sim.sh` builds the program for the simulator and puts it in `dist/WeftMobile.app` with an `Info.plist`; a device wants the same with `WEFT_IOS_TARGET=aarch64-apple-ios` and a signature.

**What to look at first on a device.** None of this has run on one.
- Android: that `getRootWindowInsets` answers once the window is up and the keyboard inset follows the keyboard; that `GameActivity`'s text state indexes by UTF-8 bytes as `softkeys` assumes, and that a suggestion's replacement and a deletion arrive as the edits the tests show; that `BrowserBack` is the back gesture too (with predictive back off); that the surface is made again after the app returns; that `/system/fonts` is readable by the app and the families named are there.
- iOS: that `inner_position` and `inner_size` are the safe rectangle in the orientation the phone is in, and the surface covers the screen; that the keyboard view becomes the first responder and its `UITextInput` answers are enough for the system (a missing method is a crash with the name in the log); that marked text from a Japanese keyboard ends as one change; that a hardware keyboard's shortcuts reach the scene (the window library's view gets them only while it is the first responder, which a field takes away).
- Both: the momentum of a fling against the platform's (the friction and the slop are constants of `touch.rs`), a long press on a text field, and the accessibility tree with TalkBack and VoiceOver.

## Hazards seen on Windows and Linux hosts

| Hazard | What the code does | Guard |
|---|---|---|
| Live resize (Windows runs its own loop while an edge is held) | `Resized` draws at once, in the event | `host.rs` `a_resize_during_an_animation`; the held loop itself is not tested |
| Caption theming | `sync_appearance` sets the window theme from the scene | none |
| Fractional scale (125 %, 150 %; Wayland) | scale is an `f32`, sizes stay logical | `host.rs` `a_change_of_scale` |
| Portal prompts (a dialog that waits on another process) | dialogs run on a thread of their own; `done` is called from it | none |
| Fallback fonts | per-script faces by a family list, then a whole-database scan, then the bundled font | `weft-text` portable tests (`unknown_families_fall_through…`); `rich.rs` `mixed_scripts_…` with system fonts in CI |
| Right-to-left text and caret movement | CoreText takes the paragraph's base direction from a paragraph style; the portable engine forces the bidi base level; carets move by `move_visual` on the layout's lines | `text/tests/direction.rs`; `core/tests/direction.rs`; `gallery/scripts/rtl.weft` (pictures on CoreText only, trees on both) |
| Double decorations (the compositor and the app both draw a frame) | `borderless` sets `with_decorations(false)`; the app draws its own | none |
| AltGr arrives as Control and Alt | `key_event` treats Control+Alt with a typed character as text | none (needs a winit event) |
| A dead key followed by a space | winit gives the accent as the key after it | `host.rs` `a_dead_key_and_a_space` |
| Media Foundation needs COM and its own startup | `media::win` starts both once, behind a `LazyLock`, on the thread that first asks | none (needs Windows) |
| A frame from the media engine is a D3D11 surface the window's device does not own | it is copied through a staging texture to memory and uploaded as a frame of its stream | `platform/tests/video_frames.rs` (the upload); the engine itself is not run |
| The microphone has no per-app question on Windows | `Permission::Undetermined` cannot be asked: a capture that the privacy setting refuses is `Denied` | none (needs Windows) |
| No media library on Linux | `media::none`: every call is `Unsupported` and the video element shows its poster | `core/tests/media.rs` `a_system_without_a_microphone_fails_as_unsupported` |
| An input method that ends a composition with Enter | the host drops keys the method took (`Process`) | `host.rs` `a_composition_ended_by_enter` |

None of the Windows and Linux paths has been run on a real session by the author of this note; the guards above are headless.

## The web

`weft-platform` builds for `wasm32-unknown-unknown`, where `run_scene` draws on a `<canvas>` of the page. The window library's web backend gives the canvas, pointer, wheel and key events and the display scale; the GPU is requested before the loop starts (WebGPU if the page has it, else WebGL2), so `run_scene` returns at once and the scene runs from the page's events. What the host answers there differs from a desktop in these ways:

| Item | On a page |
|---|---|
| Window | one: the page's `<canvas id="weft">` (made to fill the page if there is none); `size` and `window_options` are ignored, and a second window is an `Err` |
| Resize, display scale | the canvas's size in device pixels, and `devicePixelRatio`, from the window library's observers |
| Fonts | no system font files: the bundled font, and the TTF or OTF files the canvas's `data-fonts` names (fetched before the window opens, handed to `Scene::add_font`; `Runtime::register_font` does the same for an app that fetches its own) |
| Input method | a hidden `<textarea>` placed at the caret takes the focus while a text field has it: its composition events become marked text and a commit (`browser::composition_update`, `composition_end`), its `input` events text from a virtual keyboard; keys the input method has (`isComposing`, key code 229) are not keys |
| Clipboard | the page's asynchronous clipboard API, which cannot be asked for an answer at once: the host keeps the last it knows (from a copy, a completed read or a paste event) and refreshes it on a paste chord, which is held back until the read has been answered, so a paste is whole. A read the scene makes at any other time answers with what is known and refreshes in the background; a menu paste may need a second try. A copy is done inside the key event, as the browser demands. Text, HTML and PNG; the person's leave may be asked |
| Files | a file chosen in the chooser or dropped is read into memory (up to 256 MB held) and has the path `/browser-files/<n>/<name>`, which `weft_platform::read_file` opens (and the pictures do); there is no save panel (`save_panel` answers `None` at once) and no file system |
| Pictures | decoded on the thread that asks, when a thread cannot be started |
| Files of a server | `page_fetch` (on the web alone) hands the app the bytes of an address, through the browser's `fetch` and its cache; the server has to let the page read them (CORS) |
| Links | `open_url` opens a new tab; a pop-up blocker can stop one that is not made by a key or a click |
| The page's address | what comes after its `#` is read by `page_address`, written by `Act::show_address` and heard by `Runtime::on_address`; the browser keeps the history, and `Act::travel` moves along it. Other systems have none: `page_address` is `None` |
| Colour scheme, reduced motion | `prefers-color-scheme` and `prefers-reduced-motion`, watched for changes |
| Tray, badge, hot keys, menu bar, panels, spelling | the answers of Windows and Linux (`Unsupported`, `Err`, no speller) |
| Accessibility | the window library has no adapter for a page, so `web/a11y.rs` carries out what `mirror.rs` (plain Rust, tested natively) makes of each `TreeUpdate`: a container after the canvas, placed over it, that cannot be seen and takes no pointer, holding an element for each node (role and ARIA attributes, among them the grid's `aria-rowcount`, `aria-colcount`, `aria-rowindex` and `aria-colindex`, and `aria-sort` and `aria-activedescendant`; name, state, places in px) and two live regions for announcements. It is made when the window opens and filled when a screen reader presses the first button in it (`data-a11y="on"` on the canvas fills it at once, `"off"` leaves it out). A click, a focus or a custom action's button on an element is an `ActionRequest`; a key typed with the page's focus on an element is sent on to the canvas |

| Video, sound, microphone | `<video>` and `<audio>` elements the page does not show: a frame goes to the GPU with `copy_external_image_to_texture` from the element (a canvas copy where the browser refuses); the file's text tracks are the captions; the microphone is `getUserMedia` read as PCM and kept as WAV; a page that was not given leave answers `Denied` |

Hazards:

| Hazard | What the code does | Guard |
|---|---|---|
| The microphone is asked in a secure context only | a page served over plain HTTP gets `Denied` | none (needs a browser) |
| The browser's own paste needs the key event not stopped | a capture listener on the page takes the paste chord before the canvas's handler, which would stop the key | none (needs a browser) |
| A key typed while an input method composes | `DomKey::composing` keeps it from the scene | `browser.rs` tests |
| The canvas is drawn at its device-pixel size, which the observers report after the first frame | the scene is told the size and the scale that came with the window | none |
| WebGL2 has no storage buffers | clip sets and gradient stops are in textures read by `textureLoad` on every GPU API | the gallery's pictures, compared on the desktop GPU |
| A page that loses the focus may find another clipboard | the known clipboard is dropped when the page is blurred | none |
| A panic ends the scene without a trace | a hook writes the message to the console | none |
| A screen reader's focus on an element takes the page's focus from the canvas | the key events of the element are copied to the canvas, and the element's focus is not sent back as a request when the host itself gave it (a flag, set before `focus()`) | `mirror::tests` for the requests; not heard on a real reader |
| A text field's text is read from an element, but the keyboard is in the page's text input | the input is named by the field while the field is focused and hidden from readers otherwise; its content is empty, so the text of the field is read from the field's element | none: a person has to check it with a screen reader |
| The tree is updated for each frame that changes it | `Tree::apply` gives only the operations for what differs: nodes sent unchanged make none, a moved node is moved and not made again | `mirror::tests` |

The gallery is the example: `scripts/build-web.sh` builds it and runs `wasm-bindgen`; `gallery/web/index.html` is the page. For an app of your own, build the `wasm32-unknown-unknown` binary, run `wasm-bindgen --target web --no-typescript`, and load the module from a page that has a `<canvas id="weft">` sized by its style and calls the module's default export. `main` runs when the module is initialised, and `std::env::args` is empty.

`make web` builds the gallery and opens every page of it in headless Chrome; CI runs it on a Mac.

Not run: a browser on Windows or Linux, a touch screen, an input method of a real keyboard (composition events were sent by script), a real drag from outside the browser (drag events were sent by script), and WebGPU on any GPU but the one of a Mac.
