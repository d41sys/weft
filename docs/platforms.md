# Platform Support

macOS is the reference host. Windows, Linux (X11 and Wayland), the web, Android, and iOS share the same engine, runtime, and renderer. Features provided by the windowing layer (windows, resize, display scale, drag and drop, IME, accessibility) work across targets; platform-specific gaps return `None`, `false`, an empty list, or a descriptive `Err`.

For host hazards and porting checklists, see [PORTING.md](../PORTING.md).

## Feature matrix

| Capability | macOS | Windows | Linux (X11 / Wayland) | Web | Android | iOS |
|---|---|---|---|---|---|---|
| GPU backend | Metal | DX12 (Vulkan) | Vulkan (GLES) | WebGPU, else WebGL2 | Vulkan (GLES) | Metal |
| Text engine | CoreText | Portable | Portable | Portable (bundled + page fonts; no system fonts) | Portable (`/system/fonts` + bundled font) | CoreText |
| Window, resize, display scale | Yes | Yes | Yes (Wayland fractional scale) | Single canvas sized by page; live `devicePixelRatio` | Single full-screen activity; system density; rotation triggers resize | Single full-screen surface; system scale |
| Input methods (IME) | Full (marked text, replacement ranges) | Preedit & commit via `Ime` events (no replacement ranges) | Same as Windows | Hidden text input for marked text & commit (no replacement ranges) | Soft keyboard via `GameActivity` text state (untested on device) | Soft keyboard via custom `UITextInput` view (untested on device) |
| Primary shortcut modifier | Command | Control | Control | Command on Apple OS, else Control | Control (hardware keyboard) | Command (hardware keyboard reaches fields as text only) |
| Table / tree key habits (`Act::apple_keys`) | Apple (Enter edits, Cmd+Up/Down, Opt+Left/Right) | Standard (Enter opens, F2 edits, `*` `+` `-`) | Standard | Based on `navigator.platform` | Standard (hardware keyboard) | Apple (hardware keyboard) |
| Accessibility | VoiceOver (AccessKit) | UI Automation (AccessKit) | AT-SPI (AccessKit) | Hidden DOM mirror enabled via first screen-reader button (`data-a11y="on"\|"off"` on canvas) | `accesskit_winit` Android adapter (`GameActivity`; untested with TalkBack) | `accesskit_winit` iOS adapter (untested with VoiceOver) |
| Clipboard text & HTML | Yes | Yes | Yes (Wayland needs data-control protocol, else XWayland) | Browser Clipboard API (asks permission; external paste may need retry) | Text; HTML written alongside text, read as text | Text; HTML written alongside text, not read |
| Clipboard image & files | Yes | Yes (one form with text) | Same as Windows | Image yes; files no | No | No |
| Clipboard RTF | Read | No | No | No | No | No |
| File dialogs | Native sheet | Common dialogs (untied) | Desktop portal (untied) | Open: browser chooser; Save: cancelled immediately | Cancelled immediately | Cancelled immediately |
| File drop onto window | Yes | Yes | X11 yes; Wayland no | Yes (held in memory; read via `weft_platform::read_file`) | No | No |
| Pointer during external drag | Yes | Yes | Last known position | Yes | No | No |
| Typed drops (`DropPayload`) & rejection | Files, plain text, URLs, PNG/TIFF | Files, Unicode text, URLs, PNG & 24/32-bit bitmaps | Paths on X11 only | Files, plain text, URLs; single PNG/JPEG/GIF/WebP as picture | No | No |
| Drag file / image out of window | Yes (dragging session; images as PNG) | Yes (shell drag; images as PNG) | No (`Unsupported`) | Yes (`DownloadURL`, `text/uri-list`, `text/plain`) | No (`Unsupported`) | No (`Unsupported`) |
| Reveal in file manager / open folder | Finder | Explorer | D-Bus file manager, else opens folder | No (`false`) | No (`false`) | No (`false`) |
| Quick file preview (`Act::preview_file`) | Quick Look (`qlmanage`) | No | Sushi (if installed) | No | No | No |
| System file icon (`Picture::file_icon`) | Finder icon | Shell 32 px icon | Fails | Fails | Fails | Fails |
| Exclude from recent files (`recent(false)`) | Opens in start/home folder; sidebar stays | `FOS_DONTADDTORECENT` | N/A | N/A | N/A | N/A |
| Decoded image formats | PNG, JPEG, GIF, WebP, HEIC | PNG, JPEG, GIF, WebP | PNG, JPEG, GIF, WebP | PNG, JPEG, GIF, WebP | PNG, JPEG, GIF, WebP | PNG, JPEG, GIF, WebP |
| Pinch, rotate, smart zoom | Trackpad | Touch screen (two fingers; no precision touchpad events) | No | Ctrl+wheel and Safari gesture events | Two fingers (no smart zoom) | Two fingers (no smart zoom) |
| Open external URL | Yes | Yes | Yes (`xdg-open`) | New tab | Yes (`ACTION_VIEW`) | Yes (`UIApplication`) |
| Reduce motion | Yes | Yes | GNOME (`gsettings`) | CSS media query | Yes (animation scale 0) | Yes (accessibility setting) |
| Live `SystemSettings` (text scale, contrast, transparency, accent, wide colour) | All (workspace settings, `controlAccentColor`, colour space) | All except wide colour | Portal (`org.freedesktop.appearance`); no wide colour | Media queries, root font size, `AccentColor`, `(color-gamut: p3)` | Text scale (`fontScale`) only | Contrast & transparency only |
| Display P3 wide colour | Yes (when display is P3) | No (sRGB surface) | No (sRGB surface) | Yes (canvas `display-p3` when gamut is P3) | Yes (when supported) | Yes (`displayGamut`) |
| Preferred locales (`weft_platform::locale`) | `NSLocale.preferredLanguages` (live) | User UI languages (refreshed on focus) | `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG` (read once) | `navigator.languages` (live) | `Configuration.getLocales` (refreshed on focus) | `NSLocale.preferredLanguages` (live) |
| Double-click time & wheel lines | System values | System values | Defaults (`0.5 s`, `120 px`) | Defaults (`0.5 s`, `120 px`) | Default (`0.5 s`) | Default (`0.5 s`) |
| Frame pacing & VSync (`Pacing`, `max_fps`) | Yes (ProMotion 120 Hz via display link) | Yes | Yes | Controlled by `requestAnimationFrame` | Yes | Yes |
| GPU device-loss recovery | Yes | Yes | Yes | WebGPU (live test pending) | Yes | Yes |
| Release GPU memory when hidden | Yes | Yes | Yes | No | Vulkan (GLES) | Metal |
| Menu bar | Native | Native window menu; host handles chords | None; host handles chords | None; host handles chords | None (`Unsupported`) | None (`Unsupported`) |
| Window level, borderless, placement | Yes | Always-on-top, borderless, placement | X11 yes; Wayland compositor-managed | No | No | No |
| Non-activating panel window | Yes | Opens inactive only | Same as Windows | No | No | No |
| Status item & Dock badge | Yes | No | No | No | No | No |
| System-wide hotkeys | Yes | No (`Err`) | No (`Err`) | No (`Err`) | No (`Err`) | No (`Err`) |
| Spell checking & suggestions | Yes (`NSSpellChecker`) | No | No | No | No | No |
| Look Up (`Act::look_up`) | Dictionary (`dict://`) | No | No | No | No | No |
| Interactive notifications | Yes (requires app bundle) | Toasts under app ID | D-Bus notifications | Web `Notification` (click only) | No (`Unsupported`) | No (`Unsupported`) |
| Video, sound, microphone | AVFoundation (zero-copy Metal textures, captions, mic) | Media Foundation (one CPU copy, no captions) + WASAPI mic | No (`Unsupported`; no media library linked) | `<video>`/`<audio>` + `getUserMedia` | No (`Unsupported`) | No (`Unsupported`) |
| Credentials store (`weft::credentials`) | Keychain | Credential Manager | Secret Service (D-Bus) | No (`Unsupported`) | No (`Unsupported`) | No (`Unsupported`) |
| Single instance | Yes | Yes | Yes | No (`Err`) | No (`Err`) | No (`Err`) |
| URL schemes & file associations | Bundle `Info.plist` (runtime claim returns `Err`) | Registry & CLI args | Desktop entry & CLI args | No (`Err`) | Manifest only (`Err`) | `Info.plist` only (`Err`) |
| Refusable close request | Yes | Yes | Yes | No | No | No |
| Quit reason (`User`, logout, shutdown, restart) | All | `User` only | `User` only | No | No | No |
| Sleep & wake events | Yes | Yes | Yes (`logind`) | No | No | No |
| Launch at login | LaunchAgent | Registry | Autostart entry | No (`Err`) | No (`Err`) | No (`Err`) |
| Dock menu & Window menu list | Yes | No | No | No | No | No |
| Native window materials & reduce transparency | Yes | Theme colour fallback | Theme colour fallback | Theme colour fallback | Theme colour fallback | Theme colour fallback |
| Full-size content & traffic light insets | Yes | No (inset 0) | No (inset 0) | No | Full-screen (use safe area) | Full-screen (use safe area) |
| Custom title-bar drag / zoom region | Yes | Yes | Yes (Wayland compositor move) | No | No | No |
| Center, min/max size, aspect ratio | Yes (native aspect) | Yes (aspect on resize) | Yes (aspect on resize) | No | No | No |
| Remembered geometry & display | Yes | Yes | Yes (Wayland omits position) | No | No | No |
| Self-drive (`WEFT_SELF_DRIVE`) | Yes | Refused | Refused | Refused | Refused | Refused |
| Touch gestures (tap, long press, momentum scroll, pinch/rotate) | Mouse & trackpad | Mouse & touch | Mouse | Mouse & touch | Yes (`touch`) | Yes (`touch`) |
| Safe area & soft keyboard insets | 0 | 0 | 0 | 0 | `WindowInsets` | Safe rect & keyboard frame |
| Back button (`Window::on_back`) | None | None | None | None | Hardware/gesture back key | None |
| Share sheet (`Act::share`) | No | No | No | No | `ACTION_SEND` (text) | Activity view (text) |
| Long-press haptic tick | No | No | No | No | Yes | Yes |
| Light / dark scheme following | System | System | System | CSS media query | System (refreshed on focus) | System |

## Verification status notes

- **Android and iOS** compile and have headless unit/script tests for touch mapping, safe areas, and soft-keyboard composition (`platform/src/touch.rs`, `insets.rs`, `softkeys.rs`, `core/scripts/host/phone-*.weft`), but have **not yet been run on a physical device, emulator, or simulator**. See [PORTING.md](../PORTING.md) for the first-device checklist.
- **Windows and Linux** windowing and OS integration paths beyond compilation and headless tests have not yet been verified in live desktop sessions.
- **Web:** CI builds the gallery and opens every page of it in headless Chrome on Linux, with WebGPU on a software GPU (`make web`). It fails on a warning or an error in the console; it does not look at the pictures. WebGL2 was verified manually in a headless browser.

## Screen-reader manual verification checklist

Automated scripts verify the accessibility tree structure, but real assistive tools have not yet been tested manually across platforms:

| Platform | Tool | Manual checks required |
|---|---|---|
| macOS | VoiceOver | Conversation `Feed` with `a11y_items` reports `"item n of m"` skipping day dividers; headings and landmarks appear in rotor with levels/names; custom message actions run via VO-Cmd-Space; streamed replies read paragraph-by-paragraph without repeats or focus jumps; `focus_when_disabled` controls are reachable via Tab and VO cursor and announced dimmed; tooltip-only controls read their tooltip; scroll areas and bars announce; VO press activates list options; menu buttons announce popup state. |
| Windows | Narrator, NVDA | Same checks via UI Automation: set size/position, heading levels, landmarks, custom actions, live announcements, disabled controls in Tab order, list option press. |
| Linux | Orca | Same checks via AT-SPI on GNOME (X11 and Wayland). |
| Web | NVDA (Firefox/Chrome), JAWS (Chrome), VoiceOver (Safari), mobile TalkBack / VoiceOver | First focusable control enables the hidden DOM tree; virtual cursor reads identical roles/names/states; app focus and reader focus stay synchronized without loops or dropped keys; custom action buttons, clicks, and field names work; polite/assertive live messages speak once (repeated messages append a non-breaking space); mobile touch exploration aligns over the canvas. |
