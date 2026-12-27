# Roadmap

weft is a small engine for an app drawn on the GPU. A screen is Rust code: a function from the app's state to a tree of elements. The first app it must carry is a chat app for bots, with long conversations, a sidebar, forms, dialogs and a message box that works with every keyboard. This roadmap records the design, what has landed on main at `ba171fa`, and the evidence still needed. The [README](README.md) describes the API and host support in detail; [PORTING](PORTING.md) records host hazards and checks.

## The design

- **A screen is a function.** `view(&State, &Cx) -> El<State>` builds a tree of elements. The app's state is plain Rust; a handler gets `&mut State`.
- **The tree is kept between frames.** Keys preserve motion, scroll and focus across updates and allow layout and shaped text to be reused. Several damage rectangles limit redraw, and the paint of a part that did not change is kept.
- **The look is tokens.** A theme supplies colour, size, type and motion, with light and dark values that can change while the app runs.
- **Meaning is said once.** An element's role, name and state serve assistive tools, tests and scripts alike.
- **Every screen can be checked without a display.** Scripts drive events on a fixed clock and check pictures, trees and state.
- **Small, with macOS as the reference.** Other hosts share the engine but require their own integration and human checks.

## Where it stands on main

The code-built tree replaced the old markup and stylesheet front. The gallery and its scripts cover the core. Scrolling, virtual long lists, fields and composition, rich text, Markdown, tables, code colour, streaming text, and selection across elements have landed. So have overlays, controls, pictures, menus, files, multiple windows, system integration, accessibility semantics, localization, and media APIs. These are implementation and test states, not proof that the first app has shipped or that every host has been exercised in a real session. See the [README](README.md) for the capability and support matrix.

The host boundary and headless scripts are described in [PORTING](PORTING.md). macOS remains the reference. Windows and Linux paths build and have headless tests; real desktop sessions remain unchecked. The web has run in a headless browser with both GPU APIs. Real browser input methods, outside drag and screen readers remain unchecked. Android CI links the example library. On iOS, CI launched the example in a simulator and found the same process running about 80 seconds later. That proves launch, not interaction. Neither host has been tested on a phone; touch, keyboard composition, accessibility and lifecycle still need device checks.

Video, sound and recording are implemented through host backends and a fake backend for headless scripts. Linux, Android and iOS answer `Unsupported` for media; their presence in the shared API does not make playback or recording available there. The [support table](README.md#systems) gives the per-host behavior.

## Remaining work

1. Carry the first chat app end to end: a 6,000-message conversation, streaming reply, cross-message selection and paste, every screen driven by a script, and a message box used with real input methods.
2. Measure that app against the goals below in a reproducible release build and scrolling run. The list and rendering design aims to bound work by visible content, but the goals are not reported measurements.
3. Run real sessions on Windows and Linux and resolve the host hazards in [PORTING](PORTING.md), including input methods, resize, dialogs, fonts, media and accessibility.
4. Check the web with real keyboards, outside drag, screen readers and additional browsers and GPUs. Check both phone hosts on a device, including safe area, soft keyboard, background and return, touch, and accessibility. The [device checklist](PORTING.md#android-and-ios) names the first checks.
5. Keep improving the engine after the app proves it: frame cost reporting, drawing and text quality, system settings, international text, and component behavior where the app exposes a gap.

## Measures weft is held to

These are goals for the first app, not measurements established by this roadmap. Record the environment, workload and result when each is checked.

| Measure | Goal |
|---|---|
| Memory with a 6,000-message conversation open | under 100 MB |
| Slowest frame while scrolling it | under 4 ms of CPU |
| Elements alive for it | a few hundred, whatever its length |
| A release binary of the first app | under 15 MB |
| Crates in a release build of the first app | under 250 |
| Lines of the engine | under 60,000 |
| Screens with a script in the gate | all |

## Scope

Screens are code and the look is tokens. Markdown includes native rendering for supported diagrams and maths; media elements use host playback backends where available. A general-purpose scripting runtime, static HTML export from a running app and app-specific editors are outside the current plan. New work should include a script or test that shows the behavior, with real host checks where headless evidence cannot establish it.
