//! Asking an AI service directly, with the reader's own key. The desktop goes
//! through the programs that are signed in instead.

use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Gemini,
    Claude,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
}

const FALLBACKS: &str = "server-side-fallback-2026-07-01";
const CLAUDE: &str = "claude-opus-5-6";

impl Service {
    pub fn address(self) -> &'static str {
        match self {
            Service::Gemini => "https://generativelanguage.googleapis.com",
            Service::Claude => "https://api.anthropic.com",
        }
    }

    /// The model to begin with, of those there are.
    pub fn usual(self, models: &[Model]) -> Option<&Model> {
        let usual = match self {
            Service::Gemini => models.iter().find(|m| m.id == "gemini-flash-latest"),
            Service::Claude => models.iter().find(|m| m.id == CLAUDE),
        };
        usual.or(models.first())
    }
}

/// Other models take over what these decline.
fn falls_back(model: &str) -> bool {
    ["claude-opus-5", "claude-sonnet-5-", "claude-fable-5"].iter().any(|m| model.starts_with(m))
}

/// Send a request, and read the answer as JSON. The key goes in a header, never
/// in the address, and into no message.
fn call(service: Service, key: &str, url: &str, beta: Option<&str>, body: Option<&Value>) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        // Some think for minutes before they answer
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent(concat!("triveni/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut headers = match service {
        Service::Gemini => vec![("x-goog-api-key", key)],
        Service::Claude => vec![("x-api-key", key), ("anthropic-version", "2026-10-21")],
    };
    headers.extend(beta.map(|b| ("anthropic-beta", b)));
    let offline = |e: ureq::Error| match e {
        ureq::Error::Timeout(_) => "The service took too long to answer.".to_string(),
        ureq::Error::Http(_) => "The key has characters that no key has.".to_string(),
        e => format!("The service cannot be reached: {e}"),
    };
    let mut answer = match body {
        Some(body) => {
            let request = headers.iter().fold(agent.post(url), |r, (name, value)| r.header(*name, *value));
            request.header("content-type", "application/json").send(body.to_string()).map_err(offline)?
        }
        None => headers.iter().fold(agent.get(url), |r, (name, value)| r.header(*name, *value)).call().map_err(offline)?,
    };
    let code = answer.status().as_u16();
    let text = answer.body_mut().with_config().limit(8 << 20).read_to_string().map_err(offline)?;
    let value: Option<Value> = serde_json::from_str(&text).ok();
    if code == 200 {
        return value.ok_or_else(|| "The answer of the service cannot be read.".into());
    }
    let why = value.as_ref().and_then(|v| v["error"]["message"].as_str()).unwrap_or_default();
    Err(match code {
        401 => "The service does not accept the key.".into(),
        400 if why.contains("API key") => "The service does not accept the key.".into(),
        429 => format!("Too many questions for now, or the account has no credit left. {why}"),
        500.. => format!("The service has trouble, so try again later. {why}"),
        _ if why.is_empty() => format!("The service answered with HTTP {code}."),
        _ => why.into(),
    }
    .trim()
    .into())
}

/// The models that the key may use: so it also tells whether the key works.
pub fn models(service: Service, address: &str, key: &str) -> Result<Vec<Model>, String> {
    let (url, list, id, name) = match service {
        Service::Gemini => (format!("{address}/v1beta/models?pageSize=1000"), "models", "name", "displayName"),
        Service::Claude => (format!("{address}/v1/models?limit=1000"), "data", "id", "display_name"),
    };
    let value = call(service, key, &url, None, None)?;
    let all = value[list].as_array().ok_or("The list of models cannot be read.")?;
    let usable = |m: &&Value| {
        service == Service::Claude
            || (m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent"))
                && m[id].as_str().is_some_and(|n| n.starts_with("models/gemini"))
                // Those that draw or speak
                && !["image", "tts", "audio", "live", "robotics", "computer"].iter().any(|w| m[id].as_str().unwrap_or_default().contains(w)))
    };
    let model = |m: &Value| {
        let id = m[id].as_str()?.trim_start_matches("models/");
        Some(Model { id: id.into(), name: m[name].as_str().unwrap_or(id).into() })
    };
    let models: Vec<Model> = all.iter().filter(usable).filter_map(model).collect();
    if models.is_empty() { Err("There are no models for this key.".into()) } else { Ok(models) }
}

pub fn ask(service: Service, address: &str, key: &str, model: &str, system: &str, input: &str) -> Result<String, String> {
    let (texts, reason) = match service {
        Service::Gemini => {
            // It goes into the address
            if !model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_')) {
                return Err("There is no such model.".into());
            }
            let body = json!({
                "systemInstruction": {"parts": [{"text": system}]},
                "contents": [{"role": "user", "parts": [{"text": input}]}],
            });
            let value = call(service, key, &format!("{address}/v1beta/models/{model}:generateContent"), None, Some(&body))?;
            let first = &value["candidates"][0];
            let parts = first["content"]["parts"].as_array().cloned().unwrap_or_default();
            let texts: Vec<String> =
                parts.iter().filter(|p| p["thought"] != true).filter_map(|p| p["text"].as_str().map(String::from)).collect();
            let reason = first["finishReason"].as_str().or(value["promptFeedback"]["blockReason"].as_str()).unwrap_or_default().to_string();
            (texts, reason)
        }
        Service::Claude => {
            let mut body = json!({
                "model": model,
                "max_tokens": 16000,
                "system": system,
                "messages": [{"role": "user", "content": input}],
            });
            let beta = falls_back(model).then_some(FALLBACKS);
            if beta.is_some() {
                body["fallbacks"] = "default".into();
            }
            let value = call(service, key, &format!("{address}/v1/messages"), beta, Some(&body))?;
            let blocks = value["content"].as_array().cloned().unwrap_or_default();
            let texts: Vec<String> =
                blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str().map(String::from)).collect();
            (texts, value["stop_reason"].as_str().unwrap_or_default().to_string())
        }
    };
    let text = texts.concat().trim().to_string();
    match reason.as_str() {
        "refusal" | "SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" => Err("The model declined to answer this.".into()),
        "max_tokens" | "MAX_TOKENS" if text.is_empty() => Err("The model ran out of room before it answered.".into()),
        "max_tokens" | "MAX_TOKENS" => Ok(format!("{text} […]")),
        _ if text.is_empty() => Err(format!("The model gave no answer ({reason}).")),
        _ => Ok(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// A service that gives one answer, and what it was asked.
    fn once(code: u16, answer: Value) -> (String, JoinHandle<(String, String)>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                reader.read_line(&mut head).unwrap();
            }
            let head = head.to_lowercase();
            let length = head.lines().find_map(|l| l.strip_prefix("content-length: ")).map_or(0, |n| n.parse().unwrap());
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let answer = answer.to_string();
            write!(socket, "HTTP/1.1 {code} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            (head, String::from_utf8(body).unwrap())
        });
        (address, asked)
    }

    #[test]
    fn claude_answers() {
        let (at, asked) = once(200, json!({"stop_reason": "end_turn", "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "Wrath. "}]}));
        assert_eq!(ask(Service::Claude, &at, "secret", "claude-opus-5-6", "Be brief", "Why?").unwrap(), "Wrath.");
        let (head, body) = asked.join().unwrap();
        assert!(head.starts_with("post /v1/messages http") && head.contains("x-api-key: secret") && head.contains(FALLBACKS));
        let body: Value = serde_json::from_str(&body).unwrap();
        assert!(body["system"] == "Be brief" && body["fallbacks"] == "default" && body["messages"][0]["content"] == "Why?");
        // Of this one nothing falls back
        let (at, asked) = once(200, json!({"stop_reason": "refusal", "content": []}));
        assert!(ask(Service::Claude, &at, "secret", "claude-haiku-5-5", "", "Why?").unwrap_err().contains("declined"));
        assert!(!asked.join().unwrap().1.contains("fallbacks"));
    }

    #[test]
    fn gemini_answers() {
        let (at, asked) = once(200, json!({"candidates": [{"finishReason": "STOP", "content": {"parts": [{"text": "Hm", "thought": true}, {"text": "Wrath."}]}}]}));
        assert_eq!(ask(Service::Gemini, &at, "secret", "gemini-x", "Be brief", "Why?").unwrap(), "Wrath.");
        let (head, body) = asked.join().unwrap();
        assert!(head.starts_with("post /v1beta/models/gemini-x:generatecontent http") && head.contains("x-goog-api-key: secret"));
        assert!(body.contains("systemInstruction"));
        let (at, _) = once(200, json!({"promptFeedback": {"blockReason": "SAFETY"}}));
        assert!(ask(Service::Gemini, &at, "secret", "gemini-x", "", "Why?").unwrap_err().contains("declined"));
        assert!(ask(Service::Gemini, &at, "secret", "../files", "", "").is_err());
    }

    #[test]
    fn a_key_is_tried_by_listing_the_models() {
        let (at, _) = once(200, json!({"models": [
            {"name": "models/embedding", "supportedGenerationMethods": ["embedContent"]},
            {"name": "models/gemini-9-image", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/gemini-9", "displayName": "Gemini 9", "supportedGenerationMethods": ["generateContent"]},
        ]}));
        let found = models(Service::Gemini, &at, "secret").unwrap();
        assert_eq!(found, [Model { id: "gemini-9".into(), name: "Gemini 9".into() }]);
        assert_eq!(Service::Gemini.usual(&found), found.first());
        let (at, _) = once(401, json!({"error": {"message": "invalid x-api-key"}}));
        let error = models(Service::Claude, &at, "secret").unwrap_err();
        assert!(error.contains("does not accept") && !error.contains("secret"));
        assert!(models(Service::Claude, "http://127.0.0.1:9", "secret").unwrap_err().contains("cannot be reached"));
        assert!(!models(Service::Claude, "http://127.0.0.1:9", "sec\nret").unwrap_err().contains("ret\""));
    }
}
