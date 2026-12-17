use super::*;

// Each pass consumes whole children. Zoom can reveal a branch but never
// reassigns an interruption or changes the extent of its parent.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Activity,
    Task,
    Session,
}

fn project(c: &Card) -> Option<&str> {
    c.subcategory
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn topics(c: &Card) -> Vec<String> {
    c.display_title()
        .split(|ch: char| !ch.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| {
            w.chars().count() >= 3
                && !matches!(
                    w.as_str(),
                    "для"
                        | "при"
                        | "как"
                        | "работа"
                        | "материалом"
                        | "просмотр"
                        | "google"
                        | "chrome"
                        | "desktop"
                        | "вкладка"
                        | "новая"
                        | "экран"
                )
        })
        .collect()
}

struct Context<'a> {
    day: &'a Day,
    keywords: Vec<Vec<String>>,
    events: Vec<f32>,
}

impl Context<'_> {
    // For fragmented activity, prefer recurring apps over a single long tab.
    fn representative(&self, block: &mut Block) {
        if block.members.len() < 2 {
            return;
        }
        let mut totals = std::collections::HashMap::new();
        let mut candidates = Vec::new();
        for &i in &block.members {
            let c = &self.day.cards[i];
            let duration = (offset_minutes(&c.end) - offset_minutes(&c.start)).rem_euclid(1440.);
            let key = (
                c.display_category(),
                c.apps.primary.as_deref().unwrap_or(c.display_title()),
            );
            let score = if self.keywords[i].is_empty() && c.user_title.is_none() {
                duration * 0.1
            } else {
                duration
            };
            *totals.entry(key).or_insert(0.) += score;
            candidates.push((i, key, score));
        }
        if let Some((i, key, _)) = candidates.into_iter().max_by(|a, b| {
            totals[&a.1]
                .total_cmp(&totals[&b.1])
                .then(a.2.total_cmp(&b.2))
        }) {
            block.item = Item::Card(i);
            block.weight = totals[&key];
        }
    }

    fn adjacent(&self, a: &Block, b: &Block) -> bool {
        let (Item::Card(i), Item::Card(j)) = (a.item, b.item) else {
            return false;
        };
        let idle = |i: usize| self.day.cards[i].display_category() == "idle";
        idle(i) == idle(j)
            && (0.0..5.0).contains(&(b.start - a.end))
            && !self.events.iter().any(|t| (a.end..=b.start).contains(t))
    }

    fn related(&self, a: &Block, b: &Block, kind: Kind) -> bool {
        let (Item::Card(i), Item::Card(j)) = (a.item, b.item) else {
            return false;
        };
        let (x, y) = (&self.day.cards[i], &self.day.cards[j]);
        if x.display_category() != y.display_category() {
            return false;
        }
        if let (Some(p), Some(q)) = (project(x), project(y)) {
            if p != q {
                return false;
            }
            if kind != Kind::Activity {
                return true;
            }
        }
        if x.display_title() == y.display_title() && !x.display_title().is_empty() {
            return true;
        }
        let same_app = x.apps.primary.is_some() && x.apps.primary == y.apps.primary;
        let common = self.keywords[i]
            .iter()
            .filter(|w| self.keywords[j].contains(w))
            .count();
        match kind {
            Kind::Activity => {
                same_app
                    && (common >= 2
                        || x.display_category() == "distraction"
                        || (a.len() <= 5. && b.len() <= 5.))
            }
            Kind::Task => common >= 2 || (same_app && common > 0),
            Kind::Session => {
                common > 0
                    || (same_app && x.display_category() != "work")
                    || (a.len().min(b.len()) < 15.
                        && a.members.iter().any(|&left| {
                            b.members.iter().any(|&right| {
                                let u = &self.day.cards[left];
                                let v = &self.day.cards[right];
                                u.display_category() == x.display_category()
                                    && v.display_category() == y.display_category()
                                    && self.keywords[left]
                                        .iter()
                                        .any(|w| self.keywords[right].contains(w))
                            })
                        }))
            }
        }
    }

    fn group(&self, input: Vec<Block>, kind: Kind) -> Vec<Block> {
        let mut out: Vec<Block> = Vec::new();
        for b in input {
            if let Some(a) = out.last_mut()
                && self.adjacent(a, &b)
                && self.related(a, &b, kind)
                && match kind {
                    Kind::Activity => a.len() < 12. && (a.len() <= 5. || b.len() <= 5.),
                    Kind::Task => a.len() < 55.,
                    Kind::Session => a.len() < 180.,
                }
            {
                a.append(b, kind);
            } else {
                out.push(b);
            }
        }
        if kind != Kind::Activity {
            return out;
        }

        // Resolve brief excursions only after accumulating consecutive slices.
        // A return to the same task gives stronger evidence than proximity.
        let mut result: Vec<Block> = Vec::new();
        let mut rest = out.into_iter().peekable();
        while let Some(b) = rest.next() {
            if let Some(a) = result.last_mut()
                && let Some(c) = rest.peek()
                && self.adjacent(a, &b)
                && self.adjacent(&b, c)
                && self.related(a, c, Kind::Session)
                && b.len() <= ((a.len() + c.len()) * 0.2).clamp(3., 8.)
            {
                a.append(b, kind);
                let resumed = rest.next().unwrap();
                if resumed.len() <= 5. || a.len() <= 5. || self.related(a, &resumed, Kind::Activity)
                {
                    a.append(resumed, kind);
                } else {
                    result.push(resumed);
                }
                continue;
            }
            if let Some(a) = result.last_mut()
                && self.adjacent(a, &b)
                && (a.len() <= 5. || b.len() <= 5.)
                && !(a.len() > 5.
                    && rest.peek().is_some_and(|c| {
                        self.adjacent(&b, c)
                            && (c.len() <= 5. || self.related(&b, c, Kind::Session))
                    }))
            {
                a.append(b, kind);
            } else {
                result.push(b);
            }
        }
        for block in &mut result {
            self.representative(block);
            self.split_burst(block);
        }
        result
    }

    // A dense burst with no sustained task can contain multiple activities.
    // Prefer a change of context near the middle, keeping both sides useful.
    fn split_burst(&self, b: &mut Block) {
        if b.members.len() < 4 || b.len() < 6. {
            return;
        }
        let cards = &self.day.cards;
        let slices: Vec<_> = b
            .members
            .iter()
            .map(|&i| Block::new(Item::Card(i), &cards[i].start, &cards[i].end))
            .collect();
        if slices.iter().any(|c| c.len() > 5.) {
            return;
        }
        let cut = (2..=slices.len() - 2)
            .filter(|&i| {
                slices[i - 1].end - b.start >= 3.
                    && b.end - slices[i].start >= 3.
                    && !self.related(&slices[i - 1], &slices[i], Kind::Task)
            })
            .min_by(|&i, &j| {
                let distance = |n: usize| (slices[n].start - (b.start + b.end) / 2.).abs();
                distance(i).total_cmp(&distance(j))
            });
        if let Some(i) = cut {
            let mut left = slices;
            let right = left.split_off(i);
            for part in [left, right] {
                let mut child = part
                    .into_iter()
                    .reduce(|mut a, c| {
                        a.append(c, Kind::Activity);
                        a
                    })
                    .unwrap();
                self.representative(&mut child);
                b.children.push(child);
            }
            b.kind = Kind::Task;
        }
    }
}

impl Block {
    pub(super) fn len(&self) -> f32 {
        self.end - self.start
    }

    fn append(&mut self, next: Block, kind: Kind) {
        if kind != Kind::Activity && self.kind != kind {
            let parent = Block {
                item: self.item,
                members: self.members.clone(),
                start: self.start,
                end: self.end,
                top: 0.,
                bottom: 0.,
                kind,
                children: vec![],
                weight: self.weight,
            };
            let child = std::mem::replace(self, parent);
            self.children.push(child);
        }
        if next.weight > self.weight {
            self.item = next.item;
            self.weight = next.weight;
        }
        self.end = next.end;
        self.members.extend_from_slice(&next.members);
        if kind != Kind::Activity {
            self.children.push(next);
        }
    }

    fn reveal(self, scale: f32, visible: &mut Vec<Block>) {
        let room = if self.kind == Kind::Session { 28. } else { 36. };
        if !self.children.is_empty() && self.children.iter().all(|c| c.len() * scale >= room) {
            for child in self.children {
                child.reveal(scale, visible);
            }
        } else {
            visible.push(self);
        }
    }
}

pub(super) fn visible(
    day: &Day,
    timeline: &api::Timeline,
    blocks: Vec<Block>,
    scale: f32,
) -> Vec<Block> {
    let ctx = Context {
        day,
        keywords: day.cards.iter().map(topics).collect(),
        events: timeline
            .events
            .iter()
            .map(|e| offset_minutes(&e.at))
            .collect(),
    };
    let activities = ctx.group(blocks, Kind::Activity);
    let tasks = ctx.group(activities, Kind::Task);
    let mut visible = vec![];
    for session in ctx.group(tasks, Kind::Session) {
        session.reveal(scale, &mut visible);
    }
    visible
}

pub(super) fn describe(day: &Day, block: &Block, main: &Card) -> (String, String, String) {
    let mut actions = Vec::new();
    let mut switches = Vec::new();
    for &i in &block.members {
        let c = &day.cards[i];
        let title = c.display_title();
        if c.display_category() != main.display_category() {
            let app = c.apps.primary.as_deref().unwrap_or(title);
            if !switches.contains(&app) {
                switches.push(app);
            }
        } else if !topics(c).is_empty() && !actions.contains(&title) {
            actions.push(title);
        }
    }
    let mut title = main.display_title().to_owned();
    if block.members.len() > 1 && main.user_title.is_none() {
        if let Some(p) = project(main)
            && block.kind != Kind::Activity
        {
            title = p.to_owned();
        } else if actions.len() > 1 {
            if let Some(other) = actions.iter().find(|&&v| v != title) {
                title = format!("{title} · {other}");
            }
        }
    }
    let summary = if block.kind == Kind::Session && !block.children.is_empty() {
        let mut milestones = Vec::new();
        for child in &block.children {
            if let Item::Card(i) = child.item {
                let action = day.cards[i].display_title();
                if !milestones.contains(&action) {
                    milestones.push(action);
                }
            }
        }
        milestones.join(" → ")
    } else if actions.len() > 1 {
        actions.join(" → ")
    } else if !main.summary.trim().is_empty() {
        main.summary.clone()
    } else {
        main.detailed_summary.clone()
    };
    (title, summary, switches.join(", "))
}
