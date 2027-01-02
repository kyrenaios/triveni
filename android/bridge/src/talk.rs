//! Questions about a passage to an AI, with the reader's own key.

use crate::{Choice, Exchange, Passage, Problem, Span, said, service, spans};
use triveni::ai;
use triveni::markup::{self, Look};
use triveni::notes;

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Service {
    Gemini,
    Claude,
}

impl From<Service> for service::Service {
    fn from(s: Service) -> Self {
        match s {
            Service::Gemini => service::Service::Gemini,
            Service::Claude => service::Service::Claude,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
}

/// The models that a key may use, the usual one first. `address` is for tests.
#[uniffi::export]
pub fn models(of: Service, key: &str, address: Option<String>) -> Result<Vec<Model>, Problem> {
    let of: service::Service = of.into();
    let mut all = service::models(of, address.as_deref().unwrap_or(of.address()), key).map_err(said)?;
    if let Some(at) = of.usual(&all).and_then(|usual| all.iter().position(|m| m == usual)) {
        all[..=at].rotate_right(1);
    }
    Ok(all.into_iter().map(|m| Model { id: m.id, name: m.name }).collect())
}

/// Ask, and wait for the whole answer.
#[uniffi::export]
pub fn ask(of: Service, key: &str, model: &str, system: &str, input: &str, address: Option<String>) -> Result<String, Problem> {
    let of: service::Service = of.into();
    service::ask(of, address.as_deref().unwrap_or(of.address()), key, model, system, input).map_err(said)
}

/// What goes to the AI.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Prompt {
    pub system: String,
    pub input: String,
}

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockKind {
    Heading,
    Item,
    Quote,
    Text,
}

#[derive(uniffi::Record, Debug, Clone)]
pub struct Block {
    pub kind: BlockKind,
    pub spans: Vec<Span>,
}

/// A note that the AI proposes.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Proposal {
    pub place: String,
    pub body: String,
    /// What it is about, if that is in the passage.
    pub on: Option<Choice>,
}

#[derive(uniffi::Record, Debug, Clone)]
pub struct Answer {
    pub blocks: Vec<Block>,
    /// How many places of the passage it cites.
    pub cited: u32,
    /// Those that are not there.
    pub unknown: Vec<String>,
    pub proposals: Vec<Proposal>,
    /// There were notes in it that could not be read.
    pub garbled: bool,
}

/// The names of the ways to answer.
#[uniffi::export]
pub fn modes() -> Vec<String> {
    ai::MODES.iter().map(|(name, _)| name.to_string()).collect()
}

#[uniffi::export]
impl Passage {
    /// A question about the passage, with the versions of these names.
    pub fn prompt(&self, shown: Vec<String>, mode: u32, earlier: Vec<Exchange>, question: &str) -> Prompt {
        let shown: Vec<usize> = shown.iter().filter_map(|name| self.page.versions.iter().position(|v| v.name == *name)).collect();
        let earlier: Vec<(String, String)> = earlier.into_iter().map(|e| (e.question, e.answer)).collect();
        let (system, input) = ai::prompt(&self.page, &shown, mode as usize, &earlier, question);
        Prompt { system, input }
    }

    /// An answer as it came, for the screen.
    pub fn answer(&self, markdown: &str) -> Answer {
        let (text, proposals) = notes::proposals(markdown);
        // The app has the colour
        let answer = markup::answer(&text, &Look { colour: "#000000" }, |place| self.page.find(place).is_some());
        let block = |b: markup::Block| {
            let (kind, text) = match b {
                markup::Block::Heading(t) => (BlockKind::Heading, t),
                markup::Block::Item(t) => (BlockKind::Item, t),
                markup::Block::Quote(t) => (BlockKind::Quote, t),
                markup::Block::Text(t) => (BlockKind::Text, t),
            };
            Block { kind, spans: spans(&text) }
        };
        let garbled = proposals.is_err();
        let proposals = proposals.unwrap_or_default().into_iter().map(|p| {
            let on = p.spot(&self.page).and_then(|spot| self.choice(&spot, 0));
            Proposal { place: p.place, body: p.body, on }
        });
        Answer {
            proposals: proposals.collect(),
            blocks: answer.blocks.into_iter().map(block).collect(),
            cited: answer.cited as u32,
            unknown: answer.unknown,
            garbled,
        }
    }
}
