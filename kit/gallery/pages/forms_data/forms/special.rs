//! Special inputs: PasswordStrength, ShortcutRecorder, SignaturePad, FileDropzone,
//! AlignmentMatrix, Transfer and SortableList.

use std::rc::Rc;

use weft::{Act, Cx, El, FileChoice, Mods, OpenOptions, Runtime};
use weft_kit::{
    AlignPos, AlignmentMatrix, FileDropzone, FileDropzoneLabels, PasswordStrength, ShortcutChord,
    ShortcutRecorder, ShortcutRecorderModel, SignatureModel, SignaturePad, SortableItem,
    SortableList, StrengthScore, Tag, TextInput, Transfer, TransferItem, TransferModel, UploadFile,
};

use super::{line, readout, stack};
use crate::App;
use crate::doc::{DocPage, Example};

/// The tag of the open panel the dropzone asks for.
const PANEL: &str = "file-dropzone";

/// What the special pages keep.
pub struct SpecialState {
    pub password: String,
    pub revealed: bool,
    pub shortcut: ShortcutRecorderModel,
    pub signature: SignatureModel,
    pub signed: u32,
    pub files: Vec<UploadFile>,
    pub dragging: bool,
    pub align: AlignPos,
    pub members: Vec<String>,
    pub transfer: TransferModel,
    pub steps: Vec<(&'static str, &'static str)>,
}

impl Default for SpecialState {
    fn default() -> SpecialState {
        SpecialState {
            password: "correct horse".into(),
            revealed: false,
            shortcut: ShortcutRecorderModel::new(Some(ShortcutChord::new(
                Mods {
                    cmd: true,
                    shift: true,
                    ..Mods::default()
                },
                "P",
            ))),
            signature: SignatureModel::new(),
            signed: 0,
            files: vec![
                UploadFile::new("brief.pdf", "1.2 MB").progress(1.0),
                UploadFile::new("hero.png", "840 KB").progress(0.45),
            ],
            dragging: false,
            align: AlignPos::Center,
            members: vec!["ada".into()],
            transfer: TransferModel::new(),
            steps: vec![
                ("draft", "Draft"),
                ("review", "Review"),
                ("approve", "Approve"),
                ("publish", "Publish"),
            ],
        }
    }
}

fn sp(s: &mut App) -> &mut SpecialState {
    &mut s.forms_data.forms.special
}

/// Puts the files chosen in the dropzone's open panel into its queue.
pub fn setup(rt: &mut Runtime<App>) {
    rt.on_file_choice(|s: &mut App, _: &mut Act, choice: &FileChoice| {
        if choice.tag == PANEL {
            add_files(s, choice.paths.iter().map(|p| p.as_path()));
        }
    });
}

/// The upload zone's words around its `title` and `hint`.
fn upload_words(title: &str, hint: &str) -> FileDropzoneLabels {
    FileDropzoneLabels {
        title: title.into(),
        hint: hint.into(),
        browse: "Browse files".into(),
        remove: Rc::new(|file| format!("Remove {file}")),
        uploading: Rc::new(|file| format!("Uploading {file}")),
    }
}

fn add_files<'a>(s: &mut App, paths: impl Iterator<Item = &'a std::path::Path>) {
    let st = sp(s);
    for p in paths {
        let name = p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        st.files.push(UploadFile::new(name, "queued"));
    }
}

pub fn password_strength(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    let score = StrengthScore::evaluate(&st.password);
    DocPage::of("password-strength")
        .example(
            Example::new(
                "password-strength-basic",
                "Under a password field",
                stack(
                    cx,
                    [
                        TextInput::new("password-strength-field", "New password", st.password.as_str())
                            .password(true)
                            .revealed(st.revealed)
                            .on_change(|s: &mut App, _, v| sp(s).password = v)
                            .on_toggle_reveal(|s: &mut App, _| {
                                let st = sp(s);
                                st.revealed = !st.revealed;
                            })
                            .build(cx)
                            .w(360.0),
                        PasswordStrength::new(st.password.as_str())
                            .show_rules(true)
                            .build(cx)
                            .w(360.0),
                        readout(cx, "password-strength-readout", format!("Strength: {}", score.label())),
                    ],
                ),
            )
            .description("A meter and the rules a password meets, from its length and the kinds of characters in it.")
            .code(
                r#"PasswordStrength::new(s.password.as_str()).show_rules(true).build(cx);
let score = StrengthScore::evaluate(&s.password); // label() and tone() for your own words"#,
            )
            .note("It only reads the password; nothing is sent or stored."),
        )
        .example(
            Example::new(
                "password-strength-meter",
                "Meter only",
                stack(
                    cx,
                    ["abc", "abc12345", "Abc12345!", "c0rrect-H0rse-battery"]
                        .into_iter()
                        .map(|p| {
                            line(
                                cx,
                                [
                                    Tag::new(p).build(cx),
                                    PasswordStrength::new(p).show_rules(false).build(cx).w(280.0),
                                ],
                            )
                        }),
                ),
            )
            .code(r#"PasswordStrength::new(password).show_rules(false).build(cx)"#),
        )
        .build(s, cx)
}

pub fn shortcut_recorder(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    DocPage::of("shortcut-recorder")
        .example(
            Example::new(
                "shortcut-recorder-basic",
                "Record a chord",
                stack(
                    cx,
                    [
                        ShortcutRecorder::new(
                            "shortcut-recorder-palette",
                            "Command palette",
                            &st.shortcut,
                            |s: &mut App| &mut sp(s).shortcut,
                        )
                        .placeholder("Press to record")
                        .build(cx),
                        readout(
                            cx,
                            "shortcut-recorder-readout",
                            st.shortcut
                                .chord()
                                .map_or_else(|| "Unassigned".to_string(), |c| c.keycaps().join(" + ")),
                        ),
                    ],
                ),
            )
            .description("Press it, then a chord: it records the keys held with the last one. Escape cancels; Backspace clears.")
            .code(
                r#"ShortcutRecorder::new("palette", "Command palette", &s.shortcut, |s: &mut App| &mut s.shortcut)
    .placeholder("Press to record")
    .build(cx)"#,
            )
            .note("ShortcutChord::keycaps gives the keys as the platform writes them, for a Kbd."),
        )
        .build(s, cx)
}

pub fn signature_pad(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    DocPage::of("signature-pad")
        .example(
            Example::new(
                "signature-pad-basic",
                "Sign here",
                stack(
                    cx,
                    [
                        SignaturePad::new(
                            "signature-pad-sign",
                            "Signature",
                            &st.signature,
                            |s: &mut App| &mut sp(s).signature,
                        )
                        .size(420.0, 160.0)
                        .stroke_width(2.5)
                        .on_change(|s: &mut App, _| sp(s).signed += 1)
                        .build(cx),
                        readout(
                            cx,
                            "signature-pad-readout",
                            if st.signature.is_empty() { "Not signed" } else { "Signed" },
                        ),
                    ],
                ),
            )
            .description("Draw with the pointer; Undo takes the last stroke back and Clear starts again.")
            .code(
                r#"SignaturePad::new("sign", "Signature", &s.signature, |s: &mut App| &mut s.signature)
    .size(420.0, 160.0)
    .stroke_width(2.5)
    .build(cx)"#,
            )
            .note("SignatureModel::strokes gives the points, in the pad's own px, to save or draw again."),
        )
        .build(s, cx)
}

pub fn file_dropzone(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    DocPage::of("file-dropzone")
        .example(
            Example::new(
                "file-dropzone-basic",
                "Drop or browse",
                stack(
                    cx,
                    [
                        FileDropzone::new("file-dropzone-upload", upload_words("Drop files to upload", "PNG, JPG or PDF, up to 10 MB"))
                            .active(st.dragging)
                            .files(st.files.clone())
                            .on_browse(|_: &mut App, a| {
                                a.open_panel(
                                    PANEL,
                                    OpenOptions {
                                        multiple: true,
                                        ..OpenOptions::default()
                                    },
                                );
                            })
                            .on_drag(|s: &mut App, over| sp(s).dragging = over)
                            .on_drop(|s: &mut App, _, paths| add_files(s, paths.iter().map(|p| p.as_path())))
                            .on_remove(|s: &mut App, _, i| {
                                let st = sp(s);
                                if i < st.files.len() {
                                    st.files.remove(i);
                                }
                            })
                            .build(cx),
                        readout(cx, "file-dropzone-readout", format!("{} files", st.files.len())),
                    ],
                ),
            )
            .description("Drag files from the system onto it, or press it to open a panel; the queue shows each file's progress.")
            .code(
                r#"FileDropzone::new("upload", FileDropzoneLabels {
    title: "Drop files to upload".into(),
    hint: "PNG, JPG or PDF, up to 10 MB".into(),
    browse: "Browse files".into(),
    remove: Rc::new(|file| format!("Remove {file}")),
    uploading: Rc::new(|file| format!("Uploading {file}")),
})
.active(s.dragging)
.files(s.files.clone())
.on_browse(|_: &mut App, a| a.open_panel("upload", OpenOptions::default()))
.on_drag(|s: &mut App, over| s.dragging = over)
.on_drop(|s: &mut App, _, paths| add(s, &paths))
.on_remove(|s: &mut App, _, i| { s.files.remove(i); })
.build(cx)"#,
            )
            .note("The zone draws the drag; on_drag says when files come over it, for the app to pass back to active."),
        )
        .example(
            Example::new(
                "file-dropzone-disabled",
                "Disabled",
                FileDropzone::new(
                    "file-dropzone-off",
                    upload_words("Uploads are paused", "Try again after the maintenance window"),
                )
                .disabled(true)
                    .build(cx),
            )
            .code(
                r#"FileDropzone::new("upload", FileDropzoneLabels {
    title: "Uploads are paused".into(),
    hint: "Try again after the maintenance window".into(),
    browse: "Browse files".into(),
    remove: Rc::new(|file| format!("Remove {file}")),
    uploading: Rc::new(|file| format!("Uploading {file}")),
})
.disabled(true)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn alignment_matrix(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    DocPage::of("alignment-matrix")
        .example(
            Example::new(
                "alignment-matrix-basic",
                "Nine positions",
                stack(
                    cx,
                    [
                        line(
                            cx,
                            [
                                AlignmentMatrix::new("alignment-matrix-anchor", "Anchor", st.align)
                                    .on_change(|s: &mut App, _, p| sp(s).align = p)
                                    .build(cx),
                                AlignmentMatrix::new("alignment-matrix-big", "Anchor", st.align)
                                    .size(108.0)
                                    .on_change(|s: &mut App, _, p| sp(s).align = p)
                                    .build(cx),
                                AlignmentMatrix::new(
                                    "alignment-matrix-off",
                                    "Disabled",
                                    AlignPos::TopLeft,
                                )
                                .disabled(true)
                                .build(cx),
                            ],
                        ),
                        readout(
                            cx,
                            "alignment-matrix-readout",
                            format!("Anchor: {}", st.align.label()),
                        ),
                    ],
                ),
            )
            .description(
                "A 3 × 3 grid for where a thing sits in its box; the arrow keys move the dot.",
            )
            .code(
                r#"AlignmentMatrix::new("anchor", "Anchor", s.align)
    .size(108.0)
    .on_change(|s: &mut App, _, p| s.align = p)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn transfer(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    let people = [
        ("ada", "Ada Lovelace", "Engineering"),
        ("grace", "Grace Hopper", "Engineering"),
        ("alan", "Alan Turing", "Research"),
        ("katherine", "Katherine Johnson", "Research"),
        ("margaret", "Margaret Hamilton", "Flight software"),
        ("linus", "Linus Torvalds", "Kernel"),
    ];
    DocPage::of("transfer")
        .example(
            Example::new(
                "transfer-basic",
                "Two lists",
                stack(
                    cx,
                    [
                        Transfer::new(
                            "transfer-team",
                            people.iter().map(|(id, name, team)| {
                                let item = TransferItem::new(*id, *name).detail(*team);
                                if *id == "linus" { item.disabled(true) } else { item }
                            }),
                            st.members.clone(),
                        )
                        .titles("People", "Team")
                        .height(240.0)
                        .bind(&st.transfer, |s: &mut App| &mut sp(s).transfer)
                        .on_change(|s: &mut App, _, members| sp(s).members = members)
                        .build(cx),
                        readout(cx, "transfer-readout", format!("{} on the team", st.members.len())),
                    ],
                ),
            )
            .description("Check items on one side, then move them across; each list filters on its own.")
            .code(
                r#"Transfer::new("team", people.map(|p| TransferItem::new(p.id, p.name).detail(p.team)), s.members.clone())
    .titles("People", "Team")
    .height(240.0)
    .bind(&s.model, |s: &mut App| &mut s.model)
    .on_change(|s: &mut App, _, ids| s.members = ids)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn sortable_list(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.special;
    let list = st.steps.iter().enumerate().fold(
        SortableList::new("sortable-list-steps", "Release steps"),
        |list, (i, (key, title))| {
            list.item(SortableItem::new(*key, *title).subtitle(format!("Step {}", i + 1)))
        },
    );
    DocPage::of("sortable-list")
        .once_ui("components/sortable")
        .example(
            Example::new(
                "sortable-list-basic",
                "Reorder",
                stack(
                    cx,
                    [
                        list.on_move(|s: &mut App, m| {
                            let steps = &mut sp(s).steps;
                            let item = steps.remove(m.from);
                            steps.insert(m.to.min(steps.len()), item);
                        })
                        .build(cx),
                        readout(
                            cx,
                            "sortable-list-readout",
                            st.steps
                                .iter()
                                .map(|(_, t)| *t)
                                .collect::<Vec<_>>()
                                .join(" → "),
                        ),
                    ],
                ),
            )
            .description("Drag a row by its grip, or move it with its up and down buttons.")
            .code(
                r#"SortableList::new("steps", "Release steps")
    .item(SortableItem::new("draft", "Draft").subtitle("Step 1"))
    .item(SortableItem::new("review", "Review").subtitle("Step 2"))
    .on_move(|s: &mut App, m| {
        let item = s.steps.remove(m.from);
        s.steps.insert(m.to, item);
    })
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
