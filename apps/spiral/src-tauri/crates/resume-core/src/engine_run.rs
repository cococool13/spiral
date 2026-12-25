use crate::build::Progress;
use crate::model::ResumeDoc;
use crate::model_host::ModelHost;
use crate::provider::Provider;
use crate::settings::EngineSettings;
use std::path::{Path, PathBuf};

pub const OFFLINE_ENGINE: &str = "Built offline, no network used";
pub const LOCAL_ENGINE: &str = "Rewritten on this computer. Nothing left it.";
pub const RESTYLE_ENGINE: &str = "Your wording, restyled";

pub struct Rewritten {
    pub doc: ResumeDoc,
    pub engine: String,
    pub notes: Vec<String>,
    pub used_model: bool,
    pub parsed: bool,
}

pub trait ProviderKey {
    fn key(&mut self, provider: &str) -> Result<Option<String>, String>;
}

fn stage(name: &str, percent: u8, engine: &str) -> Progress {
    Progress {
        stage: name.to_string(),
        percent,
        engine: engine.to_string(),
    }
}

fn unchanged(doc: ResumeDoc, engine: &str) -> Rewritten {
    Rewritten {
        doc,
        engine: engine.to_string(),
        notes: Vec::new(),
        used_model: false,
        parsed: false,
    }
}

pub struct WordingJob<'a> {
    pub root: &'a Path,
    pub stored: &'a EngineSettings,
    pub provider: &'a Provider,
    pub doc: ResumeDoc,
    pub aim: &'a str,
    pub tighten: bool,
    pub key: Option<String>,
    pub host: &'a mut ModelHost,
    pub on_progress: &'a mut dyn FnMut(Progress),
}

struct StopHost<'a> {
    host: &'a mut ModelHost,
    pid: PathBuf,
}

impl Drop for StopHost<'_> {
    fn drop(&mut self) {
        self.host.stop();
        let _ = std::fs::remove_file(&self.pid);
    }
}

pub async fn rewrite_wording(job: WordingJob<'_>) -> Result<Rewritten, String> {
    let WordingJob {
        root,
        stored,
        provider,
        doc,
        aim,
        tighten,
        key,
        host,
        on_progress,
    } = job;
    if !tighten || stored.rules_only {
        return Ok(unchanged(doc, RESTYLE_ENGINE));
    }

    if stored.provider == "local" {
        let Some(entry) = crate::local::chosen(root, &stored.offline_model) else {
            return Ok(unchanged(doc, OFFLINE_ENGINE));
        };
        let binary = crate::model_host::beside_this_binary("llama-server")?;
        let model = crate::local::model_path(root, &entry);
        on_progress(stage("Starting the offline engine", 5, LOCAL_ENGINE));
        let running = host.run(&binary, &model)?;
        let pid = root.join("llama.pid");
        let _ = std::fs::write(&pid, resume_proto::format_pid(running.pid, &binary));
        let guard = StopHost { host, pid };
        guard.host.wait_ready().await?;
        on_progress(stage("Rewriting wording", 10, LOCAL_ENGINE));
        let local = Provider::Local {
            base_url: running.url,
        };
        let rewritten =
            crate::rewrite::rewrite_doc(&doc, &local, &running.api_key, &stored.model, aim).await;
        let (doc, outcome) = rewritten?;
        drop(guard);
        on_progress(stage("Checking facts", 12, LOCAL_ENGINE));
        return Ok(Rewritten {
            doc,
            engine: LOCAL_ENGINE.to_string(),
            notes: outcome.notes,
            used_model: true,
            parsed: outcome.parsed,
        });
    }

    let (key, named) = match key {
        Some(key) => (
            key,
            format!("Rewritten with your key at {}", provider.host()),
        ),
        None if provider.on_this_computer() => {
            (String::new(), format!("Rewritten at {}", provider.host()))
        }
        None => return Ok(unchanged(doc, OFFLINE_ENGINE)),
    };
    on_progress(stage("Rewriting wording", 10, &named));
    let (doc, outcome) =
        crate::rewrite::rewrite_doc(&doc, provider, &key, &stored.model, aim).await?;
    on_progress(stage("Checking facts", 12, &named));
    Ok(Rewritten {
        doc,
        engine: named,
        notes: outcome.notes,
        used_model: true,
        parsed: outcome.parsed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    async fn tighten_with(base_url: &str) -> Rewritten {
        let root = tempfile::tempdir().unwrap();
        let stored = EngineSettings {
            provider: "compatible".into(),
            model: "llama".into(),
            base_url: base_url.into(),
            ..EngineSettings::default()
        };
        let provider = Provider::parse(&stored.provider, base_url).unwrap();
        rewrite_wording(WordingJob {
            root: root.path(),
            stored: &stored,
            provider: &provider,
            doc: crate::parse_text::parse_text(
                "Ada Lovelace\n\nEXPERIENCE\nAnalyst, Admiralty\n2020 - 2021\n- Was responsible for 400 tables\n",
            ),
            aim: "",
            tighten: true,
            key: None,
            host: &mut ModelHost::default(),
            on_progress: &mut |_| {},
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn a_server_on_this_computer_is_used_without_a_key() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            while !String::from_utf8_lossy(&request).contains("400 tables") {
                let read = socket.read(&mut chunk).unwrap();
                assert!(read > 0, "the request ended early");
                request.extend_from_slice(&chunk[..read]);
            }
            let body = r#"{"choices":[{"message":{"content":"{\"bullets\":[]}"}}]}"#;
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            String::from_utf8_lossy(&request).to_lowercase()
        });
        let out = tighten_with(&format!("http://127.0.0.1:{port}/v1")).await;
        assert!(out.used_model, "{}", out.engine);
        assert!(!server.join().unwrap().contains("authorization:"));
    }

    #[tokio::test]
    async fn a_remote_service_is_never_called_without_a_key() {
        let out = tighten_with("https://example.invalid/v1").await;
        assert!(!out.used_model);
        assert_eq!(out.engine, OFFLINE_ENGINE);
    }
}
