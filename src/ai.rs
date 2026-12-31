//! Answers about a passage, by aidict's route: the models of the `agy` CLI,
//! and the latest of Claude through `claude`, with the accounts signed in to them.

use crate::store::Page;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
}

impl Model {
    fn new(id: &str, name: &str) -> Model {
        Model { id: id.into(), name: name.into() }
    }

    /// One that runs other agents: not for a question on a passage.
    pub fn orchestrator(&self) -> bool {
        self.id.contains("orchestrator") || self.name.to_lowercase().contains("orchestrator")
    }
}

/// The names the claude CLI has for the latest models of each kind. All the
/// others run through agy.
const CLAUDE: &[(&str, &str)] =
    &[("opus", "Claude Opus (claude)"), ("sonnet", "Claude Sonnet (claude)"), ("haiku", "Claude Haiku (claude)")];

fn cache() -> std::path::PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"))
        .join("triveni/models")
}

/// The models in what `agy models` prints: "id<TAB>name" lines.
fn parse_models(text: &str) -> Vec<Model> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(id, name)| Model::new(id.trim(), name.trim()))
        .filter(|m| !m.id.is_empty() && !m.id.contains(' '))
        .collect()
}

fn with_claude(mut models: Vec<Model>) -> Vec<Model> {
    models.extend(CLAUDE.iter().map(|(id, name)| Model::new(id, name)));
    models
}

/// The models as agy last gave them.
pub fn known_models() -> Vec<Model> {
    let models = parse_models(&std::fs::read_to_string(cache()).unwrap_or_default());
    if models.is_empty() {
        return with_claude(vec![Model::new("gemini-4-hydrogen-low", "Gemini Hydrogen (Low)")]);
    }
    with_claude(models)
}

/// Ask agy for its models of now, and keep them for the next time.
pub fn fetch_models() -> Result<Vec<Model>, String> {
    let mut command = Command::new("agy");
    command.arg("models").current_dir(std::env::temp_dir());
    let (_, out, err) = run(command, None, &Arc::default())?;
    let models = parse_models(&out);
    if models.is_empty() {
        return Err(format!("agy models: {}", err.trim()));
    }
    let path = cache();
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(&path, &out);
    Ok(with_claude(models))
}

/// How much of a limit is used, from 0 to 1, and when it starts anew.
#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    pub used: f64,
    pub resets: String,
}

/// What is used of the 5-hour and the weekly limit that a model counts for.
/// Neither program asks a model for this.
pub fn usage(model: &str) -> Result<[Option<Usage>; 2], String> {
    let claude = CLAUDE.iter().any(|m| m.0 == model);
    let mut command = Command::new(if claude { "claude" } else { "agy" });
    command.current_dir(std::env::temp_dir());
    if claude {
        command.args(["-p", "/usage", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", ""]);
    } else {
        command.args(["usage", "--json"]);
    }
    let (_, out, err) = run(command, None, &Arc::default())?;
    let found = if claude { claude_usage(&out, model) } else { agy_usage(&out, model) };
    if found == [None, None] { Err(format!("no usage for {model}: {}", err.trim())) } else { Ok(found) }
}

fn agy_usage(out: &str, model: &str) -> [Option<Usage>; 2] {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_default();
    let gemini = |name: &str| name.to_lowercase().starts_with("gemini");
    let groups = v["command"]["data"]["groups"].as_array();
    let group = groups.into_iter().flatten().find(|g| gemini(g["name"].as_str().unwrap_or_default()) == gemini(model));
    ["5h", "weekly"].map(|window| {
        let bucket = group?["buckets"].as_array()?.iter().find(|b| b["window"] == window)?;
        let used = 1.0 - bucket["remaining_fraction"].as_f64()?;
        Some(Usage { used: used.clamp(0.0, 1.0), resets: bucket["reset_time"].as_str().unwrap_or_default().into() })
    })
}

fn claude_usage(out: &str, model: &str) -> [Option<Usage>; 2] {
    let read = |line: &str| {
        let (_, rest) = line.split_once(": ")?;
        let used: f64 = rest.split_once('%')?.0.trim().parse().ok()?;
        let resets = rest.split_once("resets ").map_or("", |r| r.1).trim().to_string();
        Some(Usage { used: (used / 100.0).clamp(0.0, 1.0), resets })
    };
    let most = |wanted: &dyn Fn(&str) -> bool| {
        out.lines().filter(|l| wanted(&l.to_lowercase())).filter_map(read).max_by(|a, b| a.used.total_cmp(&b.used))
    };
    // A model may have a weekly limit of its own beside that of all
    [
        most(&|l| l.starts_with("current session")),
        most(&|l| l.starts_with("current week") && (l.contains("all models") || l.contains(model) || !l.contains('('))),
    ]
}

pub const MODES: &[(&str, &str)] = &[
    ("Q&A", "Answer concisely, in a short paragraph or two."),
    ("Study", "Explain for a student: accessible, with the background needed, quoting key words of the original with a translation."),
    ("Research", "Answer as a philologist: grammar, word choice, textual and interpretive questions, quoting the original, and comparing the versions."),
    ("Conversation", "Answer in the voice of the passage's speaker, staying within what the passage says."),
];

/// The instructions and the input for a question about `page`, with the
/// versions `shown`. `earlier` are the questions and answers before it.
pub fn prompt(page: &Page, shown: &[usize], mode: usize, earlier: &[(String, String)], question: &str) -> (String, String) {
    let versions: Vec<(usize, String)> = shown
        .iter()
        .filter_map(|&v| Some((v, page.versions.get(v)?)))
        .map(|(v, about)| (v, if about.kind.is_ai() { format!("{} (made by AI, may be wrong)", about.name) } else { format!("{} {}", about.name, about.by) }))
        .collect();
    let system = format!(
        "You help a reader of Sanskrit literature with the passage below, from {}{}. \
         Each row has its number in square brackets, the Sanskrit, and versions of it that are aligned with it{}. \
         The versions may rest on another recension than this Sanskrit: say so where they differ, and do not blend them. \
         A version with nothing at a row is only not aligned there: never conclude that it lacks the passage. \
         Rest every claim about the text on the passage, and cite the row in square brackets right after it, \
         exactly as the passage numbers it, e.g. [{}]; name the version if it is not the Sanskrit. Never cite a number that is not there. \
         If the passage does not answer the question, say so before drawing on general knowledge. \
         Put every word or phrase that you quote from the Sanskrit, Tibetan or Chinese between backticks, e.g. `śūnyatā`, \
         and nothing else: no translations, terms or citations. \
         Answer in the language of the question, in light Markdown, without tables. \
         Only if the reader asks for notes or annotations on the text, end with them in a block that opens with {} on a line of its own \
         and closes with ```, holding a JSON array of objects: {{\"place\": the number of the row, \"quote\": the words it is about, copied \
         exactly from that one row, of the Sanskrit or of one version, or \"\" for the whole row, \"note\": the note itself, short}}. \
         Then do not repeat the notes in the answer: say in a sentence what they cover. {}",
        if page.work.author.is_empty() { String::new() } else { format!("{}, ", page.work.author) },
        page.work.title,
        if versions.is_empty() { String::new() } else { format!(": {}", versions.iter().map(|v| v.1.as_str()).collect::<Vec<_>>().join("; ")) },
        page.rows.first().map_or("1", |r| &r.reference),
        crate::notes::FENCE,
        MODES[mode.min(MODES.len() - 1)].1,
    );
    let mut input = String::from("<passage>\n");
    for (i, row) in page.rows.iter().enumerate() {
        input.push_str(&format!("[{}] {}\n", row.reference, row.text.replace('\n', " ")));
        for reading in page.readings(i) {
            input.push_str(&format!("  ({reading})\n"));
        }
        for (v, _) in &versions {
            if let Some(text) = page.cells[*v][i].text() {
                input.push_str(&format!("  {} = {text}\n", page.versions[*v].name));
            }
        }
    }
    input.push_str("</passage>\n\n");
    for (q, a) in earlier {
        input.push_str(&format!("Reader: {q}\n\nYou: {a}\n\n"));
    }
    input.push_str(&format!("Reader: {question}"));
    (system, input)
}

pub fn ask(model: &str, system: &str, input: &str, stop: &Arc<AtomicBool>) -> Result<String, String> {
    if !CLAUDE.iter().any(|c| c.0 == model) {
        agy(model, system, input, stop)
    } else {
        let mut command = Command::new("claude");
        command.args([
            "-p", "--model", model, "--tools", "", "--allowedTools", "", "--no-session-persistence",
            "--strict-mcp-config", "--setting-sources", "", "--system-prompt", system,
        ]);
        command.current_dir(std::env::temp_dir());
        let (ok, out, err) = run(command, Some(input.into()), stop)?;
        if ok { Ok(out.trim().into()) } else { Err(format!("{}\n{}", err.trim(), out.trim()).trim().into()) }
    }
}

fn agy(model: &str, system: &str, input: &str, stop: &Arc<AtomicBool>) -> Result<String, String> {
    // agy is an agent: plan mode, from an empty folder, keeps it to answering
    let work = std::env::temp_dir().join(format!("triveni.{}", std::process::id()));
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let prompt = format!("{system}\n\nDo not use any tools: answer directly from the text below.\n\n{input}");
    let mut command = Command::new("agy");
    command
        .args(["--model", model, "--output-format", "json", "--mode", "plan", "--print-timeout", "3m", "-p", &prompt])
        .current_dir(&work);
    let result = run(command, None, stop);
    let _ = std::fs::remove_dir(&work);
    let (_, out, err) = result?;
    let reply: serde_json::Value = serde_json::from_str(out.trim())
        .map_err(|_| if err.trim().is_empty() { out.trim().to_string() } else { err.trim().to_string() })?;
    if let Some(id) = reply["conversation_id"].as_str() {
        let _ = Command::new("agy")
            .args(["conversations", "clean", "-y", id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    match (reply["status"].as_str(), reply["response"].as_str()) {
        (Some("SUCCESS"), Some(text)) => Ok(text.trim().into()),
        _ => Err(format!("{}\n{}", err.trim(), out.trim()).trim().into()),
    }
}

/// Run `command` until it ends or `stop` is set: then its whole process
/// group is stopped.
fn run(mut command: Command, stdin: Option<String>, stop: &Arc<AtomicBool>) -> Result<(bool, String, String), String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .process_group(0)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    fn read(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
    let (out, err) = (read(child.stdout.take()), read(child.stderr.take()));
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if stop.load(Ordering::Relaxed) {
            let _ = Command::new("kill").args(["-TERM", "--", &format!("-{}", child.id())]).status();
            let _ = child.wait();
            return Err("Stopped.".into());
        }
        thread::sleep(Duration::from_millis(50));
    };
    Ok((status.success(), out.join().unwrap_or_default(), err.join().unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_has_the_rows_and_the_versions_shown() {
        let page = crate::store::tests::small().page("vajra", 0).unwrap().unwrap();
        let (system, input) = prompt(&page, &[0, 1], 0, &[("a".into(), "b".into())], "Who?");
        assert!(system.contains("Vajracchedikā") && system.contains("[1]") && system.contains("English, DharmaNexus (made by AI"));
        assert!(input.contains("[1] evaṃ mayā /\n  English, DharmaNexus = Thus by me\n  Tibetan, D16 = 'di skad\n[2] atha\n</passage>"));
        assert!(input.ends_with("Reader: a\n\nYou: b\n\nReader: Who?"));
        assert!(!prompt(&page, &[], 0, &[], "Who?").1.contains("English"));
    }

    #[test]
    fn reads_the_models_of_agy() {
        let models = parse_models(
            "Fetching available models...\ngemini-4-neon-high\tGemini Neon (High)\n\
             gemini-pro-orchestrator\tOrchestrator (Carbon)\nclaude-opus-5-5-low\tClaude Opus 5.5 (Low)\n",
        );
        assert_eq!(models.len(), 3);
        assert_eq!(models[0], Model::new("gemini-4-neon-high", "Gemini Neon (High)"));
        assert_eq!(models.iter().filter(|m| m.orchestrator()).count(), 1);
        assert!(parse_models("Error: Please sign in").is_empty());
    }

    #[test]
    fn a_running_command_can_be_stopped() {
        let stop = Arc::new(AtomicBool::new(true));
        let mut command = Command::new("sleep");
        command.arg("30");
        let start = std::time::Instant::now();
        assert_eq!(run(command, None, &stop), Err("Stopped.".into()));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_missing_program_says_so() {
        let e = run(Command::new("triveni-none"), None, &Arc::default()).unwrap_err();
        assert!(e.contains("cannot run triveni-none"));
    }

    #[test]
    fn usage_is_of_the_group_of_the_model() {
        let out = r#"{"command":{"data":{"groups":[
            {"name":"Gemini Models","buckets":[{"window":"weekly","remaining_fraction":0.9,"reset_time":"W"},{"window":"5h","remaining_fraction":0.25,"reset_time":"H"}]},
            {"name":"Claude and GPT models","buckets":[{"window":"weekly","remaining_fraction":1.0}]}]}}}"#;
        assert_eq!(agy_usage(out, "gemini-4-neon-low")[0], Some(Usage { used: 0.75, resets: "H".into() }));
        assert_eq!(agy_usage(out, "claude-opus-5-5-low"), [None, Some(Usage { used: 0.0, resets: String::new() })]);
        assert_eq!(agy_usage("no", "gemini"), [None, None]);
        let out = "Current session: 75% used · 3h of 5h · resets Dec 31, 3:10pm (X)\nCurrent week (all models): 40% used · resets Jan 1\nCurrent week (Opus): 60% used · resets Jan 1\n  84%  Start: 99% fresh";
        assert_eq!(claude_usage(out, "opus"), [Some(Usage { used: 0.75, resets: "Dec 31, 3:10pm (X)".into() }), Some(Usage { used: 0.6, resets: "Jan 1".into() })]);
        assert_eq!(claude_usage(out, "haiku")[1].as_ref().unwrap().used, 0.4);
    }
}
