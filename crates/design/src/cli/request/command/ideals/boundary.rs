use std::collections::BTreeMap;
use std::fmt;

use design_messages::{Numbered, Said};
use transcript_ports::{Body, Instant, Uuid};

use super::super::crew::Reply;
use super::super::hook::answers::Replied;

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Attached {
    uuid: Uuid,
    ideal: String,
    through: usize,
}

#[derive(serde::Deserialize, Debug)]
struct Mark {
    n: usize,
    ideal: String,
}

#[derive(Debug)]
pub struct Window<'history> {
    history: &'history [Said],
    first: usize,
    last: usize,
    ideals: Vec<Founded<'history>>,
}

#[derive(Debug)]
struct Founded<'history> {
    name: String,
    said: &'history Said,
}

#[derive(Debug)]
pub struct Ideals<'history> {
    held: BTreeMap<String, Vec<&'history Said>>,
}

impl Attached {
    pub fn uuid(&self) -> &Uuid {
        &self.uuid
    }

    pub fn ideal(&self) -> &str {
        &self.ideal
    }

    fn settled(&self, history: &[Said], now: &Instant) -> Option<&Attached> {
        let last = history.get(self.through.saturating_sub(1))?;
        (AsRef::<Instant>::as_ref(last) < now).then_some(self)
    }
}

impl<'history> Window<'history> {
    pub const SIZE: usize = 100;
    const FOUNDING: usize = 400;

    pub fn new(history: &'history [Said], index: usize, attached: &[Attached]) -> Window<'history> {
        let first = index.saturating_mul(Window::SIZE).saturating_add(1);
        let last = first.saturating_add(Window::SIZE - 1).min(history.len());
        let founded: BTreeMap<&str, &Uuid> =
            attached.iter().rev().map(|attach| (attach.ideal.as_str(), &attach.uuid)).collect();
        let ideals = founded
            .into_iter()
            .filter_map(|(name, uuid)| {
                history
                    .iter()
                    .find(|said| AsRef::<Uuid>::as_ref(*said) == uuid)
                    .map(|said| Founded { name: name.to_owned(), said })
            })
            .collect();
        Window { history, first, last, ideals }
    }

    pub fn attached(&self, attached: Vec<Attached>, reply: Option<&Reply>) -> Vec<Attached> {
        let marks: Vec<Mark> = reply.map_or_default(|said| Replied::from(said).listed());
        let through = self.last;
        let fresh = marks.into_iter().filter(|mark| (self.first..=self.last).contains(&mark.n)).filter_map(|mark| {
            let said = self.history.get(mark.n.checked_sub(1)?)?;
            mark.ideal.chars().any(|letter| !letter.is_whitespace()).then_some(())?;
            Some(Attached { uuid: AsRef::<Uuid>::as_ref(said).clone(), ideal: mark.ideal, through })
        });
        attached.into_iter().chain(fresh).collect()
    }
}

impl<'history> Ideals<'history> {
    pub fn at(history: &'history [Said], attached: &[Attached], now: &Instant) -> Ideals<'history> {
        let held = attached.iter().filter_map(|attach| attach.settled(history, now)).fold(
            BTreeMap::<String, Vec<&Said>>::new(),
            |mut held, attach| {
                let said = history.iter().find(|said| AsRef::<Uuid>::as_ref(*said) == &attach.uuid);
                held.entry(attach.ideal.clone()).or_default().extend(said);
                held
            },
        );
        Ideals { held }
    }

    pub fn uuids(&self) -> impl Iterator<Item = &Uuid> + '_ {
        self.held.values().flatten().map(|said| AsRef::<Uuid>::as_ref(*said))
    }
}

impl fmt::Display for Window<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "You are consolidating the standing rulings of the owner of a software studio, who directs AI agents. An ideal is a broadly applicable, relatively immutable principle, value or standing rule that binds all later work of its kind, such as how to treat checks, prose, tests, review, approval, agents, the owner's time or the owner's words. A one-off instruction about a single pull request, file, bug, booking or question is not an ideal.\n\n",
        )?;
        match self.ideals.first() {
            Some(_first) => {
                formatter.write_str("The ideals found so far, each with the message that founded it:\n")?;
                self.ideals.iter().try_for_each(|founded| write!(formatter, "{founded}"))
            }
            None => formatter.write_str("No ideals have been found yet.\n"),
        }?;
        formatter.write_str("\nBelow are the owner's next messages, in time order, each headed by its number in brackets. A message headed (replying to the lead's \"...\") answers that question.\n\n")?;
        self.history
            .iter()
            .zip(1..)
            .skip(self.first.saturating_sub(1))
            .take(self.last.saturating_sub(self.first).saturating_add(1))
            .try_for_each(|(said, number)| write!(formatter, "{}\n\n", Numbered::new(number, said)))?;
        write!(
            formatter,
            "For each message numbered {} to {} that states, restates, sharpens or applies as a general rule one of the ideals above, attach it to that ideal, using the ideal's name exactly as written. For each message that states a new ideal, give the ideal a short name of a few words, distinct from every name above, and attach the message to it; later messages may attach to it too. A message may attach to more than one ideal. Leave out every message that states no ideal. Reply with JSON only, no prose and no code fence: a list of {{\"n\": the message number, \"ideal\": the ideal's name}}. Reply [] if none.",
            self.first, self.last
        )
    }
}

impl fmt::Display for Founded<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body: &str = AsRef::<Body>::as_ref(self.said).as_ref();
        let founding: String = body.chars().take(Window::FOUNDING).collect();
        writeln!(formatter, "- {}: \"{founding}\"", self.name)
    }
}

impl fmt::Display for Ideals<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("The owner's standing ideals, each with the owner's own words stating it:\n")?;
        self.held.iter().try_for_each(|(name, saids)| {
            writeln!(formatter, "## {name}")?;
            saids.iter().try_for_each(|said| {
                let body: &Body = AsRef::<Body>::as_ref(*said);
                writeln!(formatter, "- [{}] {body}", AsRef::<Uuid>::as_ref(*said))
            })
        })
    }
}
