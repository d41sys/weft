//! [`InfoTip`]: the "what is this?" icon that explains a word on hover or focus.

use weft::{Builtin, Cx, El, Key, Side};

use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::tooltip::{Tooltip, TooltipModel};

type GetTip<S> = fn(&mut S) -> &mut TooltipModel;

/// A small info icon that a [`Tooltip`] explains: a sentence about the words beside it,
/// shown on hover or when the keyboard reaches the icon, and given to tools as the icon's
/// description. The icon is a button named "More information" unless told otherwise; it is
/// keyed `<key>:anchor` and the tip `<key>:tip`.
pub struct InfoTip<S> {
    key: Key,
    content: String,
    label: String,
    size: ButtonSize,
    side: Side,
    model: Option<(TooltipModel, GetTip<S>)>,
    open: bool,
}

impl<S: 'static> InfoTip<S> {
    /// An info icon keyed `key` that explains with `content`.
    pub fn new(key: impl Into<Key>, content: impl Into<String>) -> InfoTip<S> {
        InfoTip {
            key: key.into(),
            content: content.into(),
            label: "More information".into(),
            size: ButtonSize::XSmall,
            side: Side::Top,
            model: None,
            open: false,
        }
    }

    /// The name of the icon for tools.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The size of the icon button (24 px by default).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// The side the tip opens on (above by default).
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Shows the tip, as a gallery may.
    pub fn open(mut self, on: bool) -> Self {
        self.open = on;
        self
    }

    /// Opens and closes with the pointer and the focus, through the model `get` finds.
    pub fn bind(mut self, model: &TooltipModel, get: fn(&mut S) -> &mut TooltipModel) -> Self {
        self.model = Some((*model, get));
        self
    }

    /// Builds the icon and, while open, its tip.
    pub fn build(self, cx: &Cx) -> El<S> {
        let icon = IconButton::new(self.key.clone(), self.label, Builtin::Info)
            .size(self.size)
            .tone(Tone::Neutral)
            .build(cx)
            .describe(self.content.clone());
        let mut tip = Tooltip::new(self.key, icon, self.content).side(self.side);
        if let Some((m, get)) = self.model {
            tip = tip.bind(&m, get);
        }
        if self.open {
            tip = tip.open(true);
        }
        tip.build(cx)
    }
}
