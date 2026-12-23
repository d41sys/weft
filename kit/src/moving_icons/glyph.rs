//! The names of the moving icons.

/// Which icon a [`MovingIcon`](super::MovingIcon) draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovingGlyph {
    /// A bell that swings.
    Bell,
    /// A bin whose lid lifts.
    Trash,
    /// A gear that turns.
    Gear,
    /// A heart that beats; filled when on.
    Heart,
    /// An arrow that drops into its tray.
    Download,
    /// An arrow that leaves its tray.
    Upload,
    /// An eye that blinks; struck through when off.
    Eye,
    /// A padlock that closes; open when off.
    Lock,
    /// A magnifier that looks round.
    Search,
    /// A sun whose rays turn.
    Sun,
    /// A moon that rocks.
    Moon,
    /// A cloud that drifts.
    Cloud,
    /// A battery that fills.
    Battery,
    /// Waves that sound in turn; struck through when off.
    Wifi,
    /// An envelope that opens.
    Mail,
    /// A calendar whose page flips.
    Calendar,
    /// A cart that rolls.
    Cart,
    /// A truck that drives off and comes back.
    Truck,
    /// A line chart that draws.
    Chart,
    /// Two arrows that turn.
    Refresh,
    /// Play, which becomes pause when on.
    PlayPause,
    /// A microphone that pulses; struck through when on (muted).
    Mic,
    /// A speaker whose waves sound; crossed out when on (muted).
    Volume,
    /// A paper plane that flies off and comes back.
    Send,
    /// A star that twinkles; filled when on.
    Star,
    /// A map pin that drops.
    Pin,
    /// A tick in a ring that draws itself.
    Check,
    /// A cross that draws itself.
    Close,
    /// Three lines of a menu, a cross when on.
    MenuClose,
    /// A plus, a minus when on.
    PlusMinus,
    /// Two arrows that part.
    Sort,
    /// Two sliders whose knobs trade places.
    Filter,
    /// Two links that join.
    Link,
    /// A sheet that slides off another.
    Copy,
    /// A pencil that writes a line.
    Pencil,
    /// A camera whose shutter closes.
    Camera,
    /// A clock whose hand goes round.
    Clock,
    /// An hourglass that turns over.
    Hourglass,
    /// A key that turns.
    Key,
    /// A flag that waves.
    Flag,
    /// A present whose lid lifts.
    Gift,
    /// A rocket that shakes.
    Rocket,
    /// A cup that steams.
    Coffee,
    /// A plug that meets its socket.
    Plug,
    /// A store that fills.
    Database,
    /// A terminal whose cursor blinks.
    Terminal,
    /// A branch that grows.
    Branch,
    /// A thumb that goes up.
    ThumbUp,
    /// A thumb that goes down.
    ThumbDown,
    /// A wand that sparks.
    Wand,
    /// A globe that turns.
    Globe,
    /// Headphones that play.
    Headphones,
    /// A tag that swings.
    Tag,
    /// A bookmark that hops; filled when on.
    Bookmark,
    /// A house whose roof hops.
    Home,
    /// A person who nods.
    User,
    /// A message being typed.
    Message,
    /// A folder that opens.
    Folder,
    /// A bolt that flashes.
    Bolt,
    /// A bulb that lights.
    Lightbulb,
    /// A compass whose needle settles.
    Compass,
    /// A handset that rings.
    Phone,
    /// A thermometer that rises.
    Thermometer,
    /// An umbrella that opens.
    Umbrella,
    /// A cup that hops.
    Trophy,
    /// A target whose rings answer in turn.
    Target,
}

impl MovingGlyph {
    /// Every icon, in the order above.
    pub const ALL: &'static [MovingGlyph] = &[
        MovingGlyph::Bell,
        MovingGlyph::Trash,
        MovingGlyph::Gear,
        MovingGlyph::Heart,
        MovingGlyph::Download,
        MovingGlyph::Upload,
        MovingGlyph::Eye,
        MovingGlyph::Lock,
        MovingGlyph::Search,
        MovingGlyph::Sun,
        MovingGlyph::Moon,
        MovingGlyph::Cloud,
        MovingGlyph::Battery,
        MovingGlyph::Wifi,
        MovingGlyph::Mail,
        MovingGlyph::Calendar,
        MovingGlyph::Cart,
        MovingGlyph::Truck,
        MovingGlyph::Chart,
        MovingGlyph::Refresh,
        MovingGlyph::PlayPause,
        MovingGlyph::Mic,
        MovingGlyph::Volume,
        MovingGlyph::Send,
        MovingGlyph::Star,
        MovingGlyph::Pin,
        MovingGlyph::Check,
        MovingGlyph::Close,
        MovingGlyph::MenuClose,
        MovingGlyph::PlusMinus,
        MovingGlyph::Sort,
        MovingGlyph::Filter,
        MovingGlyph::Link,
        MovingGlyph::Copy,
        MovingGlyph::Pencil,
        MovingGlyph::Camera,
        MovingGlyph::Clock,
        MovingGlyph::Hourglass,
        MovingGlyph::Key,
        MovingGlyph::Flag,
        MovingGlyph::Gift,
        MovingGlyph::Rocket,
        MovingGlyph::Coffee,
        MovingGlyph::Plug,
        MovingGlyph::Database,
        MovingGlyph::Terminal,
        MovingGlyph::Branch,
        MovingGlyph::ThumbUp,
        MovingGlyph::ThumbDown,
        MovingGlyph::Wand,
        MovingGlyph::Globe,
        MovingGlyph::Headphones,
        MovingGlyph::Tag,
        MovingGlyph::Bookmark,
        MovingGlyph::Home,
        MovingGlyph::User,
        MovingGlyph::Message,
        MovingGlyph::Folder,
        MovingGlyph::Bolt,
        MovingGlyph::Lightbulb,
        MovingGlyph::Compass,
        MovingGlyph::Phone,
        MovingGlyph::Thermometer,
        MovingGlyph::Umbrella,
        MovingGlyph::Trophy,
        MovingGlyph::Target,
    ];
}
