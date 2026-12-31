// SPDX-License-Identifier: GPL-3.0-or-later
//! Varied weather (`wool_hle::settings::varied_weather`, off by default): the layer picks the weather
//! in free roam, in place of the title's schedule.
//!
//! In each step the title works out two types of weather and how far it is from the one to the other,
//! from its schedule and its clock alone, and makes everything of the picture from these three. They
//! are written over right after that, as the title's own override does at the same place. So the types
//! are the title's, the way from one to the next is its own, and nothing is left behind: once we stop
//! writing, the next step has the schedule's again. No save has the three.
//!
//! Here is what to show ([`Varied::step`]); `weather.rs` reads and writes the title. The time is the
//! title's play time, which stands still in its pause menu.
//!
//! The figures are in two places: how fast it goes in [`Rhythm`], how often each sky comes in
//! [`ROWS`]. In either rhythm a bit under a half of the time is clear, a third cloudy, a fifth rain of
//! some kind, about 3 in 100 a storm, and a mist is mostly for the morning.

/// What is on screen: `t` of the way (0 to 1) from the type `prev` to the type `next`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Blend {
    pub prev: i32,
    pub next: i32,
    pub t: f32,
}

impl Blend {
    /// As it looks: a type that turns to itself has arrived, and a number that is none counts so too.
    fn tidy(self) -> Self {
        let t = if self.prev == self.next || self.t.is_nan() { 1.0 } else { self.t.clamp(0.0, 1.0) };
        Self { t, ..self }
    }
}

/// The skies the choice is made between. Weather only the story brings has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sky {
    Clear,
    Mist,
    Cloud,
    Shower,
    Rain,
    Storm,
}

const SKIES: [Sky; 6] = [Sky::Clear, Sky::Mist, Sky::Cloud, Sky::Shower, Sky::Rain, Sky::Storm];

/// How often each sky follows on the one of the row, in the order of [`SKIES`]: a storm comes out of
/// rain and goes back to it, and a clear sky clouds over first.
const ROWS: [[f32; 6]; 6] = [
    [24.0, 10.0, 50.0, 16.0, 0.0, 0.0],
    [60.0, 0.0, 30.0, 10.0, 0.0, 0.0],
    [50.0, 6.0, 12.0, 20.0, 10.0, 2.0],
    [40.0, 4.0, 34.0, 0.0, 16.0, 6.0],
    [25.0, 5.0, 32.0, 18.0, 0.0, 20.0],
    [10.0, 0.0, 45.0, 25.0, 20.0, 0.0],
];
/// What a mist's figure is times outside the hours it belongs to.
const MIST_BY_DAY: f32 = 0.3;
const MIST_HOURS: std::ops::Range<i32> = 4..10;

impl Sky {
    /// Of a kind by its name in `KINDS`.
    pub(super) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "high pressure" | "sunny" | "clear" => Self::Clear,
            "misty" | "fog" => Self::Mist,
            "clouds" | "light overcast" | "overcast" | "dark overcast" => Self::Cloud,
            "drizzle" | "shower" | "showers" => Self::Shower,
            "heavy shower" | "rain" | "heavy rain" => Self::Rain,
            "thunder" | "thunder and lightning" | "thunderstorm" => Self::Storm,
            _ => return None,
        })
    }

    /// Which part of a rhythm's stand is its own, from the shortest (0) to the longest (1): a clear sky
    /// stays longest.
    fn stands(self) -> (f32, f32) {
        match self {
            Self::Clear => (0.25, 1.0),
            Self::Mist => (0.0, 0.375),
            Self::Cloud | Self::Rain => (0.0, 0.5),
            Self::Shower | Self::Storm => (0.0, 0.25),
        }
    }
}

/// How fast the weather goes, in seconds of play: all there is to a rhythm.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Rhythm {
    /// The shortest and the longest time a weather stands once it is there.
    pub stand: (f32, f32),
    /// The shortest and the longest way from one to the next.
    pub blend: (f32, f32),
    /// A whole blend of somebody else's that is under way when ours goes on from it.
    pub finish: f32,
}

/// A change every 5 to 14 minutes.
pub(super) const CALM: Rhythm = Rhythm { stand: (240.0, 720.0), blend: (75.0, 120.0), finish: 30.0 };
/// A change every 20 to 30 seconds. No blend is to be shorter than these 10 s: the title lets three of
/// its values follow by a tenth a second at most (`0x237_13C0`), and most of what it shows of a type
/// is between 0 and 1.
pub(super) const FAST: Rhythm = Rhythm { stand: (10.0, 20.0), blend: (10.0, 10.0), finish: 10.0 };

impl Rhythm {
    fn stand_of(&self, sky: Sky, random: &mut Random) -> f32 {
        let (shortest, longest) = self.stand;
        shortest + (longest - shortest) * random.within(sky.stands())
    }
}

/// Each part of the way back to the schedule.
const BACK_SEC: f32 = 15.0;
/// After a load or at the start of a session the schedule is left to settle so long.
const REST_SEC: f32 = 60.0;

/// A type that may be shown. `far`: 0 it is in the part of the season that runs, 1 in the season's
/// other part, 2 a base type, 3 in another season.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Candidate {
    pub index: i32,
    pub sky: Sky,
    pub far: u8,
}

/// Small and quick; the weather needs no better.
pub(super) struct Random(pub u64);

impl Random {
    /// From 0 to below 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn within(&mut self, (least, most): (f32, f32)) -> f32 {
        least + (most - least) * self.next()
    }
}

/// The next type.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Choice {
    pub index: i32,
    pub sky: Sky,
}

/// What follows on the type `now` of the sky `sky` (none known: as if clouds), at the hour `hour`.
/// First the sky, by [`ROWS`], of those there is a type for; then a type of it, the nearest there are.
pub(super) fn choose(now: i32, sky: Option<Sky>, hour: i32, all: &[Candidate], random: &mut Random) -> Option<Choice> {
    let from = sky.unwrap_or(Sky::Cloud);
    let nearest = |to: Sky| -> Vec<i32> {
        let of = |c: &&Candidate| c.sky == to && c.index != now;
        let Some(far) = all.iter().filter(of).map(|c| c.far).min() else { return Vec::new() };
        // The same sky again is only a change if it is the season's.
        if to == from && far > 1 {
            return Vec::new();
        }
        all.iter().filter(of).filter(|c| c.far == far).map(|c| c.index).collect()
    };
    let types = SKIES.map(nearest);
    let mut row = ROWS[from as usize];
    if !MIST_HOURS.contains(&hour) {
        row[Sky::Mist as usize] *= MIST_BY_DAY;
    }
    for (weight, types) in row.iter_mut().zip(&types) {
        if types.is_empty() {
            *weight = 0.0;
        }
    }
    let mut at = random.next() * row.iter().sum::<f32>();
    let possible = || (0..SKIES.len()).filter(|&i| row[i] > 0.0);
    let to = possible()
        .find(|&i| {
            at -= row[i];
            at < 0.0
        })
        .or_else(|| possible().last())?;
    let of = &types[to];
    let index = of[((random.next() * of.len() as f32) as usize).min(of.len() - 1)];
    Some(Choice { index, sky: SKIES[to] })
}

/// What the step has to know of the title's types.
pub(super) trait Types {
    fn sky(&self, index: i32) -> Option<Sky>;
    /// Whether ours may go on from it: not if only the story brings it.
    fn ordinary(&self, index: i32) -> bool;
    fn next(&self, now: i32, random: &mut Random) -> Option<Choice>;
}

/// How the title stands in this step.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Now {
    /// The option is on, in free roam, and nothing holds the weather.
    Ours,
    /// The schedule's again, by a blend: the option is off, or a mission has begun.
    Schedule(&'static str),
    /// A script's timed change to this type lies over what is on screen, more of it from step to step.
    /// It began on what is there, so that stays as it is. `whole`: nothing of it is to be seen any more.
    Covered { over: i32, whole: bool },
    /// A script keeps the weather as it is: the title works nothing out, and what is there stays.
    Kept,
    /// A script has set the weather, and what the title has is what is on screen: ours is over at once.
    Held(&'static str),
    /// Another session or none: ours is over, and what was on screen counts no more.
    Gone(&'static str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Event {
    /// To another type, in so many seconds, for so many.
    Changes { to: i32, blend: f32, stand: f32 },
    /// From the weather that stands, which is held for so many seconds first.
    GoesOn { from: i32, stand: f32 },
    /// Only the story brings what stands: the schedule takes it away first.
    Waits(i32),
    /// On the way back to the schedule.
    GoesBack(&'static str),
    /// The schedule's weather is on screen again.
    Back,
    Dropped(&'static str),
}

pub(super) struct Varied {
    /// What we wrote last; none while the weather is the title's.
    shown: Option<Blend>,
    /// What the title worked out last.
    title: Blend,
    /// What a script has on screen, while it has; ours goes on from it.
    left: Option<Blend>,
    /// Of `shown.t`, a second.
    rate: f32,
    /// How long the type that is shown or on its way stands, still.
    stand: f32,
    rest: f32,
    /// Of the last step in which the weather was ours.
    rhythm: Rhythm,
    /// The option was turned on just now: the first change comes at once.
    eager: bool,
    leaving: bool,
    waits: bool,
    random: Random,
}

impl Varied {
    pub(super) const fn new(seed: u64) -> Self {
        Self {
            shown: None,
            title: Blend { prev: -1, next: -1, t: 1.0 },
            left: None,
            rate: 0.0,
            stand: 0.0,
            rest: 0.0,
            rhythm: CALM,
            eager: false,
            leaving: false,
            waits: false,
            random: Random(seed),
        }
    }

    pub(super) fn shown(&self) -> Option<Blend> {
        self.shown
    }

    /// The option was turned on just now. `seed` makes this play's weather its own.
    pub(super) fn asked(&mut self, seed: u64) {
        self.left = None;
        self.rest = 0.0;
        self.eager = true;
        self.random = Random(self.random.0 ^ seed);
    }

    /// Another session or a load: nothing of before counts, and the schedule settles first.
    pub(super) fn drop_it(&mut self) -> bool {
        self.left = None;
        self.rest = REST_SEC;
        self.eager = false;
        self.leaving = false;
        self.waits = false;
        self.shown.take().is_some()
    }

    /// A step of `dt` seconds, after the title worked out `title`. Returns what to write in its place,
    /// or none to leave that as it is.
    pub(super) fn step(
        &mut self,
        title: Blend,
        now: Now,
        dt: f32,
        rhythm: &Rhythm,
        types: &impl Types,
    ) -> (Option<Blend>, Option<Event>) {
        // Still as we wrote it: the title worked nothing out this time, and what it had last counts.
        if self.shown != Some(title) {
            self.title = title.tidy();
        }
        match now {
            Now::Gone(why) => {
                let event = self.drop_it().then_some(Event::Dropped(why));
                return (None, event);
            }
            Now::Held(why) => {
                self.left = Some(title.tidy());
                (self.leaving, self.eager) = (false, false);
                let event = self.shown.take().map(|_| Event::Dropped(why));
                return (None, event);
            }
            Now::Kept => {
                if self.shown.is_none() {
                    self.left = Some(title.tidy());
                }
                return (None, None);
            }
            Now::Covered { over, whole } => {
                self.eager = false;
                self.left = whole.then_some(Blend { prev: over, next: over, t: 1.0 });
                return (self.shown, None);
            }
            Now::Schedule(why) => {
                // (What a script had on screen when it let go is hidden or gone by the title's own doing.)
                if self.left.take().is_some() {
                    self.shown = None;
                }
                self.eager = false;
                return self.go_back(why, dt);
            }
            Now::Ours => {}
        }
        // What stands on screen, if it is not ours to begin with: a script's, else the schedule's.
        let stands = match (self.left.take(), self.shown) {
            (Some(left), _) => Some(left),
            (None, Some(_)) => None,
            (None, None) => {
                self.rest -= dt;
                if self.rest > 0.0 {
                    return (None, None);
                }
                Some(self.title)
            }
        };
        let mut event = None;
        if let Some(from) = stands {
            if !types.ordinary(from.next) || (from.t < 1.0 && !types.ordinary(from.prev)) {
                self.shown = None;
                let event = (!std::mem::replace(&mut self.waits, true)).then_some(Event::Waits(from.next));
                return (None, event);
            }
            self.waits = false;
            self.leaving = true;
            self.shown = Some(from);
        }
        let Some(mut shown) = self.shown else { return (None, None) };
        let before = std::mem::replace(&mut self.rhythm, *rhythm);
        if before != *rhythm {
            self.take_up(rhythm, &before, shown.next, types);
        }
        // From the title's weather, or from the middle of the way back to it: what is under way is
        // brought to its end, and that is held first, unless the option was turned on just now.
        if std::mem::take(&mut self.leaving) {
            self.rate = 1.0 / rhythm.finish;
            self.stand = 0.0;
            if !std::mem::take(&mut self.eager) {
                self.stand = rhythm.stand_of(types.sky(shown.next).unwrap_or(Sky::Cloud), &mut self.random);
                event = Some(Event::GoesOn { from: shown.next, stand: self.stand });
            }
        }
        if shown.t < 1.0 {
            shown.t = (shown.t + dt * self.rate).min(1.0);
        } else {
            self.stand -= dt;
            if self.stand <= 0.0 {
                match types.next(shown.next, &mut self.random) {
                    Some(to) => {
                        let blend = self.random.within(rhythm.blend);
                        shown = Blend { prev: shown.next, next: to.index, t: 0.0 };
                        self.rate = 1.0 / blend;
                        self.stand = rhythm.stand_of(to.sky, &mut self.random);
                        event = Some(Event::Changes { to: to.index, blend, stand: self.stand });
                    }
                    // Nothing to choose from now.
                    None => self.stand = rhythm.stand.1,
                }
            }
        }
        self.shown = Some(shown);
        (self.shown, event)
    }

    /// The player chose another rhythm: it counts at once. In a faster one what is left of the stand is
    /// no more than its longest, and a blend under way goes on at its speed. In a slower one that blend
    /// ends as it began, and the weather `there` gets a stand of the new one, so as not to go right after.
    fn take_up(&mut self, rhythm: &Rhythm, before: &Rhythm, there: i32, types: &impl Types) {
        if rhythm.stand.1 < before.stand.1 {
            self.stand = self.stand.min(rhythm.stand.1);
            self.rate = self.rate.max(1.0 / rhythm.blend.1);
        } else {
            self.stand = rhythm.stand_of(types.sky(there).unwrap_or(Sky::Cloud), &mut self.random);
        }
    }

    /// A step of the way back to what the title works out.
    fn go_back(&mut self, why: &'static str, dt: f32) -> (Option<Blend>, Option<Event>) {
        let Some(shown) = self.shown else {
            self.leaving = false;
            return (None, None);
        };
        let event = (!std::mem::replace(&mut self.leaving, true)).then_some(Event::GoesBack(why));
        self.shown = nearer(shown, self.title, dt / BACK_SEC);
        if self.shown.is_none() {
            self.leaving = false;
            return (None, Some(Event::Back));
        }
        (self.shown, event)
    }
}

/// `shown`, a step of `step` nearer to `title`; none once they are the same. Only one type turns to
/// one other at a time, and never does one jump: what is under way is brought to its end, then the way
/// leads to the nearer of the title's two, and along between them to where the title is.
fn nearer(shown: Blend, title: Blend, step: f32) -> Option<Blend> {
    let Blend { prev, next, t } = shown;
    if title.prev != title.next && (prev, next) == (title.prev, title.next) {
        let away = title.t - t;
        return (away.abs() > step).then(|| Blend { t: t + step.copysign(away), ..shown });
    }
    if t < 1.0 {
        return Some(Blend { t: (t + step).min(1.0), ..shown });
    }
    if next == title.next {
        // (There already, where the title has arrived.)
        return (title.t < 1.0).then_some(Blend { t: 1.0, ..title });
    }
    if next == title.prev {
        return Some(Blend { t: 0.0, ..title });
    }
    let to = if title.t >= 0.5 { title.next } else { title.prev };
    Some(Blend { prev: next, next: to, t: 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.1;

    fn blend(prev: i32, next: i32, t: f32) -> Blend {
        Blend { prev, next, t }
    }

    fn candidates() -> Vec<Candidate> {
        let of = |index, sky, far| Candidate { index, sky, far };
        vec![
            of(48, Sky::Clear, 0),
            of(50, Sky::Clear, 0),
            of(52, Sky::Clear, 0),
            of(54, Sky::Mist, 1),
            of(58, Sky::Cloud, 0),
            of(5, Sky::Cloud, 2),
            of(61, Sky::Shower, 0),
            of(8, Sky::Rain, 2),
            of(140, Sky::Rain, 3),
            of(10, Sky::Storm, 2),
        ]
    }

    /// A hurricane, which only the story brings.
    const STORY: i32 = 11;

    struct Some10(Vec<Candidate>);

    impl Types for Some10 {
        fn sky(&self, index: i32) -> Option<Sky> {
            self.0.iter().find(|c| c.index == index).map(|c| c.sky)
        }

        fn ordinary(&self, index: i32) -> bool {
            index != STORY
        }

        fn next(&self, now: i32, random: &mut Random) -> Option<Choice> {
            choose(now, self.sky(now), 14, &self.0, random)
        }
    }

    fn types() -> Some10 {
        Some10(candidates())
    }

    /// What is seen of each type. A jump is a step in which this differs by more than the blend allows.
    fn seen(b: Blend) -> impl Fn(i32) -> f32 {
        move |i| (if b.prev == i { 1.0 - b.t } else { 0.0 }) + (if b.next == i { b.t } else { 0.0 })
    }

    fn no_jump(a: Blend, b: Blend, most: f32) {
        for i in [a.prev, a.next, b.prev, b.next] {
            let by = (seen(a)(i) - seen(b)(i)).abs();
            assert!(by <= most, "#{i} by {by}: {a:?} -> {b:?}");
        }
    }

    /// Plays `steps` steps in `rhythm`; the part of the time each sky had.
    fn play(rhythm: &Rhythm, steps: u32, dt: f32) -> [f32; 6] {
        let types = types();
        let mut v = Varied::new(7);
        v.asked(0);
        let title = blend(50, 48, 0.4);
        let (mut last, mut since, mut changes) = (title, 0.0f32, 0);
        let mut had = [0u32; 6];
        let shortest = rhythm.stand.0 + rhythm.blend.0;
        let longest = rhythm.stand.1 + rhythm.blend.1;
        for step in 0..steps {
            let (wrote, event) = v.step(title, Now::Ours, dt, rhythm, &types);
            let shown = wrote.expect("ours from the first step");
            no_jump(last, shown, dt / rhythm.finish.min(rhythm.blend.0) + 1e-3);
            since += dt;
            if let Some(Event::Changes { to, blend, stand }) = event {
                assert_eq!((shown.prev, shown.next, shown.t), (last.next, to, 0.0));
                assert_ne!(to, last.next);
                assert!((rhythm.blend.0..=rhythm.blend.1).contains(&blend), "{blend}");
                assert!((rhythm.stand.0..=rhythm.stand.1).contains(&stand), "{stand}");
                if changes == 0 {
                    assert!(since < rhythm.finish + 1.0, "the first at once, after the title's own blend");
                } else {
                    assert!((shortest - 0.5..=longest + 1.0).contains(&since), "{since} s at step {step}");
                }
                (since, changes) = (0.0, changes + 1);
            }
            let on = if shown.t >= 0.5 { shown.next } else { shown.prev };
            had[types.sky(on).unwrap() as usize] += 1;
            last = shown;
        }
        assert!(changes > 200, "{changes}");
        had.map(|n| n as f32 / steps as f32)
    }

    #[test]
    fn both_rhythms_keep_their_times_and_much_the_same_shares() {
        // 200 hours of the one, 5 of the other.
        for (rhythm, steps, dt) in [(&CALM, 200 * 3600 * 4, 0.25), (&FAST, 5 * 3600 * 20, 0.05)] {
            let part = play(rhythm, steps, dt);
            assert!((0.35..0.55).contains(&part[Sky::Clear as usize]), "{part:?}");
            assert!(part.iter().skip(1).all(|&p| p < part[0]), "{part:?}");
            assert!((0.10..0.27).contains(&(part[Sky::Shower as usize] + part[Sky::Rain as usize])), "{part:?}");
            assert!((0.005..0.06).contains(&part[Sky::Storm as usize]), "{part:?}");
            assert!(part[Sky::Mist as usize] > 0.0, "{part:?}");
        }
    }

    /// The title follows a blend by a tenth a second at most in three of its values.
    #[test]
    fn no_blend_is_faster_than_the_title_can_follow() {
        for rhythm in [CALM, FAST] {
            assert!(rhythm.blend.0 >= 10.0 && rhythm.finish >= 10.0 && BACK_SEC >= 10.0, "{rhythm:?}");
            assert!(rhythm.blend.0 <= rhythm.blend.1 && rhythm.stand.0 < rhythm.stand.1);
        }
    }

    /// Takes up `new` where `v` is: the seconds until the blend under way is over (0 without one) and
    /// from then to the next change. Nothing jumps meanwhile.
    fn until_the_next_change(v: &mut Varied, new: &Rhythm) -> (f32, f32) {
        let (types, title) = (types(), blend(50, 50, 1.0));
        let mut last = v.shown().unwrap();
        let (mut blending, mut standing) = (0, 0);
        loop {
            let (wrote, event) = v.step(title, Now::Ours, DT, new, &types);
            let shown = wrote.unwrap();
            no_jump(last, shown, DT / 10.0 + 1e-4);
            if matches!(event, Some(Event::Changes { .. })) {
                return (blending as f32 * DT, standing as f32 * DT);
            }
            if last.t < 1.0 {
                blending += 1;
            } else {
                standing += 1;
            }
            last = shown;
        }
    }

    #[test]
    fn another_rhythm_counts_at_once() {
        // In `old`, `steps` after a change.
        let after = |old: &Rhythm, steps: u32| {
            let mut v = Varied::new(3);
            v.asked(0);
            for _ in 0..=steps {
                v.step(blend(50, 50, 1.0), Now::Ours, DT, old, &types());
            }
            v
        };
        // Calm to fast, in the middle of a stand: the longest fast one at most.
        let mut v = after(&CALM, 1300);
        assert!(v.shown().unwrap().t == 1.0 && v.stand > 60.0, "{}", v.stand);
        let (blending, standing) = until_the_next_change(&mut v, &FAST);
        assert!(blending == 0.0 && standing <= FAST.stand.1 + 0.5, "{standing}");
        assert_eq!(v.rate, 1.0 / FAST.blend.0);
        // And in the middle of a blend, which goes on at the fast one's speed.
        let mut v = after(&CALM, 100);
        let left = 1.0 - v.shown().unwrap().t;
        assert!(left > 0.8);
        let (blending, standing) = until_the_next_change(&mut v, &FAST);
        assert!((blending - left * FAST.blend.1).abs() < 0.5, "{blending}");
        assert!(standing <= FAST.stand.1 + 0.5, "{standing}");
        // Fast to calm, in the middle of a stand: a calm one from now on.
        let mut v = after(&FAST, 130);
        assert!(v.shown().unwrap().t == 1.0);
        let (blending, standing) = until_the_next_change(&mut v, &CALM);
        assert!(blending == 0.0 && standing >= CALM.stand.0 - 1.0, "{standing}");
        // And in the middle of a blend, which ends at its own speed.
        let mut v = after(&FAST, 50);
        let (blending, standing) = until_the_next_change(&mut v, &CALM);
        assert!((blending - 5.0).abs() < 0.5, "{blending}");
        assert!(standing >= CALM.stand.0 - 1.0, "{standing}");
    }

    #[test]
    fn the_nearest_types_are_taken_and_none_twice_in_a_row() {
        let mut random = Random(3);
        let mut rain = Vec::new();
        for _ in 0..4000 {
            let choice = choose(58, Some(Sky::Cloud), 14, &candidates(), &mut random).unwrap();
            // The one cloudy type of the season is on screen, and the base type is no change.
            assert_ne!(choice.sky, Sky::Cloud);
            assert_ne!(choice.index, 140, "another season's while there is a base type");
            rain.push(choice.sky == Sky::Rain);
        }
        assert!(rain.contains(&true));
        // A sky of no known kind goes on as clouds do; with nothing to choose from, nothing is chosen.
        assert!(choose(129, None, 14, &candidates(), &mut random).is_some());
        assert_eq!(choose(50, Some(Sky::Clear), 14, &[], &mut random), None);
        let alone = [Candidate { index: 50, sky: Sky::Clear, far: 0 }];
        assert_eq!(choose(50, Some(Sky::Clear), 14, &alone, &mut random), None);
    }

    #[test]
    fn mist_is_for_the_morning() {
        let mut random = Random(5);
        let mut mists = |hour| {
            let mut next = || choose(50, Some(Sky::Clear), hour, &candidates(), &mut random).unwrap().sky;
            (0..6000).filter(|_| next() == Sky::Mist).count()
        };
        let (morning, day) = (mists(6), mists(15));
        assert!(morning > 2 * day && day > 0, "{morning} {day}");
    }

    /// Goes back from `shown` while the title does `title(step)`; the steps it took.
    fn back(shown: Blend, title: impl Fn(u32) -> Blend) -> u32 {
        let mut v = Varied::new(1);
        v.shown = Some(shown);
        let mut last = shown;
        for step in 0..2000 {
            let theirs = title(step);
            let (wrote, event) = v.step(theirs, Now::Schedule("test"), DT, &CALM, &types());
            let most = 2.0 * DT / BACK_SEC + 1e-4;
            match wrote {
                Some(b) => {
                    no_jump(last, b, most);
                    last = b;
                }
                None => {
                    assert_eq!(event, Some(Event::Back));
                    no_jump(last, theirs, most);
                    assert!(v.shown().is_none());
                    return step;
                }
            }
        }
        panic!("not back: {last:?}");
    }

    #[test]
    fn the_way_back_ends_where_the_title_is_and_nothing_jumps() {
        let limit = (3.0 * BACK_SEC / DT) as u32 + 5;
        for shown in [blend(58, 8, 0.0), blend(58, 8, 0.4), blend(8, 58, 1.0), blend(50, 48, 0.9), blend(48, 50, 0.3)] {
            for t in [0.0, 0.3, 0.8, 1.0] {
                assert!(back(shown, |_| blend(50, 48, t)) <= limit, "{shown:?} {t}");
            }
            assert!(back(shown, |_| blend(48, 48, 0.0)) <= limit, "{shown:?}");
        }
        // The title goes on meanwhile, and turns to its next type on our way.
        let on = |step: u32| {
            let t = step as f32 * 0.002;
            if t < 0.3 { blend(50, 48, (0.7 + t).min(1.0)) } else { blend(48, 52, (t - 0.3).min(1.0)) }
        };
        assert!(back(blend(58, 8, 0.5), on) < 2 * limit);
    }

    #[test]
    fn it_begins_at_once_when_asked_and_after_a_load_the_schedule_settles_first() {
        let title = blend(50, 50, 0.0);
        let types = types();
        let mut v = Varied::new(9);
        v.asked(1);
        let (_, event) = v.step(title, Now::Ours, DT, &CALM, &types);
        assert!(matches!(event, Some(Event::Changes { .. })), "{event:?}");
        // Off and on again, on the way back and after it.
        assert!(matches!(v.step(title, Now::Schedule("off"), DT, &CALM, &types).1, Some(Event::GoesBack("off"))));
        v.asked(1);
        let (wrote, _) = v.step(title, Now::Ours, DT, &CALM, &types);
        assert!(wrote.is_some_and(|b| b.t < 1.0));
        while v.step(title, Now::Schedule("off"), DT, &CALM, &types).1 != Some(Event::Back) {}
        v.asked(1);
        assert!(matches!(v.step(title, Now::Ours, DT, &CALM, &types).1, Some(Event::Changes { .. })));
        // A load.
        assert!(v.drop_it() && !v.drop_it());
        let rested = (0..).find(|_| v.step(title, Now::Ours, DT, &CALM, &types).0.is_some()).unwrap();
        assert!((590..=610).contains(&rested), "{rested}");
        assert_eq!(v.step(title, Now::Gone("none"), DT, &CALM, &types), (None, Some(Event::Dropped("none"))));
        assert_eq!(v.step(title, Now::Gone("none"), DT, &CALM, &types), (None, None), "said once");
    }

    /// Goes on from `on_screen` in the step after `v` was held: the same picture, held, then a slow change.
    fn goes_on_from(v: &mut Varied, on_screen: Blend, title: Blend) {
        let types = types();
        let (wrote, event) = v.step(title, Now::Ours, DT, &CALM, &types);
        let mut last = wrote.expect("ours at once");
        no_jump(on_screen, last, DT / CALM.finish + 1e-4);
        assert!(matches!(event, Some(Event::GoesOn { from, stand })
            if from == on_screen.next && (CALM.stand.0..=CALM.stand.1).contains(&stand)), "{event:?}");
        let held = (1u32..)
            .find(|_| {
                let (wrote, event) = v.step(title, Now::Ours, DT, &CALM, &types);
                let shown = wrote.unwrap();
                no_jump(last, shown, DT / CALM.finish + 1e-4);
                last = shown;
                matches!(event, Some(Event::Changes { .. }))
            })
            .unwrap();
        assert!(held as f32 * DT >= CALM.stand.0 - 1.0, "held first: {held}");
        assert_eq!(last.prev, on_screen.next);
    }

    #[test]
    fn after_a_mission_it_goes_on_from_what_stands() {
        // The schedule's weather, which it had gone back to; also in the middle of the title's own blend.
        for title in [blend(50, 48, 1.0), blend(50, 48, 0.4)] {
            let mut v = Varied::new(2);
            v.shown = Some(blend(58, 61, 0.5));
            while v.step(title, Now::Schedule("mission"), DT, &CALM, &types()).1 != Some(Event::Back) {}
            goes_on_from(&mut v, title, title);
        }
        // Over before it was back: from the middle of the way.
        let mut v = Varied::new(2);
        v.shown = Some(blend(58, 61, 1.0));
        let schedule = blend(50, 48, 1.0);
        let on_the_way = (0..40).fold(None, |_, _| v.step(schedule, Now::Schedule("mission"), DT, &CALM, &types()).0);
        goes_on_from(&mut v, on_the_way.unwrap(), schedule);
        // A script's lock, though the schedule has something else by then.
        let locked = blend(8, 8, 0.0);
        let mut v = Varied::new(2);
        v.shown = Some(blend(58, 61, 0.5));
        let dropped = v.step(locked, Now::Held("lock"), DT, &CALM, &types());
        assert_eq!(dropped, (None, Some(Event::Dropped("lock"))));
        assert_eq!(v.step(locked, Now::Held("lock"), DT, &CALM, &types()), (None, None));
        goes_on_from(&mut v, locked, schedule);
        // Let go within a mission: that goes on with the schedule, and what the lock had counts no more.
        v.step(locked, Now::Held("lock"), DT, &CALM, &types());
        assert_eq!(v.step(schedule, Now::Schedule("mission"), DT, &CALM, &types()), (None, None));
        goes_on_from(&mut v, schedule, schedule);
    }

    #[test]
    fn the_storys_weather_is_taken_away_by_the_schedule_first() {
        let mut v = Varied::new(2);
        let types = types();
        v.step(blend(STORY, STORY, 1.0), Now::Held("lock"), DT, &CALM, &types);
        // The schedule comes back by a blend of the title's own, or at once: not ours to touch.
        let leaving = blend(STORY, 50, 0.3);
        assert_eq!(v.step(leaving, Now::Ours, DT, &CALM, &types), (None, Some(Event::Waits(STORY))));
        assert_eq!(v.step(leaving, Now::Ours, DT, &CALM, &types), (None, None), "said once");
        goes_on_from(&mut v, blend(STORY, 50, 1.0), blend(STORY, 50, 1.0));
    }

    #[test]
    fn under_a_scripts_timed_change_it_stays_still_and_goes_on_from_that_after() {
        let title = blend(50, 48, 0.2);
        let ours = blend(58, 61, 0.5);
        let types = types();
        let mut v = Varied::new(2);
        v.shown = Some(ours);
        for whole in [false, false, true] {
            let now = Now::Covered { over: 8, whole };
            assert_eq!(v.step(title, now, DT, &CALM, &types), (Some(ours), None));
        }
        goes_on_from(&mut v, blend(8, 8, 1.0), title);
        // Broken off halfway: what is beneath it goes on.
        let mut v = Varied::new(2);
        (v.shown, v.rate, v.stand) = (Some(ours), 0.01, 300.0);
        v.step(title, Now::Covered { over: 8, whole: false }, DT, &CALM, &types);
        no_jump(ours, v.step(title, Now::Ours, DT, &CALM, &types).0.unwrap(), 0.01);
        // With nothing of ours there, nothing is written.
        let mut v = Varied::new(2);
        assert_eq!(v.step(title, Now::Covered { over: 8, whole: false }, DT, &CALM, &types), (None, None));
    }

    /// Frozen by a script, the title works nothing out: what it has is what we wrote. Nothing is
    /// written then either, and after it the weather goes on from there.
    #[test]
    fn a_freeze_keeps_what_is_there_and_ours_goes_on_after_it() {
        let types = types();
        let mut v = Varied::new(4);
        v.title = blend(50, 48, 1.0);
        (v.shown, v.rate, v.stand) = (Some(blend(58, 61, 0.5)), 0.01, 300.0);
        assert_eq!(v.step(blend(58, 61, 0.5), Now::Kept, DT, &CALM, &types), (None, None));
        assert_eq!(v.title, blend(50, 48, 1.0), "ours is not taken for the title's");
        let shown = v.step(blend(50, 48, 1.0), Now::Ours, DT, &CALM, &types).0.unwrap();
        no_jump(blend(58, 61, 0.5), shown, 0.01);
        // The title's own weather frozen: the same.
        let mut v = Varied::new(4);
        v.step(blend(61, 61, 1.0), Now::Kept, DT, &CALM, &types);
        goes_on_from(&mut v, blend(61, 61, 1.0), blend(50, 48, 1.0));
    }
}
