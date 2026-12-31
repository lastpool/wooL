//! The page the pause menu's Store row opens (`crate::pauseentry`): the
//! add-ons the player owns (`WOOL_OWNED`), what each holds, the chapter it
//! opens in and where it is. The title's own page needs its services and
//! never opens here. Nothing is sold or asked of anyone: the cards are the
//! tables below, in our own words.
//!
//! Laid out as a console player knows such a page: the card picked is told of
//! at the top left, its picture fills the screen behind that, melting into the
//! dark at its left and its foot, and its pack is a row of cards along the
//! bottom, the pack itself the first of them. A card has one picture, small on
//! it and large behind the page. Drawn with the settings menu's letters and
//! foot (`super::look`), and driven by the same input. The page is shown at
//! once without pictures (`super::pictures`), which come when they are read, or
//! drawn (`super::drawings`) for the cards that have none.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use super::State;
use super::look::{
    self, BODY_FACE, Canvas, Font, Geo, HEAD_FACE, INK, LILAC, PINK, Rgb, TEXT_FACE, TITLE_FACE,
    WHITE,
};
use super::menu::{self, BACK, DOWN, LEFT, RIGHT, UP};
use super::{picture_files, picture_pack};
use super::pictures::{self, Art, Part, Picture, Pictures, Wanted};

/// The packs' names as shown, and those of two cards. All but the first are to
/// be settled before a public release: they are named here only.
const ULTIMATE: &str = "Ultimate Edition";
const VINTAGE: &str = "Vintage Vice City Pack";
const STYLE: &str = "Vice City Style";
const MERCH: &str = "Vice City Merch";

/// What a card is, by its word in the catalogs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Pack,
    Vehicle,
    Boat,
    Weapon,
    Clothes,
    Shop,
    Robbery,
    Mods,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Pack => "addons.kind.pack",
            Kind::Vehicle => "addons.kind.vehicle",
            Kind::Boat => "addons.kind.boat",
            Kind::Weapon => "addons.kind.weapon",
            Kind::Clothes => "addons.kind.clothes",
            Kind::Shop => "addons.kind.shop",
            Kind::Robbery => "addons.kind.robbery",
            Kind::Mods => "addons.kind.mods",
        }
    }
}

/// The chapter a card opens in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Opens {
    /// There from this chapter on.
    From(u8),
    /// One part from the first chapter, the other from the second.
    Each(u8, u8),
    /// One thing after another, from the first chapter to the second.
    Through(u8, u8),
    /// There in this chapter, and gone after it.
    Only(u8),
    /// No source names it: no chapter is shown.
    Unknown,
}

struct Card {
    /// The name of the player's own picture for it (`super::picture_files`),
    /// without its ending.
    file: &'static str,
    name: &'static str,
    kind: Kind,
    opens: Opens,
    /// The console's own page was seen to name the chapter; otherwise it is
    /// from published guides, and marked so.
    seen: bool,
    /// What it is, in a line or two.
    what: &'static str,
    /// Where it is, with what matters in `[]`; nothing of a pack.
    place: &'static str,
    /// The title's picture of it (`super::pictures`). None where the
    /// store has only the usual kind of what the add-on's own look differs
    /// from.
    picture: Option<u64>,
    /// The part shown of the player's own picture for it.
    part: Part,
    /// How far that is moved to the right behind the page, in the layout's
    /// pixels, where what matters in it would be in the dark at the left.
    moved: f32,
}

impl Card {
    const fn with(self, picture: u64) -> Card {
        Card {
            picture: Some(picture),
            ..self
        }
    }

    const fn shown(self, left: f32, top: f32, width: f32) -> Card {
        Card {
            part: Part { left, top, width },
            ..self
        }
    }

    const fn moved(self, right: f32) -> Card {
        Card {
            moved: right,
            ..self
        }
    }
}

struct Pack {
    /// Its store id, as `WOOL_OWNED` names it.
    id: &'static str,
    name: &'static str,
    /// The pack itself first, then what it holds.
    cards: &'static [Card],
}

const fn guide(
    file: &'static str,
    name: &'static str,
    kind: Kind,
    opens: Opens,
    what: &'static str,
    place: &'static str,
) -> Card {
    Card {
        file,
        name,
        kind,
        opens,
        seen: false,
        what,
        place,
        picture: None,
        part: Part::WHOLE,
        moved: 0.0,
    }
}

const fn seen(
    file: &'static str,
    name: &'static str,
    kind: Kind,
    opens: Opens,
    what: &'static str,
    place: &'static str,
) -> Card {
    Card {
        file,
        name,
        kind,
        opens,
        seen: true,
        what,
        place,
        picture: None,
        part: Part::WHOLE,
        moved: 0.0,
    }
}

/// The packs and what each holds, in the order and by the names of the
/// console's own page.
static PACKS: [Pack; 2] = [
    Pack { id: "9PN4LLBR8RCH", name: ULTIMATE, cards: &[
guide("ultimate-pack", "Ultimate Edition Upgrade", Kind::Pack, Opens::Through(1, 5), "Cars, a boat, guns, looks and whole shops, spread over the story: more of it opens with each chapter.", "").with(0x22d7_4da0_2747_58a5).moved(260.0),
seen("ultimate-enduro-kayak", "Jason’s Vehicles", Kind::Vehicle, Opens::Only(1), "An army green Enduro dirt bike, and a kayak.", "At [Jason’s house]."),
guide("ultimate-ganado", "Ganado Retro Build", Kind::Mods, Opens::Only(1), "An old-school look for the Ganado, fitted as one kit.", "Among the full kits at [Coastal Auto Care] in Key Lento."),
guide("ultimate-pistols", "Personalized Weapon Variants", Kind::Weapon, Opens::Each(1, 2), "A pistol for each: Jason’s has his name on it, Lucia’s a rose.", "In [Ammu-Nation] weapon lockers: Jason’s in Chapter 1, Lucia’s in Chapter 2.").with(0x6ee2_28b8_f695_92c4).shown(0.0, 0.269, 0.731),
guide("ultimate-morgan-revolvers", "Morgan Revolvers", Kind::Weapon, Opens::From(2), "A pair of revolvers.", "In any [Ammu-Nation] weapon locker.").shown(0.003, 0.033, 0.958),
guide("ultimate-one-eyed-willies", "One-Eyed Willie’s", Kind::Shop, Opens::From(1), "A mod shop for off-road parts and hand-painted designs.", "At [Lake Leonida]."),
guide("ultimate-dominator-buggy", "Dominator Buggy & Garage", Kind::Vehicle, Opens::From(2), "A ’67 Dominator raised on off-road tires, with the Paradise garage to keep it in.", "In [Watson Bay], after the [Mud Club] with Wyman.").with(0x7ba9_1c6f_c6cc_978a),
guide("ultimate-classic-cars", "Classic Car Collection", Kind::Vehicle, Opens::From(2), "Five classic cars to find and restore.", "[Wyman] writes to you about them once you have the Buggy.").with(0x3467_979c_5c00_75ff).shown(0.004, 0.008, 0.778),
guide("ultimate-rideout-customs", "Rideout Customs", Kind::Shop, Opens::From(1), "A mod shop for rims, interiors and donk builds.", "On the map with the [mod shops].").shown(0.007, 0.108, 0.892),
seen("ultimate-ptt-compound", "PTT Youngin$ Compound", Kind::Robbery, Opens::From(1), "A gang’s compound to rob, with a bike and a gun of its own.", "In [Southside], once explored: [Robberies / Illegal Operations] in the map index.").with(0xd58a_ee97_7906_1d80),
guide("ultimate-stock-305", "Stock 305 Clothing Store", Kind::Shop, Opens::From(1), "Streetwear for both of them.", "In [Stockyard]."),
guide("ultimate-saras-salon", "Sara’s Unisex Salon", Kind::Shop, Opens::From(1), "A salon with signature looks for both of them.", "In [Hamlet]. The signature looks come in Chapter 2."),
guide("ultimate-electric-fang", "Electric Fang Tattoo Parlor", Kind::Shop, Opens::From(1), "More than 50 tattoo designs of its own.", "In [Stockyard]."),
seen("ultimate-goodtime-gear", MERCH, Kind::Clothes, Opens::Unknown, "Caps, shirts and more with a pink gator on them.", "At The Wonder Whale in Key Lento: [Style / Souvenir & Swimwear] in the map index."),
guide("ultimate-city-style", STYLE, Kind::Clothes, Opens::From(4), "Outfits, hairstyles and tattoos for both of them.", "In your [wardrobe], at [Sara’s salon] and in most tattoo parlors."),
guide("ultimate-squalo", "Shitzu Squalo", Kind::Boat, Opens::From(4), "A motorboat with a paint job of its own.", "At a canal dock in [Washington Beach].").with(0x4d79_557a_b602_25d6).shown(0.0, 0.241, 0.758),
seen("ultimate-cheetah", "’95 Grotti Cheetah", Kind::Vehicle, Opens::From(5), "A white sports car of the nineties with red stripes.", "At the [Pegassi Residences]: a task under [Exploration] in the map index leads to it.").with(0x22d7_4da0_2747_58a5).shown(0.013, 0.335, 0.664),
] },
    Pack { id: "9PLVSSH8849X", name: VINTAGE, cards: &[
seen("vintage-pack", VINTAGE, Kind::Pack, Opens::From(3), "A classic car with a garage of its own, period outfits and hairstyles for both of them, and a pattern for their guns.", "").with(0xdc70_34ba_d42a_94f6).shown(0.0, 0.0, 0.780).moved(130.0),
seen("vintage-stanier", "’55 Vapid Stanier & Garage", Kind::Vehicle, Opens::From(3), "A ’55 sedan in yellow and lilac, with the Shore Court garage to keep it in.", "Near the [Ocean View Hotel]. An [Exploration] task leads to it.").with(0xdc70_34ba_d42a_94f6),
seen("vintage-outfits", "Outfits & Hairstyles", Kind::Clothes, Opens::From(3), "Clothes and hair of another time, for Jason and for Lucia.", "Outfits in your [wardrobe] and hairstyles at any [salon], once you have the Stanier."),
seen("vintage-weapon-pattern", "Exclusive Weapon Pattern", Kind::Weapon, Opens::From(3), "A palm tree print that most guns can wear.", "Under [Cosmetics / Wraps] at any [Ammu-Nation], once you have the Stanier.").shown(0.122, 0.190, 0.809),
] },
];

/// The packs the player owns, in the page's order.
fn owned() -> Vec<&'static Pack> {
    PACKS
        .iter()
        .filter(|p| crate::modules::xstore::owned(p.id))
        .collect()
}

/// The page's share of a press: left and right go along the pack's cards, up
/// and down to the other pack, back closes the page (the title's pause menu is
/// still under it).
pub(super) fn act_on(s: &mut State, act: u32) {
    if act & BACK != 0 {
        menu::close(s);
        return;
    }
    let sizes: Vec<usize> = owned().iter().map(|p| p.cards.len()).collect();
    if let Some(at) = s.menu.look.addons {
        s.menu.look.addons = Some(step(&sizes, at, act));
    }
}

/// The pack that card `at` is in, and its place there: the cards of packs with
/// `sizes` cards are counted through.
fn place(sizes: &[usize], mut at: usize) -> (usize, usize) {
    for (pack, &n) in sizes.iter().enumerate() {
        if at < n {
            return (pack, at);
        }
        at -= n;
    }
    (0, 0)
}

/// The card `act` goes to from card `at`. Along a pack's row it goes around at
/// the ends, as the menu's list does; another pack is entered at its first.
fn step(sizes: &[usize], at: usize, act: u32) -> usize {
    let (pack, i) = place(sizes, at);
    let Some(&n) = sizes.get(pack).filter(|&&n| n > 0) else {
        return 0;
    };
    let first = |pack: usize| sizes[..pack].iter().sum::<usize>();
    let packs = sizes.len();
    if packs > 1 && act & UP != 0 {
        first((pack + packs - 1) % packs)
    } else if packs > 1 && act & DOWN != 0 {
        first((pack + 1) % packs)
    } else if act & LEFT != 0 {
        first(pack) + (i + n - 1) % n
    } else if act & RIGHT != 0 {
        first(pack) + (i + 1) % n
    } else {
        first(pack) + i
    }
}

/// The page has just been shown: its pictures are read on a thread of their
/// own and put on the cards when they are there, if it is still open.
pub(super) fn opened(s: &mut State) {
    let Some(games) = pictures::on().filter(|_| s.menu.look.addons.is_some()) else {
        return;
    };
    let wanted = wanted(&owned());
    if wanted.is_empty() {
        return;
    }
    s.menu.look.visit = s.menu.look.visit.wrapping_add(1);
    let visit = s.menu.look.visit;
    let put = move |read: &Pictures| {
        if read.is_empty() {
            return;
        }
        let mut state = super::state();
        if let Some(s) = state.as_mut()
            && s.menu.look.addons.is_some()
            && s.menu.look.visit == visit
        {
            s.menu.look.pictures = Some(Arc::new(read.clone()));
            show(s);
        }
    };
    let read = move || {
        put(&pictures::load(
            &wanted,
            picture_files::folder().as_deref(),
            picture_pack::beside_the_program,
            games,
            put,
        ))
    };
    if let Err(e) = std::thread::Builder::new()
        .name("wool add-on pictures".into())
        .spawn(read)
    {
        tracing::warn!("add-ons page: no thread to read its pictures ({e})");
    }
}

/// The names of every card's file, for the packer of `picture_pack`.
#[cfg(all(test, feature = "sealed-pictures"))]
pub(super) fn files() -> impl Iterator<Item = &'static str> {
    PACKS.iter().flat_map(|p| p.cards).map(|card| card.file)
}

/// Which `card` is among those of its kind, of both packs: what its drawing goes by.
fn number(card: &Card) -> usize {
    PACKS
        .iter()
        .flat_map(|p| p.cards)
        .take_while(|k| k.file != card.file)
        .filter(|k| k.kind == card.kind)
        .count()
}

/// What to look for as the pictures of the cards of `packs`.
fn wanted(packs: &[&'static Pack]) -> Vec<Wanted> {
    packs
        .iter()
        .flat_map(|p| p.cards)
        .map(|k| Wanted {
            file: k.file,
            id: k.picture,
            part: k.part,
            drawing: (k.kind, number(k)),
        })
        .collect()
}

/// What the page shows, with its words in the language shown.
struct View {
    packs: Vec<&'static Pack>,
    picked: usize,
    pictures: Option<Arc<Pictures>>,
    pad: bool,
    chinese: bool,
    /// The text's own scale, as the menu's.
    text: f32,
    title: String,
    owned: String,
    /// Before a chapter, which goes where its `{0}` is.
    available: &'static str,
    /// The foot's word on where the marked chapters are from.
    guides: String,
    none: String,
    none_how: String,
    back: String,
}

fn view(packs: Vec<&'static Pack>, picked: usize, pad: bool, text: f32) -> View {
    let t = wool_core::i18n::text;
    let chinese = wool_core::i18n::language().starts_with("zh");
    View {
        packs,
        picked,
        pictures: None,
        pad,
        chinese,
        text,
        title: look::upper(t("addons.title"), chinese),
        owned: look::upper(t("addons.owned"), chinese),
        available: t("addons.available"),
        guides: format!("{MARK} {}", t("addons.guides")),
        none: t("addons.none").to_owned(),
        none_how: t("addons.none_how").to_owned(),
        back: look::upper(t("look.foot.back"), chinese),
    }
}

/// The output's size, once the page was painted for it.
static OUTPUT: Mutex<Option<(u32, u32)>> = Mutex::new(None);
/// The number of the page last ordered: one ordered before it is not shown.
static LAST: AtomicU64 = AtomicU64::new(0);

/// A page to paint, `size` large.
struct Order {
    number: u64,
    view: View,
    size: (u32, u32),
}

/// Shows the page as it stands. It is painted on a thread of its own, and what
/// was shown stays until it is ready: the title's frames never wait for it,
/// but for the first page of a run, whose size only its present knows. False
/// if it cannot be painted (the caller closes it).
pub(super) fn show(s: &State) -> bool {
    let mut view = view(
        owned(),
        s.menu.look.addons.unwrap_or(0),
        s.menu.look.pad,
        look::text_scale(s),
    );
    view.pictures = s.menu.look.pictures.clone();
    let number = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    let size = *OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
    let view = match (size, painter()) {
        (Some(size), Some(orders)) => match orders.send(Order { number, view, size }) {
            Ok(()) => return true,
            Err(order) => order.0.view,
        },
        _ => view,
    };
    if paint(&view, 320, 180).is_none() {
        return false;
    }
    put_up(view, None);
    true
}

/// Shows `view` from the next present on: as it was painted, or, where it was
/// not or the output has another size by then, painted in that present.
fn put_up(view: View, painted: Option<Painted>) {
    let painted = Mutex::new(painted);
    wool_gpu::overlay::show_painted(Arc::new(move |w, h| {
        *OUTPUT.lock().unwrap_or_else(|e| e.into_inner()) = Some((w, h));
        let painted = painted.lock().unwrap_or_else(|e| e.into_inner()).take();
        painted
            .filter(|p| (p.0, p.1) == (w, h))
            .or_else(|| paint(&view, w, h))
    }));
}

/// The thread that paints the pages, started with the first order.
fn painter() -> Option<&'static Sender<Order>> {
    static ORDERS: OnceLock<Option<Sender<Order>>> = OnceLock::new();
    let start = || {
        let (orders, taken) = std::sync::mpsc::channel::<Order>();
        let work = move || {
            while let Ok(mut order) = taken.recv() {
                // Several presses on: only the last is worth painting.
                while let Ok(later) = taken.try_recv() {
                    order = later;
                }
                let painted = paint(&order.view, order.size.0, order.size.1);
                let mut state = super::state();
                let Some(s) = state.as_mut().filter(|s| s.menu.look.addons.is_some()) else {
                    continue;
                };
                if order.number != LAST.load(Ordering::Relaxed) {
                    continue;
                }
                if painted.is_none() {
                    tracing::warn!("add-ons page: it could not be painted, so it is closed");
                    menu::close(s);
                    continue;
                }
                put_up(order.view, painted);
            }
        };
        match std::thread::Builder::new()
            .name("wool add-ons page".into())
            .spawn(work)
        {
            Ok(_) => Some(orders),
            Err(e) => {
                tracing::warn!("add-ons page: no thread of its own to be painted on ({e})");
                None
            }
        }
    };
    ORDERS.get_or_init(start).as_ref()
}

// ---------------------------------------------------------------- painting

/// Beside a chapter that is from published guides.
const MARK: &str = "*";

/// The page's measures, in pixels of the 1920 x 1080 layout.
const EDGE: f32 = 36.0;
/// The words at the left: how wide they may be, and where they must end.
const COLUMN: f32 = 640.0;
const COLUMN_END: f32 = 660.0;
/// The large picture's left side and its foot: from the page's top to there it
/// is a card, 16 to 9, up to the page's right side. Its foot is behind the
/// cards.
const HERO: (f32, f32) = (405.0, 852.0);
/// Over how much a moved one comes out of the dark at its own left side, at most.
const SOFT_SIDE: f32 = 190.0;
/// How solid it is from the left to the right, and from its top to its foot.
const SOLID_ACROSS: [(f32, f32); 11] = [
    (510.0, 0.0),
    (570.0, 0.06),
    (690.0, 0.16),
    (750.0, 0.21),
    (810.0, 0.31),
    (870.0, 0.43),
    (930.0, 0.54),
    (990.0, 0.65),
    (1050.0, 0.78),
    (1110.0, 0.89),
    (1230.0, 1.0),
];
const SOLID_DOWN: [(f32, f32); 5] = [
    (752.0, 1.0),
    (772.0, 0.85),
    (787.0, 0.68),
    (817.0, 0.31),
    (851.0, 0.0),
];
/// The line of the pack, and its row of cards.
const PACK_LINE: f32 = 685.0;
const ROW: f32 = 725.0;
const CARD: (f32, f32) = (349.0, 196.0);
const GAP: f32 = 16.0;
/// How far to the right the card picked may end.
const ROW_END: f32 = 1888.0;
/// The middle of the page's last line.
const FOOT: f32 = 1039.0;
/// The dark behind the page, and the violet over it: strongest at the top left,
/// from there as strong as these have it downwards, and gone at the right.
const DARK: Rgb = (0x10, 0x10, 0x10);
const VIOLET: Rgb = (0x1B, 0x18, 0x29);
const VIOLET_DOWN: [(f32, f32); 6] = [
    (300.0, 1.0),
    (600.0, 0.88),
    (700.0, 0.76),
    (800.0, 0.68),
    (950.0, 0.32),
    (1080.0, 0.05),
];
/// The band under a card's name.
const BAND: (Rgb, f32) = ((0x1C, 0x1A, 0x22), 0.78);
/// The ground of the word that it is owned, and the word.
const GREY: Rgb = (0xC8, 0xC8, 0xC8);
const SLATE: Rgb = (0x34, 0x34, 0x36);

/// The value at `at` of the line through `points`, level before the first and
/// after the last.
fn along(points: &[(f32, f32)], at: f32) -> f32 {
    let n = points.partition_point(|p| p.0 <= at);
    match (n.checked_sub(1).map(|n| points[n]), points.get(n)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0),
        (Some(p), None) => p.1,
        (None, p) => p.map_or(0.0, |p| p.1),
    }
}

/// The chapter as it is said, with the mark if it is from guides.
fn chapter(card: &Card) -> Option<String> {
    let f = wool_core::i18n::format;
    let words = match card.opens {
        Opens::From(n) => f("addons.chapter", &[&n]),
        Opens::Each(a, b) => f("addons.chapters", &[&a, &b]),
        Opens::Through(a, b) => f("addons.chapters_to", &[&a, &b]),
        Opens::Only(n) => f("addons.chapter_only", &[&n]),
        Opens::Unknown => return None,
    };
    Some(if card.seen {
        words
    } else {
        format!("{words} {MARK}")
    })
}

/// How far a row has gone to the left with its card `at` picked: no further
/// than for that to be wholly in sight.
fn gone(at: usize) -> f32 {
    (at as f32 * (CARD.0 + GAP) + CARD.0 - (ROW_END - EDGE)).max(0.0)
}

/// What stands for the picture of a card that has none: the settings menu's
/// ground, painted once.
fn plain() -> Option<&'static Picture> {
    static PLAIN: OnceLock<Option<Picture>> = OnceLock::new();
    let paint = || {
        let (width, height) = (1280, 720);
        let mut c = Canvas::new(width, height, false)?;
        look::ground(&mut c, width, height);
        let pixels = c
            .finish()
            .into_iter()
            .map(|[r, g, b, _]| [r, g, b])
            .collect();
        Some(Picture {
            width: width as usize,
            height: height as usize,
            pixels,
        })
    };
    PLAIN.get_or_init(paint).as_ref()
}

/// A page painted: its size and its pixels.
type Painted = (u32, u32, Vec<[u8; 4]>);

/// The picture of the page for an output `w` x `h`.
fn paint(v: &View, w: u32, h: u32) -> Option<Painted> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let geo = Geo::of(w, h, v.text);
    let foot_mid = geo.y(FOOT);
    let sizes: Vec<usize> = v.packs.iter().map(|p| p.cards.len()).collect();
    let (at, i) = place(&sizes, v.picked);
    let Some(&pack) = v.packs.get(at) else {
        look::ground(&mut c, w, h);
        nothing(&mut c, geo, v);
        look::foot_button(
            &mut c,
            geo,
            geo.x(1884.0),
            foot_mid,
            &v.back,
            'B',
            v.pad,
            geo.px(30.0),
        );
        return Some((w, h, c.finish()));
    };
    let of = |card: &Card| v.pictures.as_ref()?.get(card.file).map(|art| &**art);
    let card = &pack.cards[i];

    // The dark, and the large picture melting into it at its left and its foot.
    let (from_x, from_y) = (
        |x: f32| (x - geo.x(0.0)) / geo.s(1.0),
        |y: f32| (y - geo.y(0.0)) / geo.s(1.0),
    );
    let violet = |x: f32| (1.0 - from_x(x) / 1900.0).clamp(0.0, 1.0);
    c.backdrop(DARK, VIOLET, violet, |y| along(&VIOLET_DOWN, from_y(y)));
    let art = of(card);
    if let Some(picture) = art.map(|art| &art.large).or_else(|| plain()) {
        let moved = if art.is_some_and(|art| art.from_file) {
            card.moved
        } else {
            0.0
        };
        // From the output's own top, and as far as its right side where that is wider.
        let (x0, y0) = (geo.x(HERO.0 + moved), 0.0);
        let high = geo.y(HERO.1).max((w as f32 - x0) * 9.0 / 16.0);
        let (x1, y1) = (x0 + high * 16.0 / 9.0, high);
        // One moved has its own left side out of the dark: that melts too.
        let soft = moved.min(SOFT_SIDE);
        let side = |x: f32| {
            let t = ((from_x(x) - HERO.0 - moved) / soft.max(1.0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let across = |x: f32| along(&SOLID_ACROSS, from_x(x)) * side(x);
        let down = |y: f32| along(&SOLID_DOWN, from_y(y));
        c.picture((x0, y0, x1, y1), picture, across, down);
    }

    details(&mut c, geo, v, card);
    pack_line(&mut c, geo, v, at);
    let gone = gone(i);
    // The picked one last: its frame lies over its neighbours' sides.
    let order = (0..pack.cards.len()).filter(|&n| n != i).chain([i]);
    for n in order {
        let x = EDGE + n as f32 * (CARD.0 + GAP) - gone;
        if geo.x(x) < w as f32 && geo.x(x + CARD.0) > 0.0 {
            draw_card(
                &mut c,
                geo,
                &pack.cards[n],
                of(&pack.cards[n]).map(Art::small),
                x,
                n == i,
            );
        }
    }
    look::foot_button(
        &mut c,
        geo,
        geo.x(1884.0),
        foot_mid,
        &v.back,
        'B',
        v.pad,
        geo.px(29.0),
    );
    // Where the marked chapters are from, if the pack has any.
    if pack
        .cards
        .iter()
        .any(|k| !k.seen && k.opens != Opens::Unknown)
    {
        let font = (TEXT_FACE, geo.px(21.0), 400);
        let line = c.fitted(&v.guides, font, geo.s(1300.0));
        c.text(geo.x(EDGE), foot_mid, &line, font, LILAC);
    }
    Some((w, h, c.finish()))
}

/// The page with no add-on switched on: that, and where to do it.
fn nothing(c: &mut Canvas, geo: Geo, v: &View) {
    c.text(
        geo.x(EDGE),
        geo.y(110.0),
        &v.title,
        (TITLE_FACE, geo.px(68.0), 400),
        WHITE,
    );
    let (big, small) = (
        (BODY_FACE, geo.px(34.0), 400),
        (BODY_FACE, geo.px(25.0), 400),
    );
    let mut y = 430.0;
    for (text, font, line, ink) in [
        (&v.none, big, 50.0, WHITE),
        (&v.none_how, small, 40.0, LILAC),
    ] {
        for l in c.wrap(text, font, geo.s(1300.0)) {
            c.text(geo.x(EDGE), geo.y(y), &l, font, ink);
            y += line * v.text;
        }
        y += 14.0;
    }
}

/// `text` in lines no wider than `room`, each in runs: what is in `[]` in
/// `strong` (true), the rest in `font`.
fn flow(
    c: &mut Canvas,
    text: &str,
    font: Font,
    strong: Font,
    room: f32,
) -> Vec<Vec<(String, bool)>> {
    let mut lines: Vec<Vec<(String, bool)>> = vec![Vec::new()];
    let (mut x, mut heavy) = (0.0, false);
    for word in text.split_whitespace() {
        // A word, in the parts its marks make of it.
        let mut parts = vec![(String::new(), heavy)];
        for ch in word.chars() {
            match ch {
                '[' | ']' => {
                    heavy = ch == '[';
                    parts.push((String::new(), heavy));
                }
                _ => parts.last_mut().expect("one at least").0.push(ch),
            }
        }
        parts.last_mut().expect("one at least").0.push(' ');
        parts.retain(|(t, _)| !t.is_empty());
        let wide: f32 = parts
            .iter()
            .map(|(t, heavy)| c.width(t.trim_end(), if *heavy { strong } else { font }))
            .sum();
        if x > 0.0 && x + wide > room {
            lines.push(Vec::new());
            x = 0.0;
        }
        let line = lines.last_mut().expect("one at least");
        for (t, heavy) in parts {
            x += c.width(&t, if heavy { strong } else { font });
            match line.last_mut() {
                Some((run, was)) if *was == heavy => run.push_str(&t),
                _ => line.push((t, heavy)),
            }
        }
    }
    lines.retain(|l| !l.is_empty());
    lines
}

/// What is told of the card picked: its name, what it is, where it is and the
/// chapter it opens in. False if the last of it did not fit.
fn details(c: &mut Canvas, geo: Geo, v: &View, card: &Card) -> bool {
    let (left, room) = (geo.x(EDGE), geo.s(COLUMN));
    let mut y = 70.0;
    let mut whole = true;
    // Larger text has its lines a little closer, or it would not all fit.
    let grown = v.text * (1.0 - 0.3 * (v.text - 1.0));
    // The middle of the next line, `of` high, if it ends in the column.
    let mut line = |of: f32| {
        let mid = y + of * grown / 2.0;
        y += of * grown;
        whole &= y <= COLUMN_END;
        (y <= COLUMN_END).then_some(geo.y(mid))
    };
    let font = (HEAD_FACE, geo.px(57.0), 400);
    for l in c.wrap(&look::upper(card.name, false), font, room) {
        if let Some(mid) = line(64.0) {
            c.text(left, mid, &l, font, WHITE);
        }
    }
    line(12.0);
    let (font, strong) = (
        (TEXT_FACE, geo.px(27.0), 400),
        (TEXT_FACE, geo.px(27.0), 700),
    );
    for text in [card.what, card.place]
        .into_iter()
        .filter(|t| !t.is_empty())
    {
        for runs in flow(c, text, font, strong, room) {
            let Some(mid) = line(39.0) else { continue };
            let mut x = left;
            for (run, heavy) in runs {
                let font = if heavy { strong } else { font };
                c.text(x, mid, &run, font, WHITE);
                x += c.width(&run, font);
            }
        }
        // An empty line, no larger with the text.
        line(39.0 / grown);
    }
    let only = match card.opens {
        Opens::Only(n) => Some(n),
        _ => None,
    };
    if let (Some(chapter), Some(mid)) = (chapter(card), line(39.0)) {
        // "Available in Chapter 3", the chapter in heavy letters; what goes
        // away after its chapter says so by itself, in pink.
        let (before, after) = if only.is_some() {
            ("", "")
        } else {
            v.available.split_once("{0}").unwrap_or((v.available, ""))
        };
        let mut x = left;
        for (text, font, ink) in [
            (before, font, WHITE),
            (&chapter, strong, if only.is_some() { PINK } else { WHITE }),
            (after, font, WHITE),
        ] {
            c.text(x, mid, text, font, ink);
            x += c.width(text, font);
        }
    }
    if let Some(n) = only {
        for l in c.wrap(&wool_core::i18n::format("addons.gone", &[&n]), font, room) {
            if let Some(mid) = line(39.0) {
                c.text(left, mid, &l, font, PINK);
            }
        }
    }
    whole
}

/// The line over the cards: the pack's name, that it is owned and, at the
/// right, the other pack.
fn pack_line(c: &mut Canvas, geo: Geo, v: &View, at: usize) {
    let (mid, font) = (geo.y(PACK_LINE), (HEAD_FACE, geo.px(29.0), 400));
    let name = look::upper(v.packs[at].name, false);
    c.text(geo.x(EDGE), mid, &name, font, WHITE);
    let x = geo.x(EDGE) + c.width(&name, font) + geo.s(14.0);
    // A tick and the word, dark on grey.
    let high = geo.s(39.0) * geo.text.min(1.15);
    let word = (HEAD_FACE, geo.px(27.0).min((high * 0.74) as u32), 400);
    let tick = high * 0.53;
    let wide = tick + c.width(&v.owned, word) + geo.s(26.0);
    c.rect(
        x,
        mid - high / 2.0,
        x + wide,
        mid + high / 2.0,
        GREY,
        1.0,
        true,
    );
    let (tx, thick) = (x + geo.s(9.0), (tick * 0.13).max(1.2));
    c.line(
        (tx, mid),
        (tx + tick * 0.36, mid + tick * 0.36),
        thick,
        SLATE,
    );
    c.line(
        (tx + tick * 0.36, mid + tick * 0.36),
        (tx + tick, mid - tick * 0.36),
        thick,
        SLATE,
    );
    c.text(tx + tick + geo.s(8.0), mid, &v.owned, word, SLATE);
    if v.packs.len() > 1 {
        // An arrow the way it lies, and its name.
        let down = at + 1 < v.packs.len();
        let other = look::upper(v.packs[if down { at + 1 } else { at - 1 }].name, false);
        let (right, a) = (geo.x(1884.0), geo.s(8.0) * geo.text);
        let tip = if down { a / 2.0 } else { -a / 2.0 };
        let thick = geo.s(2.6).max(1.2);
        let font = (HEAD_FACE, geo.px(25.0), 400);
        // On a dark of its own: a picture may be bright there.
        let from = right - 2.0 * a - geo.s(14.0) - c.width(&other, font);
        c.rect(
            from - geo.s(12.0),
            mid - high / 2.0,
            right + geo.s(12.0),
            mid + high / 2.0,
            DARK,
            0.62,
            true,
        );
        c.line(
            (right - 2.0 * a, mid - tip),
            (right - a, mid + tip),
            thick,
            WHITE,
        );
        c.line((right - a, mid + tip), (right, mid - tip), thick, WHITE);
        c.text(from, mid, &other, font, WHITE);
    }
}

/// A card of the row at `x`: its picture, or what it is on the menu's ground,
/// and its name over the foot. The one picked has a white frame.
fn draw_card(
    c: &mut Canvas,
    geo: Geo,
    card: &Card,
    picture: Option<&Picture>,
    x: f32,
    picked: bool,
) {
    let (x0, y0, x1, y1) = (geo.x(x), geo.y(ROW), geo.x(x + CARD.0), geo.y(ROW + CARD.1));
    let pad = geo.s(11.0);
    if let Some(picture) = picture.or_else(|| plain()) {
        c.picture((x0, y0, x1, y1), picture, |_| 1.0, |_| 1.0);
    }
    if picture.is_none() {
        let kind = look::upper(wool_core::i18n::text(card.kind.key()), false);
        c.text(
            x0 + pad,
            y0 + geo.s(26.0),
            &kind,
            (HEAD_FACE, geo.px(20.0), 400),
            LILAC,
        );
    }
    let font = (HEAD_FACE, geo.px(28.0), 400);
    let step = geo.s(30.0) * geo.text;
    let lines = c.wrap(&look::upper(card.name, false), font, x1 - x0 - 2.0 * pad);
    let band = lines.len() as f32 * step + geo.s(10.0);
    c.rect(x0, y1 - band, x1, y1, BAND.0, BAND.1, true);
    for (n, l) in lines.iter().rev().enumerate() {
        c.text(
            x0 + pad,
            y1 - geo.s(5.0) - step * (n as f32 + 0.5),
            l,
            font,
            WHITE,
        );
    }
    if matches!(card.opens, Opens::Only(_))
        && let Some(chapter) = chapter(card)
    {
        let font = (HEAD_FACE, geo.px(20.0), 400);
        let (wide, tall) = (
            c.width(&chapter, font) + geo.s(18.0),
            geo.s(27.0) * geo.text,
        );
        let (right, top) = (x1 - geo.s(10.0), y0 + geo.s(12.0));
        c.rect(right - wide, top, right, top + tall, PINK, 1.0, true);
        c.text(
            right - wide + geo.s(9.0),
            top + tall / 2.0,
            &chapter,
            font,
            INK,
        );
    }
    if picked {
        let (out, thick) = (geo.s(4.0).round().max(2.0), geo.s(4.0).round().max(2.0));
        c.outline(x0 - out, y0 - out, x1 + out, y1 + out, thick, WHITE, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<&'static Pack> {
        PACKS.iter().collect()
    }

    #[test]
    fn every_card_is_whole_and_its_words_are_in_the_catalogs() {
        for p in &PACKS {
            assert_eq!(p.id.len(), 12, "{}", p.name);
            assert!(p.cards.len() > 1 && p.cards[0].kind == Kind::Pack);
            assert!(p.cards[1..].iter().all(|k| k.kind != Kind::Pack));
            for k in p.cards {
                assert!(!k.name.is_empty() && k.what.ends_with('.'), "{}", k.name);
                assert!(
                    if k.kind == Kind::Pack {
                        k.place.is_empty()
                    } else {
                        k.place.ends_with('.')
                    },
                    "{}",
                    k.name
                );
                let marks: Vec<char> = k.place.chars().filter(|c| "[]".contains(*c)).collect();
                assert!(marks.chunks(2).all(|m| m == ['[', ']']), "{}", k.name);
                if let Opens::From(n) | Opens::Only(n) | Opens::Each(n, _) | Opens::Through(n, _) =
                    k.opens
                {
                    assert!((1..=7).contains(&n), "{}", k.name);
                }
            }
        }
        assert_ne!(PACKS[0].id, PACKS[1].id);
        let keys = [
            "title",
            "owned",
            "available",
            "chapter",
            "chapters",
            "chapters_to",
            "chapter_only",
            "gone",
            "guides",
            "none",
            "none_how",
        ];
        let kinds = PACKS.iter().flat_map(|p| p.cards).map(|k| k.kind.key());
        for key in keys
            .map(|k| format!("addons.{k}"))
            .iter()
            .map(String::as_str)
            .chain(kinds)
        {
            assert!(wool_core::i18n::lookup(key).is_some(), "{key}");
        }
    }

    /// What the study of the packs found: the chapters seen on the console
    /// carry no mark, those from guides do, and the one no source names has
    /// no chapter at all.
    #[test]
    fn chapters_say_where_they_are_from() {
        let [ultimate, vintage] = &PACKS;
        assert!(
            vintage
                .cards
                .iter()
                .all(|k| k.seen && k.opens == Opens::From(3))
        );
        assert!(
            vintage
                .cards
                .iter()
                .all(|k| !chapter(k).unwrap().contains(MARK))
        );
        assert_eq!((vintage.cards.len(), ultimate.cards.len()), (4, 17));
        let unknown: Vec<&str> = ultimate
            .cards
            .iter()
            .filter(|k| k.opens == Opens::Unknown)
            .map(|k| k.name)
            .collect();
        assert_eq!(unknown, [MERCH]);
        for k in ultimate.cards {
            let marked = chapter(k).is_some_and(|c| c.ends_with(MARK));
            assert_eq!(marked, !k.seen, "{}", k.name);
        }
        let seen: Vec<&str> = ultimate
            .cards
            .iter()
            .filter(|k| k.seen)
            .map(|k| k.file)
            .collect();
        assert_eq!(
            seen,
            [
                "ultimate-enduro-kayak",
                "ultimate-ptt-compound",
                "ultimate-goodtime-gear",
                "ultimate-cheetah"
            ]
        );
        let only: Vec<&str> = ultimate
            .cards
            .iter()
            .filter(|k| matches!(k.opens, Opens::Only(1)))
            .map(|k| k.name)
            .collect();
        assert_eq!(only, ["Jason’s Vehicles", "Ganado Retro Build"]);
    }

    #[test]
    fn the_cursor_goes_along_a_pack_and_between_them() {
        let sizes = [4, 17];
        assert_eq!(
            (place(&sizes, 3), place(&sizes, 4), place(&sizes, 20)),
            ((0, 3), (1, 0), (1, 16))
        );
        assert_eq!(step(&sizes, 0, RIGHT), 1);
        assert_eq!(step(&sizes, 3, RIGHT), 0);
        assert_eq!(step(&sizes, 0, LEFT), 3);
        assert_eq!(step(&sizes, 4, LEFT), 20);
        assert_eq!(step(&sizes, 2, DOWN), 4);
        assert_eq!(step(&sizes, 11, UP), 0);
        assert_eq!(step(&sizes, 11, DOWN), 0);
        assert_eq!(step(&sizes, 11, 0), 11);
        // One pack alone, a card that is not there, and no cards.
        assert_eq!((step(&[4], 2, DOWN), step(&[4], 2, UP)), (2, 2));
        assert_eq!(step(&sizes, 99, 0), 0);
        assert_eq!((step(&[], 4, DOWN), step(&[], 0, RIGHT)), (0, 0));
    }

    #[test]
    fn the_card_picked_is_always_wholly_in_sight() {
        let left = |at: usize| EDGE + at as f32 * (CARD.0 + GAP) - gone(at);
        for at in 0..17 {
            assert!(
                left(at) >= EDGE && left(at) + CARD.0 <= ROW_END + 0.01,
                "{at}"
            );
        }
        // Five are; the row goes for the sixth.
        assert_eq!((gone(0), gone(4)), (0.0, 0.0));
        assert!(gone(5) > 0.0 && (left(16) + CARD.0 - ROW_END).abs() < 0.01);
        assert!(ROW + CARD.1 < 1000.0);
    }

    /// A pack's own card shows something it holds; no other two show the same.
    #[test]
    fn no_two_cards_share_a_picture_but_the_packs_own() {
        let mut ids: Vec<u64> = PACKS
            .iter()
            .flat_map(|p| &p.cards[1..])
            .filter_map(|k| k.picture)
            .collect();
        ids.sort_unstable();
        assert_eq!(ids.len(), 7);
        ids.dedup();
        assert_eq!(ids.len(), 7);
        assert!(
            PACKS
                .iter()
                .all(|p| p.cards[1..].iter().any(|k| k.picture == p.cards[0].picture))
        );
    }

    /// The names players give their files: one a card, plain, and as told in the docs.
    #[test]
    fn each_card_has_a_file_name_of_its_own() {
        let docs = include_str!("../../../../docs/environment-variables.md");
        let mut names: Vec<&str> = PACKS.iter().flat_map(|p| p.cards).map(|k| k.file).collect();
        for name in &names {
            assert!(
                name.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "{name}"
            );
            assert!(
                docs.contains(&format!("`{name}`")),
                "{name} is not in the docs"
            );
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 21);
    }

    /// A picture's part is inside it, and one moved still reaches the right side.
    #[test]
    fn parts_and_moves_keep_the_picture_behind_the_page() {
        for k in PACKS.iter().flat_map(|p| p.cards) {
            let Part { left, top, width } = k.part;
            assert!(left >= 0.0 && top >= 0.0 && width > 0.0, "{}", k.name);
            assert!(left + width <= 1.0 && top + width <= 1.0, "{}", k.name);
            assert!((0.0..=400.0).contains(&k.moved), "{}", k.name);
        }
        for points in [&SOLID_ACROSS[..], &SOLID_DOWN, &VIOLET_DOWN] {
            assert!(points.windows(2).all(|w| w[0].0 < w[1].0));
        }
        let line = [(10.0, 0.0), (20.0, 1.0)];
        let at = [0.0, 10.0, 15.0, 20.0, 99.0].map(|x| along(&line, x));
        assert_eq!(at, [0.0, 0.0, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn what_matters_is_in_heavy_letters() {
        let mut c = Canvas::new(400, 200, false).unwrap();
        let (font, strong) = ((BODY_FACE, 20, 400), (BODY_FACE, 20, 700));
        let run = |t: &str, heavy| (t.to_owned(), heavy);
        let lines = flow(&mut c, "At any [Ammu-Nation], once.", font, strong, 9999.0);
        assert_eq!(
            lines,
            [vec![
                run("At any ", false),
                run("Ammu-Nation", true),
                run(", once. ", false)
            ]]
        );
        // Broken into lines nothing is lost, and what is heavy stays so.
        let lines = flow(&mut c, "In the [parking garage] there.", font, strong, 90.0);
        assert!(lines.len() > 2);
        let heavy: String = lines
            .iter()
            .flatten()
            .filter(|r| r.1)
            .map(|r| r.0.as_str())
            .collect();
        assert_eq!(heavy, "parking garage");
        assert!(flow(&mut c, "", font, strong, 90.0).is_empty());
    }

    /// Nothing told of a card is left out for want of room, at any text size.
    #[test]
    fn all_that_is_told_fits() {
        for text in [1.0, 1.2, 1.4] {
            let v = view(all(), 0, true, text);
            let mut c = Canvas::new(1920, 1080, false).unwrap();
            for k in PACKS.iter().flat_map(|p| p.cards) {
                assert!(
                    details(&mut c, Geo::of(1920, 1080, text), &v, k),
                    "{} at {text}",
                    k.name
                );
            }
        }
    }

    /// Every card can be picked and seen, at every text size and with either
    /// pack alone, and nothing of the game shows through.
    #[test]
    fn paints() {
        for text in [1.0, 1.4] {
            for packs in [all(), vec![&PACKS[0]], vec![&PACKS[1]]] {
                let n: usize = packs.iter().map(|p| p.cards.len()).sum();
                for picked in [0, n - 1] {
                    let (w, h, px) =
                        paint(&view(packs.clone(), picked, true, text), 640, 360).expect("painted");
                    assert_eq!(px.len(), (w * h) as usize);
                    assert!(px.iter().all(|p| p[3] == 255));
                }
            }
        }
        assert!(paint(&view(Vec::new(), 0, false, 1.0), 1280, 720).is_some());
        // With all of the pictures, with one of them only, and with none that is asked for.
        let every: Vec<&str> = wanted(&all()).iter().map(|w| w.file).collect();
        for files in [every.clone(), every[..1].to_vec(), vec!["another"]] {
            for (picked, w, h) in [(0, 640, 360), (4, 640, 360), (16, 860, 360)] {
                let mut v = view(all(), picked, false, 1.4);
                v.pictures = Some(Arc::new(pictures::made_up(files.iter().copied())));
                assert!(paint(&v, w, h).is_some_and(|(.., px)| px.iter().all(|p| p[3] == 255)));
            }
        }
        assert!(paint(&view(all(), 0, false, 1.0), 32, 18).is_none());
    }

    /// Every card has a drawing none of the others has, and the page is painted
    /// with them at any size.
    #[test]
    fn a_card_without_a_picture_has_its_own_drawing() {
        let cards = wanted(&all());
        let numbers = |kind| {
            let of = cards.iter().filter(move |w| w.drawing.0 == kind);
            of.map(|w| w.drawing.1).collect::<Vec<_>>()
        };
        for w in &cards {
            let numbers = numbers(w.drawing.0);
            assert!(numbers.iter().copied().eq(0..numbers.len()), "{}", w.file);
        }
        let read = Arc::new(pictures::load(&cards, None, || None, false, |_| ()));
        assert_eq!(read.len(), cards.len());
        for (w, h) in [(64, 36), (640, 360), (860, 360), (480, 360)] {
            for picked in [0, 6, 20] {
                let mut v = view(all(), picked, true, 1.0);
                v.pictures = Some(read.clone());
                assert!(paint(&v, w, h).is_some_and(|(.., px)| px.iter().all(|p| p[3] == 255)));
            }
        }
    }

    /// The page as a player sees it, in `WOOL_MENU_REAL` (.ppm files beside
    /// the one named), in `WOOL_LANGUAGE`: several cards, the largest text and
    /// with nothing owned. Its cards have what `WOOL_STORE_PICTURES` asks for.
    /// With pictures of `WOOL_MENU_OWN` or of the copy in `WOOL_GAME_DIR` such
    /// files are for the player's eyes only.
    #[test]
    #[ignore = "writes pictures; run with WOOL_MENU_REAL"]
    fn addons_pictures() {
        let Some(path) = std::env::var_os("WOOL_MENU_REAL") else {
            return;
        };
        if let Ok(language) = std::env::var(wool_core::i18n::LANGUAGE) {
            wool_core::i18n::set_language(Some(&language));
        }
        if let Some(dir) = std::env::var_os("WOOL_GAME_DIR") {
            crate::modules::files::mount_at('G', std::path::Path::new(&dir));
        }
        let read = pictures::on().map(|games| {
            // `WOOL_MENU_OWN`: a folder of the player's own.
            let own = std::env::var_os("WOOL_MENU_OWN").map(std::path::PathBuf::from);
            let start = std::time::Instant::now();
            let soon = |first: &Pictures| {
                println!(
                    "{} pictures first, in {} ms",
                    first.len(),
                    start.elapsed().as_millis()
                )
            };
            // With `sealed-pictures`: the pack beside the test's own program.
            let pack = picture_pack::beside_the_program;
            let read = pictures::load(&wanted(&all()), own.as_deref(), pack, games, soon);
            println!(
                "{} pictures in {} ms",
                read.len(),
                start.elapsed().as_millis()
            );
            Arc::new(read)
        });
        let shots = [
            ("first", all(), 0, 1.0),
            ("last", all(), 20, 1.0),
            ("large", all(), 2, 1.4),
            ("none", Vec::new(), 0, 1.0),
        ];
        let cards = PACKS.iter().flat_map(|p| p.cards);
        let each = cards.enumerate().map(|(n, k)| (k.file, all(), n, 1.0));
        for (name, packs, picked, text) in shots.into_iter().chain(each) {
            let sizes = [(2560, 1440), (1920, 1080), (3440, 1440)];
            for (w0, h0) in sizes
                .into_iter()
                .take(if name.contains('-') { 1 } else { 3 })
            {
                let mut v = view(packs.clone(), picked, name != "none", text);
                v.pictures = read.clone();
                let start = std::time::Instant::now();
                let (w, h, px) = paint(&v, w0, h0).unwrap();
                let painted = start.elapsed();
                // What is left for the present: the overlay's copies of it.
                let start = std::time::Instant::now();
                let rgb: Vec<[u8; 3]> = px.iter().map(|&[r, g, b, _]| [r, g, b]).collect();
                let copy = px.clone();
                let left = start.elapsed();
                assert_eq!(rgb.len(), copy.len());
                println!(
                    "{name} {w} x {h}: painted in {:.1} ms, {:.1} ms left for the present",
                    painted.as_secs_f32() * 1e3,
                    left.as_secs_f32() * 1e3
                );
                let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
                for p in px {
                    ppm.extend_from_slice(&p[..3]);
                }
                std::fs::write(
                    std::path::Path::new(&path).with_extension(format!("{name}.{w}x{h}.ppm")),
                    ppm,
                )
                .unwrap();
            }
        }
    }
}
